//! The person's own YouTube playlists, through Google's official sign-in and API.
//! Google's page opens in the normal browser; the bar never sees a password. The lasting token
//! lives in Windows Credential Manager, the short one only in memory, and neither is ever logged.

use crate::http;
use crate::ytdlp::{sha256, valid_id};
use crate::ytmusic::Song;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::Serialize;
use serde_json::Value;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Foundation::Uri;
use windows::Security::Cryptography::CryptographicBuffer;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, w};

const SCOPE: &str = "https://www.googleapis.com/auth/youtube.readonly";
const API: &str = "https://www.googleapis.com/youtube/v3";
/// YouTube Music's own list of liked songs. "LL" is every liked video, Shorts included.
const LIKED: &str = "LM";
const FORM: &str = "application/x-www-form-urlencoded";
const TOKEN_NAME: &str = "stip-ple/google";
const GUIDE: &str = "https://github.com/IamQuantum/stip-ple/blob/main/docs/google-sign-in.md";
/// How long the sign-in page may take.
const PATIENCE: Duration = Duration::from_secs(180);

#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum Account {
    NotSetUp,
    SignedOut,
    SignedIn,
}

#[derive(Serialize, Clone, Debug)]
pub struct Playlist {
    pub id: String,
    pub title: String,
    /// None for the liked songs: Google does not say.
    pub count: Option<u32>,
    pub art: Option<String>,
}

#[derive(PartialEq, Debug)]
enum Refused {
    /// Google no longer accepts the stored token.
    SignedOut,
    Other(String),
}

#[derive(Debug)]
struct Tokens {
    access: String,
    seconds: u64,
    refresh: Option<String>,
}

/// The lasting token, in Windows Credential Manager.
mod store {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::Security::Credentials::{
        CRED_FLAGS, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW,
        CredFree, CredReadW, CredWriteW,
    };
    use windows::core::{HSTRING, PWSTR};

    pub fn read(name: &str) -> Option<String> {
        let mut found = std::ptr::null_mut::<CREDENTIALW>();
        unsafe {
            CredReadW(&HSTRING::from(name), CRED_TYPE_GENERIC, None, &mut found).ok()?;
            let c = &*found;
            let blob = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize);
            let text = String::from_utf8(blob.to_vec()).ok();
            CredFree(found as _);
            text
        }
    }

    pub fn write(name: &str, secret: &str) -> Result<(), String> {
        let mut name: Vec<u16> = name.encode_utf16().chain([0]).collect();
        let mut blob = secret.as_bytes().to_vec();
        let c = CREDENTIALW {
            Flags: CRED_FLAGS(0),
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(name.as_mut_ptr()),
            LastWritten: FILETIME::default(),
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };
        unsafe { CredWriteW(&c, 0) }.map_err(|_| "Windows can't store the sign-in".to_string())
    }

    pub fn delete(name: &str) {
        let _ = unsafe { CredDeleteW(&HSTRING::from(name), CRED_TYPE_GENERIC, None) };
    }
}

pub(crate) fn encode(text: &str) -> String {
    Uri::EscapeComponent(&HSTRING::from(text))
        .map(|t| t.to_string())
        .unwrap_or_default()
}

fn auth_url(client: &str, redirect: &str, state: &str, challenge: &str) -> String {
    format!(
        "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}\
         &response_type=code&scope={}&code_challenge={challenge}&code_challenge_method=S256\
         &state={state}&access_type=offline&prompt=consent",
        encode(client),
        encode(redirect),
        encode(SCOPE),
    )
}

/// 32 random bytes as text, for the PKCE verifier and the state.
fn random() -> Result<String, String> {
    let bytes = || {
        let buf = CryptographicBuffer::GenerateRandom(32)?;
        let mut bytes = vec![0u8; 32];
        windows::Storage::Streams::DataReader::FromBuffer(&buf)?.ReadBytes(&mut bytes)?;
        Ok(bytes)
    };
    let bytes: windows::core::Result<Vec<u8>> = bytes();
    Ok(URL_SAFE_NO_PAD.encode(bytes.map_err(|e| e.message())?))
}

fn challenge(verifier: &str) -> Result<String, String> {
    Ok(URL_SAFE_NO_PAD.encode(sha256(verifier.as_bytes()).map_err(|e| e.message())?))
}

/// The code in the browser's answer, still percent-encoded as Google sent it.
fn parse_redirect(request_line: &str, state: &str) -> Result<String, String> {
    let path = request_line.split(' ').nth(1).unwrap_or("");
    let query = path.split_once('?').map_or("", |(_, q)| q);
    let value = |name: &str| {
        query
            .split('&')
            .filter_map(|p| p.split_once('='))
            .find(|(k, _)| *k == name)
            .map(|(_, v)| v)
    };
    let plain = |c: &str| {
        c.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"%-._~/".contains(&b))
    };
    if value("state") != Some(state) {
        return Err("The sign-in answer did not match the request".into());
    }
    match value("code") {
        Some(code) if !code.is_empty() && plain(code) => Ok(code.into()),
        _ => Err("Google did not sign you in".into()),
    }
}

fn parse_tokens(status: u16, body: &str) -> Result<Tokens, Refused> {
    let v: Value = serde_json::from_str(body).unwrap_or_default();
    if v["error"] == "invalid_grant" {
        return Err(Refused::SignedOut);
    }
    match v["access_token"].as_str() {
        Some(access) if status == 200 => Ok(Tokens {
            access: access.into(),
            seconds: v["expires_in"].as_u64().unwrap_or(0),
            refresh: v["refresh_token"].as_str().map(Into::into),
        }),
        _ => Err(Refused::Other(format!("Google answered HTTP {status}"))),
    }
}

/// `PT1H2M3S` in seconds.
fn iso_seconds(text: &str) -> u32 {
    let (mut total, mut n) = (0u32, 0u32);
    for c in text.split_once('T').map_or("", |(_, t)| t).chars() {
        match c {
            '0'..='9' => n = n.saturating_mul(10).saturating_add(c as u32 - '0' as u32),
            _ => {
                let unit = match c {
                    'H' => 3600,
                    'M' => 60,
                    _ => 1,
                };
                total = total.saturating_add(n.saturating_mul(unit));
                n = 0;
            }
        }
    }
    total
}

fn art(snippet: &Value) -> Option<String> {
    let t = &snippet["thumbnails"];
    let url = t["medium"]["url"].as_str().or(t["default"]["url"].as_str());
    url.map(Into::into)
}

/// The songs of one page, without lengths. Deleted and private videos have no owner.
fn parse_playlist_items(json: &Value) -> Vec<Song> {
    let song = |item: &Value| {
        let s = &item["snippet"];
        let owner = s["videoOwnerChannelTitle"].as_str()?;
        Some(Song {
            id: s["resourceId"]["videoId"]
                .as_str()
                .filter(|id| valid_id(id))?
                .into(),
            title: s["title"].as_str()?.into(),
            artist: owner.strip_suffix(" - Topic").unwrap_or(owner).into(),
            seconds: 0,
            art: art(s),
            auto: false,
        })
    };
    let items = json["items"].as_array().map(Vec::as_slice);
    items.unwrap_or_default().iter().filter_map(song).collect()
}

/// The person's own Google app: its id and secret from `%APPDATA%\stip-ple\google.json`.
fn client() -> Option<(String, String)> {
    let dir = std::path::PathBuf::from(std::env::var_os("APPDATA")?);
    let text = std::fs::read_to_string(dir.join("stip-ple").join("google.json")).ok()?;
    let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    let app = &v["installed"];
    Some((
        app["client_id"].as_str()?.into(),
        app["client_secret"].as_str()?.into(),
    ))
}

const NOT_SET_UP: &str = "Google sign-in is not set up yet";
const SIGNED_OUT: &str = "Signed out of Google";

/// The short-lived token and when it stops working.
static ACCESS: Mutex<Option<(String, Instant)>> = Mutex::new(None);

fn ask_tokens(form: &str) -> Result<Tokens, Refused> {
    let (status, body) =
        http::post("https://oauth2.googleapis.com/token", FORM, form).map_err(Refused::Other)?;
    parse_tokens(status, &body)
}

fn keep(slot: &mut Option<(String, Instant)>, t: &Tokens) {
    let good_for = Duration::from_secs(t.seconds.saturating_sub(60));
    *slot = Some((t.access.clone(), Instant::now() + good_for));
}

fn access() -> Result<String, String> {
    let mut slot = ACCESS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((token, until)) = &*slot
        && Instant::now() < *until
    {
        return Ok(token.clone());
    }
    let (id, secret) = client().ok_or(NOT_SET_UP)?;
    let refresh = store::read(TOKEN_NAME).ok_or(SIGNED_OUT)?;
    let form = format!(
        "client_id={}&client_secret={}&grant_type=refresh_token&refresh_token={}",
        encode(&id),
        encode(&secret),
        encode(&refresh)
    );
    match ask_tokens(&form) {
        Ok(t) => {
            keep(&mut slot, &t);
            Ok(t.access)
        }
        Err(Refused::SignedOut) => {
            store::delete(TOKEN_NAME);
            Err(SIGNED_OUT.into())
        }
        Err(Refused::Other(e)) => Err(e),
    }
}

fn open(url: &str) {
    unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(url),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}

fn answer(mut to: &TcpStream, status: &str, text: &str) {
    let page = format!("<!doctype html><title>stip·ple</title><p>{text}</p>");
    let _ = write!(
        to,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{page}",
        page.len()
    );
}

/// Waits for the browser to come back with Google's answer.
fn wait_for_code(listener: &TcpListener, state: &str) -> Result<String, String> {
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let start = Instant::now();
    while start.elapsed() < PATIENCE {
        let Ok((stream, _)) = listener.accept() else {
            std::thread::sleep(Duration::from_millis(200));
            continue;
        };
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let mut line = String::new();
        let _ = BufReader::new(std::io::Read::take(&stream, 8192)).read_line(&mut line);
        // browsers also open spare connections and ask for an icon
        if !line.starts_with("GET /?") {
            answer(&stream, "404 Not Found", "");
            continue;
        }
        let code = parse_redirect(&line, state);
        let text = match &code {
            Ok(_) => "Signed in. You can close this page and go back to stip·ple.",
            Err(e) => e,
        };
        answer(&stream, "200 OK", text);
        return code;
    }
    Err("The sign-in took too long".into())
}

fn sign_in() -> Result<(), String> {
    let (id, secret) = client().ok_or(NOT_SET_UP)?;
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let redirect = format!("http://127.0.0.1:{port}");
    let (state, verifier) = (random()?, random()?);
    open(&auth_url(&id, &redirect, &state, &challenge(&verifier)?));
    let code = wait_for_code(&listener, &state)?;
    drop(listener);
    let form = format!(
        "client_id={}&client_secret={}&grant_type=authorization_code&code={code}\
         &code_verifier={verifier}&redirect_uri={}",
        encode(&id),
        encode(&secret),
        encode(&redirect)
    );
    let t = ask_tokens(&form).map_err(|e| match e {
        Refused::SignedOut => "Google did not accept the sign-in".into(),
        Refused::Other(e) => e,
    })?;
    let refresh = t.refresh.as_deref();
    store::write(TOKEN_NAME, refresh.ok_or("Google sent no lasting sign-in")?)?;
    keep(&mut ACCESS.lock().unwrap_or_else(|e| e.into_inner()), &t);
    Ok(())
}

/// Every page of a list.
fn pages(path: &str, mut each: impl FnMut(&Value) -> Result<(), String>) -> Result<(), String> {
    let mut next = String::new();
    loop {
        let url = format!("{API}/{path}&maxResults=50{next}");
        let page = get(&url)?;
        each(&page)?;
        match page["nextPageToken"].as_str() {
            Some(t) => next = format!("&pageToken={}", encode(t)),
            None => return Ok(()),
        }
    }
}

fn get(url: &str) -> Result<Value, String> {
    let body = http::get(url, Some(&access()?))?;
    serde_json::from_slice(&body).map_err(|_| "Google sent an unreadable answer".into())
}

fn read_playlists() -> Result<Vec<Playlist>, String> {
    let mut all = vec![Playlist {
        id: LIKED.into(),
        title: "Liked songs".into(),
        count: None,
        art: None,
    }];
    pages("playlists?part=snippet,contentDetails&mine=true", |page| {
        let items = page["items"].as_array().map(Vec::as_slice);
        all.extend(items.unwrap_or_default().iter().filter_map(|p| {
            Some(Playlist {
                id: p["id"].as_str()?.into(),
                title: p["snippet"]["title"].as_str()?.into(),
                count: p["contentDetails"]["itemCount"].as_u64().map(|n| n as u32),
                art: art(&p["snippet"]),
            })
        }));
        Ok(())
    })?;
    Ok(all)
}

fn read_songs(id: &str) -> Result<Vec<Song>, String> {
    let mut all = Vec::new();
    let path = format!("playlistItems?part=snippet&playlistId={}", encode(id));
    pages(&path, |page| {
        let mut songs = parse_playlist_items(page);
        if songs.is_empty() {
            return Ok(());
        }
        let ids: Vec<&str> = songs.iter().map(|s| s.id.as_str()).collect();
        let lengths = get(&format!(
            "{API}/videos?part=contentDetails&maxResults=50&id={}",
            ids.join(",")
        ))?;
        for v in lengths["items"].as_array().into_iter().flatten() {
            let length = iso_seconds(v["contentDetails"]["duration"].as_str().unwrap_or(""));
            for s in songs.iter_mut().filter(|s| v["id"] == s.id.as_str()) {
                s.seconds = length;
            }
        }
        all.append(&mut songs);
        Ok(())
    })?;
    Ok(all)
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn account() -> Account {
    match (client(), store::read(TOKEN_NAME)) {
        (None, _) => Account::NotSetUp,
        (_, None) => Account::SignedOut,
        _ => Account::SignedIn,
    }
}

#[tauri::command]
pub async fn google_sign_in() -> Result<(), String> {
    blocking(sign_in).await
}

/// Forgets the sign-in here and cancels it at Google.
#[tauri::command]
pub async fn google_sign_out() -> Result<(), String> {
    blocking(|| {
        *ACCESS.lock().unwrap_or_else(|e| e.into_inner()) = None;
        if let Some(token) = store::read(TOKEN_NAME) {
            store::delete(TOKEN_NAME);
            let form = format!("token={}", encode(&token));
            let _ = http::post("https://oauth2.googleapis.com/revoke", FORM, &form);
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn playlists() -> Result<Vec<Playlist>, String> {
    blocking(read_playlists).await
}

#[tauri::command]
pub async fn playlist_songs(id: String) -> Result<Vec<Song>, String> {
    blocking(move || read_songs(&id)).await
}

/// The one-time setup, step by step.
#[tauri::command]
pub fn google_guide() {
    open(GUIDE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn auth_url_asks_read_only_with_pkce() {
        let url = auth_url(
            "id.apps.googleusercontent.com",
            "http://127.0.0.1:5000",
            "st",
            "ch",
        );
        assert!(url.starts_with("https://accounts.google.com/o/oauth2/v2/auth?"));
        for part in [
            "client_id=id.apps.googleusercontent.com",
            "redirect_uri=http%3A%2F%2F127.0.0.1%3A5000",
            "scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fyoutube.readonly&",
            "code_challenge=ch",
            "code_challenge_method=S256",
            "state=st",
            "access_type=offline",
        ] {
            assert!(url.contains(part), "{part} is missing");
        }
        assert_eq!(url.matches("scope=").count(), 1);
    }

    #[test]
    fn the_challenge_is_the_hashed_verifier() {
        // the example of RFC 7636
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(
            challenge(verifier).unwrap(),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn redirect_gives_the_code() {
        let line = "GET /?state=st&code=4%2F0Ab-c_d&scope=x HTTP/1.1";
        assert_eq!(parse_redirect(line, "st").unwrap(), "4%2F0Ab-c_d");
    }

    #[test]
    fn redirect_with_wrong_state_is_refused() {
        assert!(parse_redirect("GET /?state=other&code=abc HTTP/1.1", "st").is_err());
        assert!(parse_redirect("GET /?code=abc HTTP/1.1", "st").is_err());
        assert!(parse_redirect("GET /?state=st&code=a\"b HTTP/1.1", "st").is_err());
    }

    #[test]
    fn redirect_with_error_is_reported() {
        let e = parse_redirect("GET /?error=access_denied&state=st HTTP/1.1", "st").unwrap_err();
        assert_eq!(e, "Google did not sign you in");
    }

    #[test]
    fn invalid_grant_signs_out() {
        let bad = parse_tokens(400, r#"{"error":"invalid_grant"}"#);
        assert_eq!(bad.unwrap_err(), Refused::SignedOut);
        let busy = parse_tokens(503, "oops").unwrap_err();
        assert_eq!(busy, Refused::Other("Google answered HTTP 503".into()));
        let good = parse_tokens(200, r#"{"access_token":"a","expires_in":3599}"#).unwrap();
        assert_eq!(
            (good.access.as_str(), good.seconds, good.refresh),
            ("a", 3599, None)
        );
    }

    fn item(id: &str, title: &str, owner: Option<&str>) -> serde_json::Value {
        let mut snippet = json!({
            "title": title,
            "resourceId": { "videoId": id },
            "thumbnails": { "default": { "url": "https://i.ytimg.com/d.jpg" }, "medium": { "url": "https://i.ytimg.com/m.jpg" } },
        });
        if let Some(o) = owner {
            snippet["videoOwnerChannelTitle"] = json!(o);
        }
        json!({ "snippet": snippet })
    }

    #[test]
    fn playlist_items_drop_deleted_videos() {
        let page = json!({ "items": [
            item("khnokW3Mw24", "Instant Crush", Some("Daft Punk")),
            item("aaaaaaaaaaa", "Deleted video", None),
            item("bbbbbbbbbbb", "Private video", None),
        ]});
        let songs = parse_playlist_items(&page);
        assert_eq!(songs.len(), 1);
        assert_eq!(songs[0].id, "khnokW3Mw24");
        assert_eq!(songs[0].art.as_deref(), Some("https://i.ytimg.com/m.jpg"));
        assert!(parse_playlist_items(&json!({ "items": 3 })).is_empty());
    }

    #[test]
    fn topic_is_removed_from_artists() {
        let page = json!({ "items": [item("khnokW3Mw24", "x", Some("Daft Punk - Topic"))] });
        assert_eq!(parse_playlist_items(&page)[0].artist, "Daft Punk");
    }

    #[test]
    fn reads_iso_durations() {
        assert_eq!(iso_seconds("PT4M29S"), 269);
        assert_eq!(iso_seconds("PT1H2M3S"), 3723);
        assert_eq!(iso_seconds("PT45S"), 45);
        assert_eq!(iso_seconds("P0D"), 0);
    }

    #[test]
    fn the_token_store_round_trips() {
        let name = format!("stip-ple/test-{}", std::process::id());
        assert_eq!(store::read(&name), None);
        store::write(&name, "1//abc").unwrap();
        assert_eq!(store::read(&name).as_deref(), Some("1//abc"));
        store::delete(&name);
        assert_eq!(store::read(&name), None);
    }

    #[test]
    #[ignore = "needs a signed-in account"]
    fn live_liked_songs_are_music() {
        let start = Instant::now();
        let songs = read_songs(LIKED).unwrap();
        println!(
            "{} songs in {} ms",
            songs.len(),
            start.elapsed().as_millis()
        );
        let mut other = 0;
        for some in songs.chunks(50) {
            let ids: Vec<&str> = some.iter().map(|s| s.id.as_str()).collect();
            let v = get(&format!("{API}/videos?part=snippet&id={}", ids.join(","))).unwrap();
            let items = v["items"].as_array().unwrap();
            other += items
                .iter()
                .filter(|v| v["snippet"]["categoryId"] != "10")
                .count();
        }
        println!("{other} not tagged as music");
        assert!(!songs.is_empty() && other * 10 <= songs.len());
    }
}

//! yt-dlp, downloaded on first use and kept up to date, turns a song id into an audio link.

use crate::http;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Security::Cryptography::Core::{HashAlgorithmNames, HashAlgorithmProvider};
use windows::Security::Cryptography::CryptographicBuffer;
use windows::Storage::Streams::DataReader;

const RELEASE: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download";
const EXE: &str = "yt-dlp.exe";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
/// One download or update at a time.
static SETUP: Mutex<()> = Mutex::new(());

pub fn valid_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub fn checksum_for(sums: &str, file: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let (hash, name) = l.split_once(char::is_whitespace)?;
        (name.trim() == file).then(|| hash.to_lowercase())
    })
}

pub fn sha256(bytes: &[u8]) -> windows::core::Result<Vec<u8>> {
    let sha = HashAlgorithmProvider::OpenAlgorithm(&HashAlgorithmNames::Sha256()?)?;
    let hash = sha.HashData(&CryptographicBuffer::CreateFromByteArray(bytes)?)?;
    let mut out = vec![0u8; hash.Length()? as usize];
    DataReader::FromBuffer(&hash)?.ReadBytes(&mut out)?;
    Ok(out)
}

/// Writes the program only if it matches the release's checksum.
fn install(exe: &[u8], sums: &str, to: &Path) -> Result<(), String> {
    let hash = sha256(exe).map_err(|e| e.message())?;
    let got: String = hash.iter().map(|b| format!("{b:02x}")).collect();
    if checksum_for(sums, EXE) != Some(got) {
        return Err("The yt-dlp download did not match its checksum".into());
    }
    let part = to.with_extension("part");
    std::fs::write(&part, exe)
        .and_then(|_| std::fs::rename(&part, to))
        .map_err(|e| {
            let _ = std::fs::remove_file(&part);
            format!("Can't save yt-dlp: {e}")
        })
}

fn exe_path() -> Result<PathBuf, String> {
    let base = std::env::var_os("LOCALAPPDATA").ok_or("No local app data folder")?;
    Ok(PathBuf::from(base).join("stip-ple").join("bin").join(EXE))
}

pub fn ensure() -> Result<PathBuf, String> {
    let to = exe_path()?;
    let _one = SETUP.lock().unwrap_or_else(|e| e.into_inner());
    if !to.exists() {
        std::fs::create_dir_all(to.parent().unwrap()).map_err(|e| e.to_string())?;
        let sums = http::get(&format!("{RELEASE}/SHA2-256SUMS"), None)?;
        let exe = http::get_within(&format!("{RELEASE}/{EXE}"), None, Duration::from_secs(180))?;
        install(&exe, &String::from_utf8_lossy(&sums), &to)?;
    }
    Ok(to)
}

/// Why a song did not come.
#[derive(PartialEq, Debug, Clone)]
pub enum Trouble {
    /// The connection: trying again later can help.
    Connection,
    /// The song itself.
    Song(String),
}

/// What yt-dlp's error text means.
fn trouble(stderr: &str) -> Trouble {
    let network = [
        "Unable to download",
        "Unable to connect",
        "timed out",
        "TransportError",
        "getaddrinfo",
        "HTTP Error 5",
    ];
    // YouTube answered and said no: an outdated yt-dlp fails like this
    let refused = stderr.contains("HTTP Error 4");
    if !refused && network.iter().any(|n| stderr.contains(n)) {
        return Trouble::Connection;
    }
    Trouble::Song("YouTube refused this song".into())
}

/// Runs yt-dlp without a console window and returns what it printed; killed after `limit`.
fn run(exe: &Path, args: &[&str], limit: Duration) -> Result<String, Trouble> {
    let mut child = Command::new(exe)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| Trouble::Song(format!("Can't start yt-dlp: {e}")))?;
    fn reader(mut from: impl Read + Send + 'static) -> std::thread::JoinHandle<String> {
        std::thread::spawn(move || {
            let mut text = Vec::new();
            let _ = from.read_to_end(&mut text);
            String::from_utf8_lossy(&text).into_owned()
        })
    }
    let out = reader(child.stdout.take().unwrap());
    let err = reader(child.stderr.take().unwrap());
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if start.elapsed() < limit => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                // yt-dlp.exe unpacks itself into a second process: end both
                let _ = Command::new("taskkill")
                    .args(["/T", "/F", "/PID", &child.id().to_string()])
                    .creation_flags(CREATE_NO_WINDOW)
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
                let _ = child.wait();
                return Err(Trouble::Connection);
            }
        }
    };
    if status.success() {
        Ok(out.join().unwrap_or_default())
    } else {
        Err(trouble(&err.join().unwrap_or_default()))
    }
}

/// Updates yt-dlp at most once a day; true when an update ran.
fn update(exe: &Path) -> bool {
    let _one = SETUP.lock().unwrap_or_else(|e| e.into_inner());
    let stamp = exe.with_file_name("last-update");
    let fresh = std::fs::metadata(&stamp)
        .and_then(|m| m.modified())
        .is_ok_and(|t| t.elapsed().is_ok_and(|e| e < DAY));
    if fresh {
        return false;
    }
    let done = run(exe, &["--ignore-config", "-U"], Duration::from_secs(120)).is_ok();
    if done {
        let _ = std::fs::write(&stamp, "");
    }
    done
}

/// The Opus link of a song. Blocking, for a worker thread.
pub fn resolve(id: &str) -> Result<String, Trouble> {
    if !valid_id(id) {
        return Err(Trouble::Song("Not a YouTube song".into()));
    }
    let exe = ensure().map_err(|_| Trouble::Connection)?;
    let page = format!("https://music.youtube.com/watch?v={id}");
    // 251 is Opus, which Windows plays; without a JavaScript runtime yt-dlp picks a route
    // whose links work, the default one answers 403
    let args = [
        "--ignore-config",
        "--no-js-runtimes",
        "--no-playlist",
        "--socket-timeout",
        "5", // a lost packet otherwise costs 15 s
        "-q",
        "--no-warnings",
        "-f",
        "251",
        "-g",
        "--",
        &page,
    ];
    let link = || {
        let text = run(&exe, &args, Duration::from_secs(30))?;
        let link = text.trim();
        if link.starts_with("https://") {
            Ok(link.to_string())
        } else {
            Err(Trouble::Song("YouTube gave no link".into()))
        }
    };
    match link() {
        // an outdated yt-dlp fails like this too
        Err(Trouble::Song(_)) if update(&exe) => link(),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_checked() {
        assert!(valid_id("khnokW3Mw24"));
        assert!(valid_id("a_b-c_d-e_f"));
        assert!(!valid_id("--exec=calc"));
        assert!(!valid_id(""));
        assert!(!valid_id("khnokW3Mw245"));
    }

    #[test]
    fn a_bad_connection_is_not_a_bad_song() {
        let slow = "ERROR: [youtube] x: Unable to download API page: ('Connection to www.youtube.com timed out.";
        assert_eq!(trouble(slow), Trouble::Connection);
        let old =
            trouble("ERROR: [youtube] x: Unable to download API page: HTTP Error 403: Forbidden");
        assert!(matches!(old, Trouble::Song(_)));
        let gone = trouble("ERROR: [youtube] x: This video is unavailable");
        assert!(matches!(gone, Trouble::Song(_)));
    }

    #[test]
    fn finds_the_checksum() {
        let sums = "aa11  yt-dlp.exe.sig\nBB22  yt-dlp.exe\ncc33  yt-dlp";
        assert_eq!(checksum_for(sums, "yt-dlp.exe").as_deref(), Some("bb22"));
        assert_eq!(checksum_for(sums, "nope"), None);
    }

    #[test]
    fn only_a_matching_hash_is_installed() {
        let dir = std::env::temp_dir().join(format!("stip-ple-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let to = dir.join("yt-dlp.exe");
        assert!(install(b"abc", "0000  yt-dlp.exe", &to).is_err());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        let sha = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        install(b"abc", &format!("{sha}  yt-dlp.exe"), &to).unwrap();
        assert_eq!(std::fs::read(&to).unwrap(), b"abc");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    #[ignore = "needs the internet"]
    fn live_resolve() {
        assert!(resolve("khnokW3Mw24").unwrap().starts_with("https://"));
    }
}

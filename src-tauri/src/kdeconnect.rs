//! The link to KDE Connect: its message bus, what the phone says on it, and the actions.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Security::Cryptography::{BCRYPT_SHA1_ALG_HANDLE, BCryptHash};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Memory::{
    FILE_MAP_READ, MapViewOfFile, OpenFileMappingW, UnmapViewOfFile,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH};
use windows::core::HSTRING;
use zbus::export::futures_core::Stream;
use zbus::message::Type;
use zbus::zvariant::{DynamicType, OwnedValue};
use zbus::{Connection, Message, MessageStream};

use crate::handoff::{self, Held};
use crate::phone::{Alert, Got, Kind, Link, PhoneState, alert_text, app_label, missed_call};
use crate::{seek::on_shell, settings, sheet};
use std::path::{Path, PathBuf};

const NAME: &str = "org.kde.kdeconnect";
const ROOT: &str = "/modules/kdeconnect";
const DAEMON: &str = "org.kde.kdeconnect.daemon";
const DEVICE: &str = "org.kde.kdeconnect.device";
const AWAY: &str = "Phone not connected";
const FAILED: &str = "Couldn't reach your phone";

/// Right after connecting, the phone sends again what it already shows: that is not news.
const SETTLE: Duration = Duration::from_secs(5);

static PHONE: Mutex<PhoneState> = Mutex::new(PhoneState::new());
/// The bus and the phone's id on it, while there is a bus.
static LINE: Mutex<Option<(Connection, String)>> = Mutex::new(None);
/// The thread that keeps the link; waking it makes it try again now.
static KEEPER: OnceLock<std::thread::Thread> = OnceLock::new();

/// KDE Connect's own bus publishes its address in shared memory named after its folder.
fn shm_name(install_root: &str) -> String {
    let root = format!("{}\\", install_root.trim_end_matches('\\')).to_ascii_lowercase();
    let mut hash = [0u8; 20];
    let _ = unsafe { BCryptHash(BCRYPT_SHA1_ALG_HANDLE, None, root.as_bytes(), &mut hash) };
    let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
    format!("DBusDaemonAddressInfo-{hex}")
}

/// The folder above `bin\dbus-daemon.exe`, as it runs now.
fn install_root() -> Option<String> {
    let mut found = None;
    unsafe {
        let list = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut p = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(list, &mut p).is_ok();
        while more && found.is_none() {
            let len = p.szExeFile.iter().position(|&c| c == 0).unwrap_or(0);
            if String::from_utf16_lossy(&p.szExeFile[..len]) == "dbus-daemon.exe" {
                found = crate::icons::process_path(p.th32ProcessID)
                    .filter(|path| path.to_lowercase().contains("kdeconnect"))
                    .and_then(|path| Some(path.rsplitn(3, '\\').nth(2)?.to_string()));
            }
            more = Process32NextW(list, &mut p).is_ok();
        }
        let _ = CloseHandle(list);
    }
    found
}

fn bus_address() -> Option<String> {
    let name = HSTRING::from(shm_name(&install_root()?));
    unsafe {
        let map = OpenFileMappingW(FILE_MAP_READ.0, false, &name).ok()?;
        let view = MapViewOfFile(map, FILE_MAP_READ, 0, 0, 0);
        let text = (!view.Value.is_null()).then(|| {
            let start = view.Value as *const u8;
            // a mapping is at least one page long
            let bytes: Vec<u8> = (0..4096)
                .map(|i| *start.add(i))
                .take_while(|&b| b != 0)
                .collect();
            let _ = UnmapViewOfFile(view);
            String::from_utf8(bytes).ok()
        });
        let _ = CloseHandle(map);
        text?
    }
}

async fn connect() -> Option<Connection> {
    zbus::connection::Builder::address(bus_address()?.as_str())
        .ok()?
        // the phone sends everything it shows when it connects
        .max_queued(1024)
        .method_timeout(Duration::from_secs(5))
        .build()
        .await
        .ok()
}

/// Asks the bus itself. A call to an absent KDE Connect would start it, even if the person quit it.
async fn running(c: &Connection) -> bool {
    let bus = Some("org.freedesktop.DBus");
    let ask = c.call_method(bus, "/org/freedesktop/DBus", bus, "NameHasOwner", &(NAME,));
    ask.await.is_ok_and(|m| body(&m) == Some(true))
}

async fn call<B: Serialize + DynamicType>(
    c: &Connection,
    path: &str,
    interface: &str,
    method: &str,
    body: &B,
) -> zbus::Result<Message> {
    c.call_method(Some(NAME), path, Some(interface), method, body)
        .await
}

fn object(id: &str, part: &str) -> String {
    let dot = if part.is_empty() { "" } else { "/" };
    format!("{ROOT}/devices/{id}{dot}{part}")
}

/// Which part of the phone an object is: "" for the phone itself; None for anything else.
fn part<'a>(path: &'a str, id: &str) -> Option<&'a str> {
    let rest = path.strip_prefix(&object(id, ""))?;
    if rest.is_empty() {
        Some("")
    } else {
        rest.strip_prefix('/')
    }
}

/// The first paired phone.
async fn device(c: &Connection) -> Option<String> {
    let reply = call(c, ROOT, DAEMON, "devices", &(false, true))
        .await
        .ok()?;
    let ids: Vec<String> = reply.body().deserialize().ok()?;
    ids.into_iter().next()
}

type Props = HashMap<String, OwnedValue>;

async fn props(c: &Connection, path: &str, interface: &str) -> Props {
    let get = "org.freedesktop.DBus.Properties";
    let Ok(reply) = call(c, path, get, "GetAll", &(interface,)).await else {
        return Props::new();
    };
    reply.body().deserialize().unwrap_or_default()
}

fn text(p: &Props, key: &str) -> String {
    p.get(key)
        .and_then(|v| <&str>::try_from(v).ok())
        .unwrap_or_default()
        .to_string()
}

fn flag(p: &Props, key: &str) -> bool {
    p.get(key).and_then(|v| bool::try_from(v).ok()) == Some(true)
}

/// The notification, if it is from an app we show, and whether it is news.
async fn notification(c: &Connection, id: &str, key: &str) -> Option<(Alert, bool)> {
    let path = object(id, &format!("notifications/{key}"));
    let p = props(
        c,
        &path,
        "org.kde.kdeconnect.device.notifications.notification",
    )
    .await;
    let alert = Alert {
        id: key.to_string(),
        app: app_label(&text(&p, "appName"))?.to_string(),
        text: alert_text(&text(&p, "ticker"), &text(&p, "title"), &text(&p, "text")),
        time: None,
    };
    // silent: the phone lists what it already shows, as it does on every connection
    Some((alert, !flag(&p, "silent")))
}

/// Everything as it is now; what is already on the phone is not news.
async fn load(c: &Connection, id: &str, s: &mut PhoneState) {
    let p = props(c, &object(id, ""), DEVICE).await;
    s.name = text(&p, "name");
    let on = flag(&p, "isReachable");
    s.reachable(on);
    if !on {
        return;
    }
    let battery = "org.kde.kdeconnect.device.battery";
    let b = props(c, &object(id, "battery"), battery).await;
    let level = b.get("charge").and_then(|v| i32::try_from(v).ok());
    s.battery(level.unwrap_or(-1), flag(&b, "isCharging"));
    let clipboard = props(c, &object(id, "clipboard"), &format!("{DEVICE}.clipboard")).await;
    s.sync = !flag(&clipboard, "isAutoShareDisabled");
    let interface = "org.kde.kdeconnect.device.notifications";
    let path = object(id, "notifications");
    let Ok(reply) = call(c, &path, interface, "activeNotifications", &()).await else {
        return;
    };
    let keys: Vec<String> = reply.body().deserialize().unwrap_or_default();
    for key in keys {
        if let Some((a, _)) = notification(c, id, &key).await {
            s.posted(a, false);
        }
    }
}

fn on_bus_closed(s: &mut PhoneState) {
    s.reachable(false);
    s.link = Link::Off;
}

fn body<T: DeserializeOwned + zbus::zvariant::Type>(m: &Message) -> Option<T> {
    m.body().deserialize::<T>().ok()
}

fn now() -> String {
    let t = unsafe { GetLocalTime() };
    format!("{:02}:{:02}", t.wHour, t.wMinute)
}

#[derive(Clone, Serialize)]
struct News {
    app: String,
}

fn tell(app: &AppHandle) {
    let s = PHONE.lock().unwrap().clone();
    let _ = app.emit("phone", s);
}

fn pulse(app: &AppHandle, from: &str) {
    let _ = app.emit("phone-alert", News { app: from.into() });
}

/// A few words in the pill.
fn say(app: &AppHandle, words: &str) {
    let _ = app.emit("phone-told", words);
}

/// A file of ours in KDE Connect's words; it also names web pages and texts, which it opens itself.
fn local_file(url: &str) -> Option<PathBuf> {
    let url = tauri::Url::parse(url).ok()?;
    if url.scheme() != "file" || url.host().is_some() {
        return None;
    }
    url.to_file_path().ok()
}

/// A file came from the phone. A picture is ready to paste at once.
fn received(app: &AppHandle, path: PathBuf) {
    let got = PHONE.lock().unwrap().received(path, now());
    tell(app);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let copy = got.kind == Kind::Picture && settings::load().phone_pictures;
        let copied = copy && copy_file(got).await;
        say(
            &app,
            if copied {
                "PICTURE COPIED"
            } else {
                "FILE FROM PHONE"
            },
        );
    });
}

/// Windows says that something was copied. Only what KDE Connect put there is read.
pub fn copied(app: &AppHandle) {
    if !handoff::from_phone() {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let text = handoff::text().unwrap_or_default();
        let new = PHONE.lock().unwrap().copied(text, now());
        if new.is_some() {
            tell(&app);
            say(&app, "TEXT FROM PHONE COPIED");
        }
    });
}

async fn copy_file(got: Got) -> bool {
    let work = move || {
        match got.kind {
            Kind::Clip => handoff::copy_text(&got.text),
            kind => handoff::copy(&got.path, kind == Kind::Picture),
        }
        .is_ok()
    };
    on_shell(work).await == Some(true)
}

/// One signal from KDE Connect; false when the whole state should be read again.
async fn heard(app: &AppHandle, c: &Connection, id: &str, since: Instant, m: &Message) -> bool {
    let head = m.header();
    let (Some(path), Some(member)) = (head.path(), head.member()) else {
        return true;
    };
    if member.as_str() == "NameOwnerChanged" {
        return false; // KDE Connect stopped or started
    }
    if path.as_str() == ROOT {
        return !matches!(member.as_str(), "deviceAdded" | "deviceRemoved");
    }
    let Some(part) = part(path.as_str(), id) else {
        return member.as_str() != "pairStateChanged"; // another phone was paired
    };
    match (part, member.as_str()) {
        ("", "reachableChanged" | "pairStateChanged" | "nameChanged") => return false,
        ("battery", "refreshed") => {
            let Some((charging, level)) = body::<(bool, i32)>(m) else {
                return true;
            };
            PHONE.lock().unwrap().battery(level, charging);
        }
        ("notifications", "notificationPosted" | "notificationUpdated") => {
            let Some(key) = body::<String>(m) else {
                return true;
            };
            let Some((mut a, loud)) = notification(c, id, &key).await else {
                return true;
            };
            let fresh = loud && since.elapsed() > SETTLE;
            if fresh {
                a.time = Some(now());
            }
            let from = a.app.clone();
            if PHONE.lock().unwrap().posted(a, fresh) {
                pulse(app, &from);
            }
        }
        ("notifications", "notificationRemoved") => {
            let Some(key) = body::<String>(m) else {
                return true;
            };
            PHONE.lock().unwrap().removed(&key);
        }
        ("notifications", "allNotificationsRemoved") => PHONE.lock().unwrap().clear(),
        ("share", "shareReceived") => {
            let file = body::<String>(m).and_then(|url| local_file(&url));
            if let Some(path) = file.filter(|p| p.is_file()) {
                received(app, path);
            }
            return true;
        }
        ("clipboard", "autoShareDisabledChanged") => return false,
        ("telephony", "callReceived") => {
            let Some((event, number, contact)) = body::<(String, String, String)>(m) else {
                return true;
            };
            // nothing says when a call is answered, so only a missed one gets a row
            if let Some(text) = missed_call(&event, &number, &contact) {
                let a = Alert {
                    id: text.clone(),
                    app: "CALL".into(),
                    text,
                    time: Some(now()),
                };
                let mut s = PHONE.lock().unwrap();
                s.removed(&a.id); // missed again
                s.posted(a, true);
            }
            pulse(app, "CALL");
        }
        _ => return true,
    }
    tell(app);
    true
}

/// Follows KDE Connect until its bus closes; None when there was none to follow.
async fn follow(app: &AppHandle) -> Option<()> {
    let c = connect().await?;
    // listening first, so nothing falls between reading the state and the next signal
    let mut messages = MessageStream::from(&c);
    let bus = Some("org.freedesktop.DBus");
    for rule in [
        format!("type='signal',path_namespace='{ROOT}'"),
        format!("type='signal',member='NameOwnerChanged',arg0='{NAME}'"),
    ] {
        c.call_method(bus, "/org/freedesktop/DBus", bus, "AddMatch", &(rule,))
            .await
            .ok()?;
    }
    let mut known = false;
    let mut id = String::new();
    let mut since = Instant::now();
    loop {
        if !known {
            known = true; // the answers to our own calls come by here too
            let mut s = PhoneState::new();
            id.clear();
            if running(&c).await {
                s.link = Link::Away;
                id = device(&c).await.unwrap_or_default();
                if !id.is_empty() {
                    load(&c, &id, &mut s).await;
                }
            }
            *LINE.lock().unwrap() = Some((c.clone(), id.clone()));
            since = Instant::now();
            let mut kept = PHONE.lock().unwrap();
            s.got = std::mem::take(&mut kept.got);
            *kept = s;
            drop(kept);
            tell(app);
        }
        let next = std::future::poll_fn(|cx| std::pin::Pin::new(&mut messages).poll_next(cx));
        match next.await {
            Some(Ok(m)) if m.message_type() != Type::Signal => {}
            Some(Ok(m)) => known = heard(app, &c, &id, since, &m).await,
            _ => return Some(()),
        }
    }
}

/// Keeps the link on a thread of its own. KDE Connect may start after us at sign-in or restart
/// for an update, so a few tries follow; after those only the Phone tab asks again.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    let keeper = std::thread::spawn(move || {
        let mut tries = 0;
        loop {
            if tauri::async_runtime::block_on(follow(&app)).is_some() {
                *LINE.lock().unwrap() = None;
                on_bus_closed(&mut PHONE.lock().unwrap());
                tell(&app);
                tries = 0;
            }
            tries += 1;
            if tries <= 10 {
                std::thread::park_timeout(Duration::from_secs(30));
            } else {
                std::thread::park();
            }
        }
    });
    let _ = KEEPER.set(keeper.thread().clone());
}

/// What is known now; if KDE Connect wasn't there, looks again and a `phone` event follows.
#[tauri::command]
pub fn phone() -> PhoneState {
    let s = PHONE.lock().unwrap().clone();
    if let (Link::Off, Some(keeper)) = (s.link, KEEPER.get()) {
        keeper.unpark();
    }
    s
}

#[tauri::command]
pub fn phone_seen(app: AppHandle) {
    let mut s = PHONE.lock().unwrap();
    if !s.unread.is_empty() {
        s.seen();
        drop(s);
        tell(&app);
    }
}

async fn act<B: Serialize + DynamicType>(
    plugin: &str,
    method: &str,
    body: &B,
) -> Result<(), String> {
    let on = PHONE.lock().unwrap().link == Link::On;
    let line = LINE.lock().unwrap().clone();
    let (true, Some((c, id))) = (on, line) else {
        return Err(AWAY.into());
    };
    let interface = format!("{DEVICE}.{plugin}");
    let done = call(&c, &object(&id, plugin), &interface, method, body).await;
    done.map(|_| ()).map_err(|_| FAILED.into())
}

#[tauri::command]
pub async fn phone_ring() -> Result<(), String> {
    act("findmyphone", "ring", &()).await
}

fn connected() -> Result<(), String> {
    let on = PHONE.lock().unwrap().link == Link::On;
    on.then_some(()).ok_or(AWAY.into())
}

async fn send(files: &[PathBuf]) -> Result<(), String> {
    let urls: Vec<String> = files.iter().filter_map(|f| file_url(f)).collect();
    if urls.is_empty() {
        return Err("Only files can be sent".into());
    }
    act("share", "shareUrls", &(urls,)).await
}

/// Text through KDE Connect's clipboard, a picture or files as files.
#[tauri::command]
pub async fn phone_share_clipboard() -> Result<(), String> {
    connected()?;
    match on_shell(handoff::held).await.flatten() {
        Some(Held::Files(files)) => send(&files).await,
        Some(Held::Text) => act("clipboard", "sendClipboard", &()).await,
        Some(Held::Nothing) => Err("Nothing on the clipboard to send".into()),
        None => Err("Windows didn't give the clipboard".into()),
    }
}

/// Closes the Sheet, lets the person pick an area and sends that picture.
#[tauri::command]
pub async fn phone_screenshot(app: AppHandle) -> Result<(), String> {
    connected()?;
    sheet::hide_after_opening(&app);
    let picked = on_shell(|| {
        // the picker freezes the screen as it starts: the Sheet must be gone by then
        std::thread::sleep(Duration::from_millis(200));
        handoff::snip().then(handoff::held).flatten()
    });
    if let Some(Some(Held::Files(files))) = picked.await {
        let sent = send(&files).await;
        say(
            &app,
            if sent.is_ok() {
                "SENDING TO PHONE"
            } else {
                "PHONE NOT REACHED"
            },
        );
    }
    Ok(())
}

/// Files dragged onto the bar.
pub fn dropped(app: &AppHandle, files: Vec<PathBuf>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let files: Vec<PathBuf> = files.into_iter().filter(|f| f.is_file()).collect();
        match send(&files).await {
            Ok(()) => say(&app, "SENDING TO PHONE"),
            Err(why) => say(&app, &why.to_uppercase()),
        }
    });
}

/// Files are over the bar: says what letting go would do.
pub fn hovered(app: &AppHandle) {
    if connected().is_ok() {
        say(app, "DROP TO SEND TO PHONE");
    }
}

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Act {
    Copy,
    Open,
    Folder,
}

/// Does something with a file from the list the phone filled.
#[tauri::command]
pub async fn phone_got(id: u32, act: Act) -> Result<(), String> {
    let found = PHONE
        .lock()
        .unwrap()
        .got
        .iter()
        .find(|g| g.id == id)
        .cloned();
    let got = found
        .filter(|g| g.kind == Kind::Clip || g.path.is_file())
        .ok_or("It is no longer there")?;
    let done = match act {
        Act::Copy => copy_file(got).await,
        _ if got.kind == Kind::Clip => return Err("A text can only be copied".into()),
        Act::Open if got.kind == Kind::Other => return Err("Open it from its folder".into()),
        _ => on_shell(move || handoff::show(&got.path, act == Act::Folder)).await == Some(true),
    };
    done.then_some(()).ok_or("Windows didn't allow it".into())
}

fn file_url(path: &Path) -> Option<String> {
    tauri::Url::from_file_path(path).ok().map(String::from)
}

/// Windows' own file picker, in front of the Sheet; None when it was cancelled.
fn pick(owner: isize) -> Option<String> {
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let owner = windows::Win32::Foundation::HWND(owner as _);
        dialog.Show(Some(owner)).ok()?;
        let name = dialog
            .GetResult()
            .ok()?
            .GetDisplayName(SIGDN_FILESYSPATH)
            .ok()?;
        let path = name.to_string().ok();
        CoTaskMemFree(Some(name.0 as _));
        path
    }
}

#[tauri::command]
pub async fn phone_send_file(app: AppHandle) -> Result<(), String> {
    connected()?;
    let sheet = app
        .get_webview_window("sheet")
        .and_then(|w| Some(w.hwnd().ok()?.0 as isize));
    let picked = on_shell(move || pick(sheet.unwrap_or(0))).await;
    match picked.flatten() {
        Some(file) => send(&[file.into()]).await,
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shm_name_hashes_the_lower_cased_root() {
        let root =
            r"C:\Program Files\WindowsApps\KDEe.V.KDEConnect_26.1200.7084.0_x64__7vt06qxq7ptv8";
        let name = "DBusDaemonAddressInfo-3b011241823c72ff54f29a24033cc534caa81a90";
        assert_eq!(shm_name(root), name);
        assert_eq!(shm_name(&format!("{root}\\")), name);
    }

    #[test]
    fn file_urls_are_escaped() {
        assert_eq!(
            file_url(Path::new(r"C:\Users\A\My Files\été.pdf")).unwrap(),
            "file:///C:/Users/A/My%20Files/%C3%A9t%C3%A9.pdf"
        );
    }

    #[test]
    fn only_files_on_this_pc_are_taken() {
        let f = |u: &str| local_file(u).map(|p| p.display().to_string());
        let shot = r"C:\Users\A\Downloads\Bild 1 #2 é.png";
        assert_eq!(
            f("file:///C:/Users/A/Downloads/Bild 1 %232 é.png").as_deref(),
            Some(shot)
        );
        assert_eq!(f("https://example.com/a.png"), None);
        assert_eq!(f("file://server/share/a.png"), None);
        assert_eq!(f(r"C:\Temp\kdeconnect-abc.txt"), None);
        assert_eq!(f(""), None);
    }

    #[test]
    fn bus_loss_marks_off() {
        let mut s = PhoneState::new();
        s.reachable(true);
        s.battery(50, false);
        on_bus_closed(&mut s);
        assert_eq!(s.link, Link::Off);
        assert_eq!(s.battery, None);
        assert!(s.alerts.is_empty());
    }

    #[test]
    fn object_paths_are_split() {
        assert_eq!(part("/modules/kdeconnect", "ab"), None);
        assert_eq!(part("/modules/kdeconnect/devices/ab", "ab"), Some(""));
        assert_eq!(
            part("/modules/kdeconnect/devices/ab/battery", "ab"),
            Some("battery")
        );
        assert_eq!(part("/modules/kdeconnect/devices/abc/battery", "ab"), None);
    }

    #[test]
    #[ignore = "needs KDE Connect running"]
    fn live_bus_lists_the_paired_phone() {
        tauri::async_runtime::block_on(async {
            let c = connect().await.expect("bus");
            let id = device(&c).await.expect("a paired phone");
            let mut s = PhoneState::new();
            load(&c, &id, &mut s).await;
            println!(
                "link {:?}, battery {:?}, {} alerts",
                s.link,
                s.battery,
                s.alerts.len()
            );
            assert!(!s.name.is_empty() && s.link != Link::Off && s.unread.is_empty());
        });
    }

    #[test]
    #[ignore = "needs the phone on the same Wi-Fi"]
    fn live_reachable_phone_has_plugins() {
        tauri::async_runtime::block_on(async {
            let c = connect().await.expect("bus");
            let id = device(&c).await.expect("a paired phone");
            let xml: String = call(
                &c,
                &object(&id, ""),
                "org.freedesktop.DBus.Introspectable",
                "Introspect",
                &(),
            )
            .await
            .unwrap()
            .body()
            .deserialize()
            .unwrap();
            for p in [
                "battery",
                "notifications",
                "findmyphone",
                "share",
                "clipboard",
                "telephony",
            ] {
                assert!(
                    xml.contains(&format!("<node name=\"{p}\"")),
                    "{p} is missing"
                );
            }
            let mut s = PhoneState::new();
            load(&c, &id, &mut s).await;
            println!("battery {:?}, {} alerts", s.battery, s.alerts.len());
            assert!(s.battery.is_some());
            assert!(
                s.alerts
                    .iter()
                    .all(|a| !a.text.contains("<b>") && !a.text.contains("<br"))
            );
        });
    }
}

//! Seek: finds apps, Windows Settings pages and the user's own files by name, offline.
//! The list is read when Seek opens and dropped when it closes; nothing runs in between.

use crate::sheet::{self, Mode};
use crate::{geometry, icons};
use serde::Serialize;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_HIDDEN;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, Common::ITEMIDLIST, FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads,
    FOLDERID_Music, FOLDERID_Pictures, FOLDERID_SkyDrive, FOLDERID_Videos, IEnumShellItems,
    IShellItem, KF_FLAG_DEFAULT, SHCreateItemFromParsingName, SHFILEINFOW, SHGFI_ICON,
    SHGFI_LARGEICON, SHGFI_PIDL, SHGetFileInfoW, SHGetKnownFolderPath, SHParseDisplayName, SIGDN,
    SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, DestroyIcon, SW_SHOWNORMAL,
};
use windows::core::{HSTRING, PCWSTR, w};

#[derive(Serialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    App,
    Setting,
    Folder,
    File,
}

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Hit {
    pub kind: Kind,
    pub name: String,
    /// Where it is, shown beside the name.
    pub detail: String,
    /// What opens it.
    pub target: String,
    /// Other words that find it.
    #[serde(skip)]
    words: &'static str,
}

/// Folders full of files nobody looks for by name.
const SKIP: [&str; 8] = [
    "node_modules",
    "site-packages",
    "target",
    "__pycache__",
    "venv",
    "dist",
    "build",
    "$recycle.bin",
];
/// shortcut: folders beyond this many entries are left out, raise it if someone's files are missing
const MAX_FILES: usize = 300_000;

/// Name, other words, page.
const SETTINGS: &[(&str, &str, &str)] = &[
    (
        "About this PC",
        "system specs version windows edition ram processor device name",
        "about",
    ),
    ("Accounts", "user profile email your info", "yourinfo"),
    ("Activation", "licence license product key", "activation"),
    ("Airplane mode", "flight radio", "network-airplanemode"),
    (
        "App startup",
        "autostart start with windows boot",
        "startupapps",
    ),
    (
        "Background",
        "wallpaper desktop picture",
        "personalization-background",
    ),
    (
        "Battery and power",
        "sleep saver energy plan charging",
        "powersleep",
    ),
    (
        "Bluetooth and devices",
        "headphones pair wireless",
        "bluetooth",
    ),
    ("Camera privacy", "webcam permission", "privacy-webcam"),
    ("Clipboard", "copy paste history", "clipboard"),
    ("Colours", "colors accent dark light mode theme", "colors"),
    ("Date and time", "clock timezone time zone", "dateandtime"),
    ("Default apps", "browser file type open with", "defaultapps"),
    (
        "Display",
        "screen resolution brightness scale monitor refresh rate hdr",
        "display",
    ),
    (
        "Do not disturb",
        "focus notifications quiet",
        "notifications",
    ),
    ("Ethernet", "wired lan cable network", "network-ethernet"),
    ("Fonts", "typeface", "fonts"),
    ("Game Bar", "xbox capture", "gaming-gamebar"),
    ("Game Mode", "gaming performance", "gaming-gamemode"),
    (
        "Graphics",
        "gpu nvidia amd hardware acceleration",
        "display-advancedgraphics",
    ),
    (
        "Installed apps",
        "uninstall remove programs features",
        "appsfeatures",
    ),
    ("Keyboard", "typing sticky keys", "easeofaccess-keyboard"),
    (
        "Language and region",
        "locale input country",
        "regionlanguage",
    ),
    ("Location privacy", "gps permission", "privacy-location"),
    ("Lock screen", "screensaver", "lockscreen"),
    ("Magnifier", "zoom accessibility", "easeofaccess-magnifier"),
    ("Microphone privacy", "mic permission", "privacy-microphone"),
    (
        "Mobile hotspot",
        "tethering share internet",
        "network-mobilehotspot",
    ),
    ("Mouse", "pointer cursor speed scroll", "mousetouchpad"),
    (
        "Mouse pointer",
        "cursor size accessibility",
        "easeofaccess-mousepointer",
    ),
    (
        "Multitasking",
        "snap windows desktops alt tab",
        "multitasking",
    ),
    (
        "Network and internet",
        "status connection data usage",
        "network-status",
    ),
    ("Night light", "blue light warm", "nightlight"),
    ("Notifications", "alerts banners", "notifications"),
    ("Optional features", "add feature", "optionalfeatures"),
    ("Printers and scanners", "print scan", "printers"),
    ("Privacy and security", "permissions", "privacy"),
    ("Proxy", "network", "network-proxy"),
    ("Recovery", "reset restore factory", "recovery"),
    (
        "Sign-in options",
        "password pin fingerprint face hello",
        "signinoptions",
    ),
    (
        "Sound",
        "audio volume speaker output input microphone",
        "sound",
    ),
    (
        "Start menu",
        "personalisation layout",
        "personalization-start",
    ),
    ("Storage", "disk space cleanup drive", "storagesense"),
    ("Taskbar", "hide icons", "taskbar"),
    ("Themes", "personalisation look", "themes"),
    ("Touchpad", "gestures trackpad", "devices-touchpad"),
    ("Troubleshoot", "fix problem", "troubleshoot"),
    ("USB", "devices", "usb"),
    (
        "Visual effects",
        "animation transparency accessibility",
        "easeofaccess-visualeffects",
    ),
    ("Volume mixer", "app sound audio", "apps-volume"),
    ("VPN", "private network", "network-vpn"),
    ("Wi-Fi", "wifi wireless internet network", "network-wifi"),
    (
        "Windows Security",
        "defender antivirus firewall virus",
        "windowsdefender",
    ),
    ("Windows Update", "updates upgrade patch", "windowsupdate"),
];

fn settings() -> Vec<Hit> {
    let hit = |(name, words, page): &(&str, &'static str, &str)| Hit {
        kind: Kind::Setting,
        name: (*name).into(),
        detail: "Windows Settings".into(),
        target: format!("ms-settings:{page}"),
        words,
    };
    SETTINGS.iter().map(hit).collect()
}

/// 0: the whole name, 1: its start, 2: starts of words in it, 3: anywhere in it.
/// `query` is already lower case.
fn score(query: &str, name: &str) -> Option<u32> {
    let name = name.to_lowercase();
    if name == query {
        return Some(0);
    }
    if name.starts_with(query) {
        return Some(1);
    }
    let mut worst = 2;
    for word in query.split_whitespace() {
        let mut places = name.match_indices(word).peekable();
        places.peek()?;
        let starts = |at: usize| !name[..at].ends_with(char::is_alphanumeric);
        if !places.any(|(at, _)| starts(at)) {
            worst = 3;
        }
    }
    Some(worst)
}

/// The best matches, at most five of a kind, grouped by kind with the best group first.
pub fn best(query: &str, items: &[Hit]) -> Vec<Hit> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    let rate = |h: &Hit| {
        let words = || score(&query, h.words).map(|s| s.max(2));
        score(&query, &h.name).or_else(words)
    };
    let mut found: Vec<_> = items
        .iter()
        .filter_map(|h| Some(((rate(h)?, h.kind, h.name.len(), &h.name), h)))
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    let mut kinds: Vec<Kind> = Vec::new();
    for (_, h) in &found {
        if !kinds.contains(&h.kind) {
            kinds.push(h.kind);
        }
    }
    let of = |k: Kind| found.iter().filter(move |(_, h)| h.kind == k).take(5);
    kinds
        .into_iter()
        .flat_map(of)
        .map(|(_, h)| (*h).clone())
        .collect()
}

/// The shell needs COM on the thread that calls it.
pub(crate) fn com() {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
}

/// Every app in the Start menu's list, Store apps included.
fn apps() -> Vec<Hit> {
    let text = |i: &IShellItem, form: SIGDN| unsafe {
        let p = i.GetDisplayName(form).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s
    };
    let read = || -> windows::core::Result<Vec<Hit>> {
        let mut out = Vec::new();
        unsafe {
            let folder: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None)?;
            let all: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
            loop {
                let mut one = [None];
                let _ = all.Next(&mut one, None);
                let [Some(item)] = one else { break };
                let name = text(&item, SIGDN_NORMALDISPLAY);
                let id = text(&item, SIGDN_PARENTRELATIVEPARSING);
                if let (Some(name), Some(id)) = (name, id) {
                    out.push(Hit {
                        kind: Kind::App,
                        name,
                        detail: String::new(),
                        target: format!("shell:AppsFolder\\{id}"),
                        words: "",
                    });
                }
            }
        }
        Ok(out)
    };
    read().unwrap_or_default()
}

/// The user's own folders, wherever they were moved to.
fn roots() -> Vec<PathBuf> {
    [
        FOLDERID_Desktop,
        FOLDERID_Documents,
        FOLDERID_Downloads,
        FOLDERID_Pictures,
        FOLDERID_Music,
        FOLDERID_Videos,
        FOLDERID_SkyDrive,
    ]
    .iter()
    .filter_map(|id| unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let path = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        path.map(PathBuf::from)
    })
    .collect()
}

fn walk(roots: &[PathBuf]) -> Vec<Hit> {
    let lower = |p: &Path| PathBuf::from(p.to_string_lossy().to_lowercase());
    let inside = |p: &PathBuf| {
        roots
            .iter()
            .any(|r| lower(p) != lower(r) && lower(p).starts_with(lower(r)))
    };
    let mut todo: Vec<PathBuf> = roots.iter().filter(|p| !inside(p)).cloned().collect();
    todo.dedup();
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    let mut out = Vec::new();
    while let Some(dir) = todo.pop() {
        let place = dir.to_string_lossy();
        let detail = match place.strip_prefix(&home) {
            Some(rest) if !home.is_empty() => format!("~{rest}"),
            _ => place.to_string(),
        };
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let (Ok(kind), Ok(meta)) = (entry.file_type(), entry.metadata()) else {
                continue;
            };
            let name = entry.file_name().to_string_lossy().into_owned();
            // links can lead back to where they came from
            if kind.is_symlink() || meta.file_attributes() & FILE_ATTRIBUTE_HIDDEN.0 != 0 {
                continue;
            }
            if kind.is_dir() {
                if name.starts_with('.') || SKIP.contains(&name.to_lowercase().as_str()) {
                    continue;
                }
                todo.push(entry.path());
            }
            if out.len() >= MAX_FILES {
                return out;
            }
            out.push(Hit {
                kind: if kind.is_dir() {
                    Kind::Folder
                } else {
                    Kind::File
                },
                name,
                detail: detail.clone(),
                target: entry.path().to_string_lossy().into_owned(),
                words: "",
            });
        }
    }
    out
}

/// Opens an item of the list the way a double-click in File Explorer does.
fn open(items: &[Hit], target: &str) -> Result<(), String> {
    let item = items.iter().find(|h| h.target == target);
    let item = item.ok_or("Not in the search results")?;
    if matches!(item.kind, Kind::File | Kind::Folder) && !Path::new(target).exists() {
        return Err("It is no longer there".into());
    }
    let folder = Path::new(target)
        .parent()
        .filter(|_| item.kind == Kind::File);
    let folder = folder.map(HSTRING::from);
    let r = unsafe {
        // so that the app opens in front
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let dir = folder
            .as_ref()
            .map_or(PCWSTR::null(), |f| PCWSTR(f.as_ptr()));
        ShellExecuteW(None, None, &HSTRING::from(target), None, dir, SW_SHOWNORMAL)
    };
    // Windows' own rule: 32 and below are errors
    if r.0 as isize > 32 {
        Ok(())
    } else {
        Err("Windows could not open it".into())
    }
}

fn icon_of(target: &str) -> Option<String> {
    unsafe {
        let mut id: *mut ITEMIDLIST = std::ptr::null_mut();
        SHParseDisplayName(&HSTRING::from(target), None, &mut id, 0, None).ok()?;
        let mut info = SHFILEINFOW::default();
        let ok = SHGetFileInfoW(
            PCWSTR(id as _),
            Default::default(),
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_PIDL | SHGFI_ICON | SHGFI_LARGEICON,
        );
        CoTaskMemFree(Some(id as _));
        if ok == 0 || info.hIcon.is_invalid() {
            return None;
        }
        let url = icons::png_url_colour(info.hIcon);
        let _ = DestroyIcon(info.hIcon);
        url
    }
}

static LIST: Mutex<Vec<Hit>> = Mutex::new(Vec::new());
/// Counts openings: a slow read must not fill the list of a Seek that was closed.
static OPENING: AtomicU64 = AtomicU64::new(0);

/// Reads the list in the background. The page is told ("seek-ready") when there is more in it.
pub fn load(app: &AppHandle) {
    let mine = OPENING.fetch_add(1, Ordering::SeqCst) + 1;
    *LIST.lock().unwrap() = settings();
    let app = app.clone();
    std::thread::spawn(move || {
        com();
        for read in [apps, || walk(&roots())] {
            let more = read();
            let mut list = LIST.lock().unwrap();
            if OPENING.load(Ordering::SeqCst) != mine {
                return;
            }
            list.extend(more);
            drop(list);
            let _ = app.emit("seek-ready", ());
        }
    });
}

pub fn unload() {
    OPENING.fetch_add(1, Ordering::SeqCst);
    *LIST.lock().unwrap() = Vec::new();
}

#[tauri::command]
pub async fn seek(query: String) -> Vec<Hit> {
    best(&query, &LIST.lock().unwrap())
}

/// On a thread of its own: the shell can take its time, and needs COM.
pub(crate) async fn on_shell<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let run = move || {
        std::thread::spawn(move || {
            com();
            work()
        })
        .join()
        .ok()
    };
    tauri::async_runtime::spawn_blocking(run).await.ok()?
}

#[tauri::command]
pub async fn seek_open(app: AppHandle, target: String) -> Result<(), String> {
    let item = LIST
        .lock()
        .unwrap()
        .iter()
        .find(|h| h.target == target)
        .cloned();
    let items: Vec<Hit> = item.into_iter().collect();
    let done = on_shell(move || open(&items, &target)).await;
    done.unwrap_or(Err("Windows could not open it".into()))?;
    sheet::hide_after_opening(&app);
    Ok(())
}

#[tauri::command]
pub async fn seek_icon(target: String) -> Option<String> {
    let known = LIST.lock().unwrap().iter().any(|h| h.target == target);
    if !known {
        return None;
    }
    on_shell(move || icon_of(&target)).await?
}

/// Alt + Space, or the label on the Sheet: opens Seek, or closes it when it is open.
#[tauri::command]
pub fn toggle_seek(app: AppHandle) {
    let bar_shown = |b: WebviewWindow| b.is_visible().unwrap_or(false);
    if !app.get_webview_window("bar").is_some_and(bar_shown) {
        return; // a fullscreen game or video is on
    }
    let Some(w) = sheet::window(&app) else { return };
    if w.is_visible().unwrap_or(false) && sheet::mode() == Mode::Seek {
        sheet::hide(&app, &w);
        return;
    }
    let monitors = crate::monitors(&app);
    let Some(m) = geometry::primary(&monitors) else {
        return;
    };
    load(&app);
    sheet::open_as(&app, &w, Mode::Seek, geometry::seek_rect(m));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(kind: Kind, name: &str) -> Hit {
        Hit {
            kind,
            name: name.into(),
            detail: String::new(),
            target: name.into(),
            words: "",
        }
    }
    fn names(query: &str, items: &[Hit]) -> Vec<String> {
        best(query, items).into_iter().map(|h| h.name).collect()
    }

    #[test]
    fn start_of_name_beats_middle() {
        let items = ["Encoder", "Visual Studio Code", "Codec", "code"].map(|n| hit(Kind::File, n));
        assert_eq!(
            names("code", &items),
            ["code", "Codec", "Visual Studio Code", "Encoder"]
        );
    }

    #[test]
    fn word_starts_match() {
        for name in ["Visual Studio Code", "my-code.txt", "my_code", "(code)"] {
            assert!(score("code", name) < score("code", "decoder"), "{name}");
        }
    }

    #[test]
    fn all_words_must_match() {
        assert!(score("tax 2026", "2026 tax return.pdf").is_some());
        assert!(score("tax 2025", "2026 tax return.pdf").is_none());
    }

    #[test]
    fn case_is_ignored() {
        assert_eq!(names("BRAVE", &[hit(Kind::App, "brave")]), ["brave"]);
        assert_eq!(names("brave", &[hit(Kind::App, "BRAVE")]), ["BRAVE"]);
    }

    #[test]
    fn apps_come_before_files_on_a_tie() {
        let items = [Kind::File, Kind::Folder, Kind::Setting, Kind::App].map(|k| hit(k, "Music"));
        let kinds: Vec<Kind> = best("music", &items).iter().map(|h| h.kind).collect();
        assert_eq!(kinds, [Kind::App, Kind::Setting, Kind::Folder, Kind::File]);
    }

    #[test]
    fn five_of_a_kind_at_most() {
        let mut items: Vec<Hit> = (0..20)
            .map(|i| hit(Kind::File, &format!("note {i}")))
            .collect();
        items.extend((0..20).map(|i| hit(Kind::App, &format!("a note {i}"))));
        let found = best("note", &items);
        assert_eq!(found.iter().filter(|h| h.kind == Kind::File).count(), 5);
        assert_eq!(found.iter().filter(|h| h.kind == Kind::App).count(), 5);
    }

    #[test]
    fn settings_are_found_by_other_words() {
        let found = best("wifi", &settings());
        assert_eq!(found[0].target, "ms-settings:network-wifi");
        assert_eq!(best("wallpaper", &settings())[0].name, "Background");
        assert!(
            settings()
                .iter()
                .all(|h| h.target.starts_with("ms-settings:"))
        );
    }

    #[test]
    fn empty_query_finds_nothing() {
        assert!(best("  ", &[hit(Kind::App, "x")]).is_empty());
    }

    fn tree(name: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("stip-ple-seek-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for d in [
            "work/deep",
            "node_modules/x",
            ".git",
            "Target",
            "old_env/Lib/site-packages",
        ] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        for f in [
            "a.txt",
            "work/deep/b.txt",
            "node_modules/x/c.txt",
            ".git/d.txt",
            "Target/e.txt",
            "old_env/Lib/site-packages/f.txt",
        ] {
            std::fs::write(root.join(f), "").unwrap();
        }
        root
    }
    fn found(items: &[Hit]) -> Vec<&str> {
        let mut n: Vec<&str> = items.iter().map(|h| h.name.as_str()).collect();
        n.sort();
        n
    }

    #[test]
    fn walk_skips_tool_folders() {
        let root = tree("skip");
        let items = walk(std::slice::from_ref(&root));
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(
            found(&items),
            ["Lib", "a.txt", "b.txt", "deep", "old_env", "work"]
        );
        let b = items.iter().find(|h| h.name == "b.txt").unwrap();
        assert!(b.detail.ends_with("deep") && b.target.ends_with("b.txt"));
        assert_eq!(b.kind, Kind::File);
    }

    #[test]
    fn links_are_not_followed() {
        let root = tree("links");
        // a junction, which needs no administrator, back to the top
        let made = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(root.join("loop"))
            .arg(&root)
            .output()
            .unwrap();
        assert!(made.status.success());
        let items = walk(std::slice::from_ref(&root));
        std::fs::remove_dir(root.join("loop")).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(items.iter().filter(|h| h.name == "a.txt").count(), 1);
    }

    #[test]
    fn nested_roots_are_read_once() {
        let root = tree("nested");
        let items = walk(&[root.join("work"), root.clone()]);
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(items.iter().filter(|h| h.name == "b.txt").count(), 1);
    }

    #[test]
    fn unknown_targets_are_refused() {
        assert!(open(&settings(), "C:\\Windows\\notepad.exe").is_err());
    }

    #[test]
    fn opening_a_missing_file_reports_it() {
        let gone = hit(Kind::File, "C:\\no-such-folder\\x.txt");
        assert_eq!(
            open(&[gone], "C:\\no-such-folder\\x.txt").unwrap_err(),
            "It is no longer there"
        );
    }

    #[test]
    #[ignore = "reads this PC"]
    fn live_apps_and_files() {
        com();
        let t = std::time::Instant::now();
        let apps = apps();
        println!("{} apps in {:?}", apps.len(), t.elapsed());
        assert!(!best("calculator", &apps).is_empty());
        let icon = icon_of(&best("calculator", &apps)[0].target);
        assert!(icon.unwrap().starts_with("data:image/png"));
        let t = std::time::Instant::now();
        let files = walk(&roots());
        println!("{} files in {:?}", files.len(), t.elapsed());
        assert!(t.elapsed().as_secs() < 2);
        let t = std::time::Instant::now();
        best("re", &files);
        println!("one search in {:?}", t.elapsed());
    }
}

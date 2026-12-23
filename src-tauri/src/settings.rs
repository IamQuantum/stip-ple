//! What the person chose on the settings page: one value, kept in one row and told to both windows.

use crate::sound::Style;
use crate::{claude, keys, store};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Mutex, mpsc};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_autostart::ManagerExt;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey, VK_SPACE,
};

const KEY: &str = "settings";
const HOTKEY: i32 = 1;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Shortcut {
    CtrlSpace,
    Off,
    #[serde(other)]
    AltSpace,
}

/// Who answers in the Claude tab.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Agent {
    Chatgpt,
    #[serde(other)]
    Claude,
}

/// A tile's place and size in columns and rows.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Tile {
    id: String,
    x: u8,
    y: u8,
    w: u8,
    h: u8,
}

/// The time and Home are always there, so they have no switch.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub pill_song: bool,
    pub pill_phone: bool,
    pub pill_weather: bool,
    pub pill_battery: bool,
    pub tab_phone: bool,
    pub tab_notes: bool,
    pub tab_claude: bool,
    pub agent: Agent,
    pub mood: bool,
    pub sounds: bool,
    pub sound_style: Style,
    /// 0 to 100
    pub sound_volume: u8,
    pub sound_pulses: bool,
    pub sound_toggles: bool,
    pub shortcut: Shortcut,
    /// The Windows key opens the Sheet in place of Start.
    pub win_key: bool,
    pub updates: bool,
    /// Pictures from the phone go on the clipboard.
    pub phone_pictures: bool,
    /// The first-run setup is still to do.
    pub setup: bool,
    /// Where the tiles of each tab are; the page repairs it.
    pub tiles: BTreeMap<String, Vec<Tile>>,
    /// The person's own themes; the page checks what goes in.
    pub inks: Vec<BTreeMap<String, String>>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            pill_song: true,
            pill_phone: true,
            pill_weather: false,
            pill_battery: false,
            tab_phone: true,
            tab_notes: true,
            tab_claude: true,
            agent: Agent::Claude,
            mood: false,
            sounds: false,
            sound_style: Style::Soft,
            sound_volume: 80,
            sound_pulses: true,
            sound_toggles: true,
            shortcut: Shortcut::AltSpace,
            win_key: false,
            updates: true,
            phone_pictures: true,
            setup: false,
            tiles: BTreeMap::new(),
            inks: Vec::new(),
        }
    }
}

fn read(text: &str) -> Settings {
    serde_json::from_str(text).unwrap_or_default()
}

/// Changes the shortcut; when the new one is taken, the old one comes back.
fn swap(
    mut register: impl FnMut(Shortcut) -> bool,
    old: Shortcut,
    new: Shortcut,
) -> Result<(), String> {
    if old == new || register(new) {
        return Ok(());
    }
    register(old);
    Err("Another program uses that shortcut".into())
}

/// Takes the shortcut in place of the one before. Only on the thread that owns the bar's window.
pub fn register(hwnd: HWND, shortcut: Shortcut) -> bool {
    let _ = unsafe { UnregisterHotKey(Some(hwnd), HOTKEY) };
    let key = match shortcut {
        Shortcut::AltSpace => MOD_ALT,
        Shortcut::CtrlSpace => MOD_CONTROL,
        Shortcut::Off => return true,
    };
    unsafe { RegisterHotKey(Some(hwnd), HOTKEY, key | MOD_NOREPEAT, VK_SPACE.0 as u32) }.is_ok()
}

fn change_shortcut(app: &AppHandle, old: Shortcut, new: Shortcut) -> Result<(), String> {
    let (tx, rx) = mpsc::channel();
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(Ok(hwnd)) = a.get_webview_window("bar").map(|b| b.hwnd()) {
            let _ = tx.send(swap(|s| register(hwnd, s), old, new));
        }
    });
    rx.recv().unwrap_or(Ok(()))
}

pub fn load() -> Settings {
    read(&store::setting(KEY))
}

#[tauri::command]
pub async fn settings() -> Settings {
    load()
}

#[tauri::command]
pub async fn settings_set(app: AppHandle, settings: Settings) -> Result<(), String> {
    // one change at a time, or two quick ones could leave the wrong shortcut on
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap();
    let old = load();
    change_shortcut(&app, old.shortcut, settings.shortcut)?;
    store::set_setting(KEY, &serde_json::to_string(&settings).unwrap_or_default());
    keys::WIN_OPENS.store(settings.win_key, Ordering::Relaxed);
    let agent = settings.agent;
    let _ = app.emit("settings", settings);
    if agent != old.agent {
        claude::other_agent(&app);
    }
    Ok(())
}

/// A new file for the theme; one that is already there is never replaced.
fn write_theme(folder: &Path, name: &str, text: &str) -> std::io::Result<PathBuf> {
    let name: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .take(24)
        .collect();
    let mut n = 1;
    loop {
        let number = if n > 1 {
            format!(" {n}")
        } else {
            String::new()
        };
        let path = folder.join(format!("stip-ple theme {name}{number}.json"));
        match std::fs::File::create_new(&path) {
            Ok(mut f) => return f.write_all(text.as_bytes()).map(|_| path),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 100 => n += 1,
            Err(e) => return Err(e),
        }
    }
}

/// Saves a theme in Downloads and shows it there.
#[tauri::command]
pub async fn theme_file(app: AppHandle, name: String, text: String) -> Result<(), String> {
    let folder = app.path().download_dir().map_err(|e| e.to_string())?;
    let path = write_theme(&folder, &name, &text).map_err(|_| "It couldn't be saved")?;
    let _ = app.run_on_main_thread(move || {
        crate::handoff::show(&path, true);
    });
    Ok(())
}

/// A new install starts with the setup; one that was used before doesn't.
pub fn first_run() {
    if ["autostart", KEY, "ink"]
        .iter()
        .all(|k| store::setting(k).is_empty())
    {
        let new = Settings {
            setup: true,
            ..Default::default()
        };
        store::set_setting(KEY, &serde_json::to_string(&new).unwrap_or_default());
    }
}

/// Start with Windows: turned on once, at the first launch of a release build (a debug build would
/// register target\debug, which needs the Vite dev server). After that it is the person's choice.
pub fn first_autostart(app: &AppHandle) {
    if cfg!(debug_assertions) || !store::setting("autostart").is_empty() {
        return;
    }
    if app.autolaunch().enable().is_ok() {
        store::set_setting("autostart", "asked");
    }
}

#[tauri::command]
pub async fn autostart(app: AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command]
pub async fn autostart_set(app: AppHandle, on: bool) -> bool {
    let launch = app.autolaunch();
    let _ = if on {
        launch.enable()
    } else {
        launch.disable()
    };
    launch.is_enabled().unwrap_or(false)
}

/// The Windows taskbar comes back as the app ends.
#[tauri::command]
pub fn quit(app: AppHandle) {
    app.exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_or_damaged_settings_are_the_defaults() {
        for text in ["", "{", "3", "{}", r#"{"later":1}"#] {
            assert_eq!(read(text), Settings::default(), "{text}");
        }
        assert_eq!(
            read(r#"{"shortcut":"win-space","mood":true}"#),
            Settings {
                mood: true,
                ..Default::default()
            }
        );
    }

    #[test]
    fn a_new_setting_keeps_the_others() {
        // written by a version that knew only these two
        let s = read(r#"{"pillSong":false,"shortcut":"ctrl-space"}"#);
        assert!(!s.pill_song && s.pill_phone && s.tab_claude);
        assert_eq!(s.shortcut, Shortcut::CtrlSpace);
        assert_eq!(read(&serde_json::to_string(&s).unwrap()), s);
    }

    #[test]
    fn the_places_of_the_tiles_are_kept() {
        let text = r#"{"mood":true,"tiles":{"home":[{"id":"clock","x":2,"y":4,"w":2,"h":4}]}}"#;
        let s = read(text);
        assert!(s.mood && s.tiles["home"][0].y == 4);
        assert_eq!(read(&serde_json::to_string(&s).unwrap()), s);
    }

    #[test]
    fn a_theme_file_stays_in_its_folder_and_replaces_nothing() {
        let folder = std::env::temp_dir().join(format!("stip-ple-themes-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let write = |name| write_theme(&folder, name, "{}").unwrap();
        for (name, file) in [
            ("Düsk", "stip-ple theme Düsk.json"),
            ("Düsk", "stip-ple theme Düsk 2.json"),
            (r"..\..\a:b", "stip-ple theme ------a-b.json"),
        ] {
            assert_eq!(write(name), folder.join(file));
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_taken_shortcut_keeps_the_old_one() {
        let mut asked = Vec::new();
        let taken = |s: Shortcut| {
            asked.push(s);
            s != Shortcut::CtrlSpace
        };
        assert!(swap(taken, Shortcut::AltSpace, Shortcut::CtrlSpace).is_err());
        assert_eq!(asked, [Shortcut::CtrlSpace, Shortcut::AltSpace]);
        assert!(swap(|_| true, Shortcut::AltSpace, Shortcut::Off).is_ok());
        // choosing the same one again asks Windows for nothing
        assert!(swap(|_| false, Shortcut::Off, Shortcut::Off).is_ok());
    }
}

//! What the person chose on the settings page: one value, kept in one row and told to both windows.

use crate::sound::Style;
use crate::store;
use serde::{Deserialize, Serialize};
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
    pub mood: bool,
    pub sounds: bool,
    pub sound_style: Style,
    /// 0 to 100
    pub sound_volume: u8,
    pub sound_pulses: bool,
    pub sound_toggles: bool,
    pub shortcut: Shortcut,
    pub updates: bool,
    /// Pictures from the phone go on the clipboard.
    pub phone_pictures: bool,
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
            mood: false,
            sounds: false,
            sound_style: Style::Soft,
            sound_volume: 80,
            sound_pulses: true,
            sound_toggles: true,
            shortcut: Shortcut::AltSpace,
            updates: true,
            phone_pictures: true,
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
    change_shortcut(&app, load().shortcut, settings.shortcut)?;
    store::set_setting(KEY, &serde_json::to_string(&settings).unwrap_or_default());
    let _ = app.emit("settings", settings);
    Ok(())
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

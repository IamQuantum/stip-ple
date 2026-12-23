//! Takes over the volume keys so the Windows 11 volume pop-up never shows; the Dot pulses instead.
//! (The pop-up is not a window that can be found or hidden, so the keys must not reach the shell.)
//! The Windows key, pressed alone, can open the Sheet in place of Start.

use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::AppHandle;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, VK_VOLUME_DOWN,
    VK_VOLUME_MUTE, VK_VOLUME_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG,
    SetWindowsHookExW, WH_KEYBOARD_LL, WM_KEYDOWN, WM_SYSKEYDOWN,
};

use crate::{audio, clipboard, settings, sheet};

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum KeyAction {
    VolumeUp,
    VolumeDown,
    Mute,
}

/// Windows' own step for one press.
pub const VOLUME_STEP: f64 = 2.0;

pub fn action_for(vk: u32, _injected: bool) -> Option<KeyAction> {
    match vk {
        v if v == VK_VOLUME_UP.0 as u32 => Some(KeyAction::VolumeUp),
        v if v == VK_VOLUME_DOWN.0 as u32 => Some(KeyAction::VolumeDown),
        v if v == VK_VOLUME_MUTE.0 as u32 => Some(KeyAction::Mute),
        _ => None,
    }
}

/// The person wants the Windows key for the Sheet.
pub static WIN_OPENS: AtomicBool = AtomicBool::new(false);
/// A fullscreen app hides the bar; the Windows key is Start's again.
pub static BAR_HIDDEN: AtomicBool = AtomicBool::new(false);

/// No keyboard has this key and no program listens to it.
const NOTHING: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

/// Follows the Windows key; true when it is let go with nothing pressed in between. `alone`: down,
/// and no other key since. `ours`: the setting is on, the bar is there and no Ctrl, Shift or Alt
/// is held.
fn win_alone(alone: &Cell<bool>, vk: u32, down: bool, ours: impl Fn() -> bool) -> bool {
    let win = vk == VK_LWIN.0 as u32 || vk == VK_RWIN.0 as u32;
    match (win, down) {
        // held down, it repeats
        (true, true) => alone.set(alone.get() || ours()),
        (true, false) => return alone.replace(false),
        (false, true) => alone.set(false),
        (false, false) => {}
    }
    false
}

fn win_is_ours() -> bool {
    let held = |k: VIRTUAL_KEY| unsafe { GetAsyncKeyState(k.0 as i32) } < 0;
    WIN_OPENS.load(Ordering::Relaxed)
        && !BAR_HIDDEN.load(Ordering::Relaxed)
        && ![VK_CONTROL, VK_SHIFT, VK_MENU].into_iter().any(held)
}

thread_local!(static ALONE: Cell<bool> = const { Cell::new(false) });

unsafe extern "system" fn hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let k = unsafe { &*(lp.0 as *const KBDLLHOOKSTRUCT) };
        let injected = k.flags.contains(LLKHF_INJECTED);
        let down = wp.0 as u32 == WM_KEYDOWN || wp.0 as u32 == WM_SYSKEYDOWN;
        if ALONE.with(|a| win_alone(a, k.vkCode, down, win_is_ours)) {
            // Keys sent from here arrive before the one at hand, so Windows sees a shortcut and
            // keeps Start shut. The release itself goes on, or the key would be stuck.
            clipboard::press(&[NOTHING]);
            if let Some(app) = APP.get() {
                let a = app.clone();
                let _ = app.run_on_main_thread(move || sheet::toggle(a, true));
            }
        }
        if let Some(action) = action_for(k.vkCode, injected) {
            if let (true, Some(app)) = (down, APP.get()) {
                // never block here: Windows drops slow keyboard hooks
                let _ = app.run_on_main_thread(move || match action {
                    KeyAction::VolumeUp => audio::step_volume(VOLUME_STEP),
                    KeyAction::VolumeDown => audio::step_volume(-VOLUME_STEP),
                    KeyAction::Mute => audio::toggle_mute(),
                });
            }
            // swallowed (down and up): the shell never sees it, so its pop-up never shows
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

static APP: OnceLock<AppHandle> = OnceLock::new();

/// Low-level keyboard hook on its own thread with its own message loop: Windows silently drops
/// a keyboard hook whose thread is slow to answer, and the UI thread can be busy.
pub fn install(app: &AppHandle) {
    let _ = APP.set(app.clone());
    WIN_OPENS.store(settings::load().win_key, Ordering::Relaxed);
    std::thread::Builder::new()
        .name("volume-keys".into())
        .spawn(|| unsafe {
            let module = GetModuleHandleW(None).ok();
            if SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), module.map(|m| m.into()), 0).is_err() {
                return;
            }
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {}
        })
        .ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_keys_map_to_actions() {
        assert_eq!(
            action_for(VK_VOLUME_UP.0 as u32, false),
            Some(KeyAction::VolumeUp)
        );
        assert_eq!(
            action_for(VK_VOLUME_DOWN.0 as u32, false),
            Some(KeyAction::VolumeDown)
        );
        assert_eq!(
            action_for(VK_VOLUME_MUTE.0 as u32, false),
            Some(KeyAction::Mute)
        );
    }

    /// How often the keys open the Sheet, `+` for down and `-` for up.
    fn opened(keys: &[(char, char)], ours: bool) -> usize {
        let alone = Cell::new(false);
        let code = |k| match k {
            'W' => VK_LWIN.0 as u32,
            'R' => VK_RWIN.0 as u32,
            k => k as u32,
        };
        keys.iter()
            .filter(|&&(way, k)| win_alone(&alone, code(k), way == '+', || ours))
            .count()
    }

    #[test]
    fn the_windows_key_alone_opens_the_sheet() {
        for k in ['W', 'R'] {
            assert_eq!(opened(&[('+', k), ('-', k)], true), 1);
            assert_eq!(opened(&[('+', k), ('-', k)], false), 0);
        }
        // held, it repeats
        assert_eq!(opened(&[('+', 'W'), ('+', 'W'), ('-', 'W')], true), 1);
        // a key let go meanwhile was pressed before
        let late = [('+', 'A'), ('+', 'W'), ('-', 'A'), ('-', 'W')];
        assert_eq!(opened(&late, true), 1);
    }

    #[test]
    fn a_windows_shortcut_stays_one() {
        let e = [('+', 'W'), ('+', 'E'), ('-', 'E'), ('-', 'W')];
        assert_eq!(opened(&e, true), 0);
        // after Win + L the locked screen keeps the key's release from us
        let after_lock = [('+', 'W'), ('+', 'L'), ('+', 'W'), ('-', 'W')];
        assert_eq!(opened(&after_lock, true), 1);
    }

    #[test]
    fn other_keys_pass_through() {
        assert_eq!(action_for('A' as u32, false), None);
        assert_eq!(action_for('A' as u32, true), None);
    }

    #[test]
    fn synthetic_volume_keys_are_taken_too() {
        // vendor hotkey tools (Armoury Crate) may send the volume keys as injected input
        assert_eq!(
            action_for(VK_VOLUME_UP.0 as u32, true),
            Some(KeyAction::VolumeUp)
        );
    }
}

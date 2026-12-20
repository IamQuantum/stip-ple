//! Takes over the volume keys so the Windows 11 volume pop-up never shows; the Dot pulses instead.
//! (The pop-up is not a window that can be found or hidden, so the keys must not reach the shell.)

use std::sync::OnceLock;
use tauri::AppHandle;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG,
    SetWindowsHookExW, WH_KEYBOARD_LL, WM_KEYDOWN, WM_SYSKEYDOWN,
};

use crate::audio;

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

unsafe extern "system" fn hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let k = unsafe { &*(lp.0 as *const KBDLLHOOKSTRUCT) };
        let injected = k.flags.contains(LLKHF_INJECTED);
        if let Some(action) = action_for(k.vkCode, injected) {
            let down = wp.0 as u32 == WM_KEYDOWN || wp.0 as u32 == WM_SYSKEYDOWN;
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

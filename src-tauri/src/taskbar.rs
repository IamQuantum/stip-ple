//! Hides the primary Windows taskbar while the bar runs, and always brings it back.

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows::Win32::UI::Shell::{
    ABM_GETSTATE, ABM_SETSTATE, ABS_ALWAYSONTOP, ABS_AUTOHIDE, APPBARDATA, SHAppBarMessage,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_OBJECT_SHOW, IsWindowVisible, OBJID_WINDOW, SW_HIDE, SW_SHOW, ShowWindow,
    WINEVENT_OUTOFCONTEXT,
};

pub trait TaskbarApi {
    fn set_visible(&self, visible: bool);
}

/// The primary monitor's taskbar (`Shell_TrayWnd`). A second monitor's taskbar
/// (`Shell_SecondaryTrayWnd`) is left alone.
pub struct Win32Taskbar;

/// Taskbar auto-hide state from before we hid it; -1 until then.
static PREV_STATE: AtomicIsize = AtomicIsize::new(-1);
/// Whether the taskbar should currently be hidden; the show hook checks it.
static WANT_HIDDEN: AtomicBool = AtomicBool::new(false);

impl TaskbarApi for Win32Taskbar {
    fn set_visible(&self, visible: bool) {
        unsafe {
            let Some(tray) = crate::tray_host::explorer_tray() else {
                return;
            };
            let mut abd = APPBARDATA {
                cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                hWnd: tray,
                ..Default::default()
            };
            WANT_HIDDEN.store(!visible, Ordering::SeqCst);
            if visible {
                // a fresh process (--restore-taskbar) does not know the old state: use the Windows default
                let prev = PREV_STATE.load(Ordering::SeqCst);
                abd.lParam = LPARAM(if prev < 0 {
                    ABS_ALWAYSONTOP as isize
                } else {
                    prev
                });
                SHAppBarMessage(ABM_SETSTATE, &mut abd);
                let _ = ShowWindow(tray, SW_SHOW);
            } else {
                // hiding the window alone still reserves its space; auto-hide releases it
                let state = SHAppBarMessage(ABM_GETSTATE, &mut abd) as isize;
                let _ = PREV_STATE.compare_exchange(-1, state, Ordering::SeqCst, Ordering::SeqCst);
                abd.lParam = LPARAM(ABS_AUTOHIDE as isize);
                SHAppBarMessage(ABM_SETSTATE, &mut abd);
                let _ = ShowWindow(tray, SW_HIDE);
                crate::tray_host::raise();
            }
        }
    }
}

/// The taskbar's state from before it was hidden, to hand to another process.
pub fn previous_state() -> isize {
    PREV_STATE.load(Ordering::SeqCst)
}

/// Shows the taskbar as it was, from a process that didn't hide it.
pub fn bring_back(state: isize) {
    PREV_STATE.store(state, Ordering::SeqCst);
    Win32Taskbar.set_visible(true);
}

pub fn is_shown() -> bool {
    crate::tray_host::explorer_tray().is_some_and(|t| unsafe { IsWindowVisible(t) }.as_bool())
}

unsafe extern "system" fn on_show(
    _: HWINEVENTHOOK,
    _: u32,
    hwnd: HWND,
    id: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    if id != OBJID_WINDOW.0 || !WANT_HIDDEN.load(Ordering::SeqCst) {
        return;
    }
    unsafe {
        if crate::tray_host::explorer_tray() == Some(hwnd) {
            let _ = ShowWindow(hwnd, SW_HIDE);
            // showing put Explorer's tray back in front of ours: apps must keep finding ours
            crate::tray_host::raise();
        }
    }
}

/// Explorer shows the taskbar again on its own (while applying auto-hide, on hover, after the
/// Start menu): hide it each time it is shown while we want it hidden. Call once, on the main
/// thread (the hook is delivered through its message loop). Event-driven, so idle costs nothing.
pub fn keep_hidden() {
    unsafe {
        SetWinEventHook(
            EVENT_OBJECT_SHOW,
            EVENT_OBJECT_SHOW,
            None,
            Some(on_show),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );
    }
}

/// Hides the taskbar while alive; shows it again when dropped, including while unwinding from a panic.
pub struct TaskbarGuard<T: TaskbarApi> {
    api: T,
}

impl<T: TaskbarApi> TaskbarGuard<T> {
    pub fn new(api: T) -> Self {
        api.set_visible(false);
        Self { api }
    }
}

impl<T: TaskbarApi> Drop for TaskbarGuard<T> {
    fn drop(&mut self) {
        self.api.set_visible(true);
    }
}

/// Explorer restarted and showed its taskbar again; call after the bar has re-registered.
pub fn on_taskbar_created<T: TaskbarApi>(api: &T) {
    api.set_visible(false);
}

/// Release builds abort on panic, so no Drop runs: show the taskbar before the default hook.
pub fn install_panic_restore() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        Win32Taskbar.set_visible(true);
        default(info);
    }));
}

pub fn wants_restore(args: &[String]) -> bool {
    args.iter().any(|a| a == "--restore-taskbar")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    #[derive(Default)]
    struct Mock(RefCell<Vec<bool>>);
    impl TaskbarApi for &Mock {
        fn set_visible(&self, visible: bool) {
            self.0.borrow_mut().push(visible);
        }
    }

    #[test]
    fn guard_hides_then_shows_on_drop() {
        let mock = Mock::default();
        let guard = TaskbarGuard::new(&mock);
        assert_eq!(*mock.0.borrow(), [false]);
        drop(guard);
        assert_eq!(*mock.0.borrow(), [false, true]);
    }

    #[test]
    fn a_panic_still_shows_the_taskbar() {
        let mock = Mock::default();
        let r = catch_unwind(AssertUnwindSafe(|| {
            let _guard = TaskbarGuard::new(&mock);
            panic!("boom");
        }));
        assert!(r.is_err());
        assert_eq!(mock.0.borrow().last(), Some(&true));
    }

    #[test]
    fn explorer_restart_hides_it_again() {
        let mock = Mock::default();
        on_taskbar_created(&&mock);
        assert_eq!(*mock.0.borrow(), [false]);
    }

    #[test]
    fn restore_flag() {
        assert!(wants_restore(&[
            "stip-ple".into(),
            "--restore-taskbar".into()
        ]));
        assert!(!wants_restore(&["stip-ple".into()]));
    }
}

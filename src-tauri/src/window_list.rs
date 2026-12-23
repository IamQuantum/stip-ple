//! One dot per open app window: which windows count, in a stable order, kept current by WinEvents.

use serde::Serialize;
use std::sync::Mutex;
use std::sync::atomic::{AtomicIsize, Ordering};
use tauri::{AppHandle, Emitter};
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::System::Threading::{
    AttachThreadInput, GetCurrentProcessId, GetCurrentThreadId,
};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, EVENT_OBJECT_CLOAKED, EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE,
    EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_UNCLOAKED, EVENT_SYSTEM_FOREGROUND, EnumWindows, GA_ROOT,
    GW_OWNER, GWL_EXSTYLE, GetAncestor, GetClassNameW, GetForegroundWindow, GetWindow,
    GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, OBJID_WINDOW, SW_RESTORE, SetForegroundWindow, ShowWindow,
    WINEVENT_OUTOFCONTEXT, WS_EX_TOOLWINDOW,
};

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct WinDot {
    pub id: isize,
    pub title: String,
    pub app: String,
    pub focused: bool,
}

#[derive(Default)]
pub struct WinInfo {
    pub visible: bool,
    pub owned: bool,
    pub tool_window: bool,
    pub cloaked: bool,
    pub title_len: usize,
    pub ours: bool,
    /// the desktop itself (Progman / WorkerW)
    pub shell: bool,
}

pub fn is_app_window(w: &WinInfo) -> bool {
    w.visible && !w.owned && !w.tool_window && !w.cloaked && w.title_len > 0 && !w.ours && !w.shell
}

/// Keeps windows where they were first seen; new ones go last, closed ones drop out.
pub fn merge_order(prev: &[isize], now: &[isize]) -> Vec<isize> {
    let mut out: Vec<isize> = prev.iter().copied().filter(|id| now.contains(id)).collect();
    out.extend(now.iter().filter(|id| !prev.contains(id)));
    out
}

/// The last list sent to the bar.
static LAST: Mutex<Vec<WinDot>> = Mutex::new(Vec::new());
static APP: std::sync::OnceLock<AppHandle> = std::sync::OnceLock::new();

pub fn info(h: HWND) -> WinInfo {
    unsafe {
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
        let class = class(h);
        let ours = is_ours(h);
        WinInfo {
            visible: IsWindowVisible(h).as_bool(),
            owned: GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid()),
            tool_window: GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0,
            cloaked: cloaked != 0,
            // asking a window of our own process waits for its thread, and the hidden one of
            // Windows' media player does not answer
            title_len: if ours {
                0
            } else {
                GetWindowTextLengthW(h) as usize
            },
            ours,
            shell: class == "Progman" || class == "WorkerW",
        }
    }
}

fn class(h: HWND) -> String {
    let mut buf = [0u16; 32];
    let n = unsafe { GetClassNameW(h, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n])
}

fn title(h: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetWindowTextW(h, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n])
}

unsafe extern "system" fn collect(h: HWND, out: LPARAM) -> windows::core::BOOL {
    if is_app_window(&info(h)) {
        unsafe { (*(out.0 as *mut Vec<isize>)).push(h.0 as isize) };
    }
    true.into()
}

/// The app windows now, in first-seen order. Updates LAST.
fn refresh() -> (Vec<WinDot>, bool) {
    let mut ids: Vec<isize> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&mut ids as *mut _ as isize));
    }
    let fg = unsafe { GetForegroundWindow() }.0 as isize;
    let mut last = LAST.lock().unwrap();
    let prev: Vec<isize> = last.iter().map(|d| d.id).collect();
    let dots: Vec<WinDot> = merge_order(&prev, &ids)
        .into_iter()
        .map(|id| WinDot {
            id,
            title: title(HWND(id as _)),
            app: crate::icons::app_for(HWND(id as _)),
            focused: id == fg,
        })
        .collect();
    // titles change constantly (terminals, players); only windows and focus count as a change
    let changed = dots.len() != last.len()
        || dots
            .iter()
            .zip(last.iter())
            .any(|(a, b)| a.id != b.id || a.focused != b.focused);
    *last = dots.clone();
    (dots, changed)
}

unsafe extern "system" fn on_event(
    _: HWINEVENTHOOK,
    event: u32,
    h: HWND,
    id_object: i32,
    id_child: i32,
    _: u32,
    _: u32,
) {
    if id_object != OBJID_WINDOW.0 || id_child != 0 {
        return;
    }
    let relevant = match event {
        EVENT_OBJECT_DESTROY => LAST.lock().unwrap().iter().any(|d| d.id == h.0 as isize),
        EVENT_SYSTEM_FOREGROUND => true,
        _ => (unsafe { GetAncestor(h, GA_ROOT) }) == h,
    };
    if !relevant {
        return;
    }
    if event == EVENT_SYSTEM_FOREGROUND {
        note_front(h);
        if let Some(app) = APP.get() {
            crate::sheet::front_changed(app, h);
        }
    }
    let (dots, changed) = refresh();
    if let (true, Some(app)) = (changed, APP.get()) {
        let _ = app.emit("windows", dots);
    }
}

/// Watch windows appearing, closing, hiding, (un)cloaking, getting a title and taking focus.
/// Call once on the main thread; the hooks are delivered through its message loop.
pub fn watch(app: &AppHandle) {
    let _ = APP.set(app.clone());
    for (min, max) in [
        (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
        (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
        (EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_NAMECHANGE),
        (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
    ] {
        unsafe {
            SetWinEventHook(min, max, None, Some(on_event), 0, 0, WINEVENT_OUTOFCONTEXT);
        }
    }
}

#[tauri::command]
pub fn list_windows() -> Vec<WinDot> {
    refresh().0
}

#[tauri::command]
pub fn focus_window(id: isize) {
    force_foreground(HWND(id as _));
}

/// The last window in front that was not one of ours.
static LAST_APP: AtomicIsize = AtomicIsize::new(0);

pub fn pid_of(h: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    pid
}

pub fn is_ours(h: HWND) -> bool {
    pid_of(h) == unsafe { GetCurrentProcessId() }
}

fn note_front(h: HWND) {
    // Start, search and Windows' other flyouts: given the focus back, they would open again
    let flyout = || class(h) == "Windows.UI.Core.CoreWindow";
    if !h.is_invalid() && !is_ours(h) && !flyout() {
        LAST_APP.store(h.0 as isize, Ordering::Relaxed);
    }
}

/// Call before our own windows exist: creating them takes the focus.
pub fn note_current_app() {
    note_front(unsafe { GetForegroundWindow() });
}

/// Gives the keyboard back to the app that was in use before the Sheet.
pub fn focus_last_app() {
    let h = HWND(LAST_APP.load(Ordering::Relaxed) as _);
    if unsafe { IsWindowVisible(h) }.as_bool() {
        force_foreground(h);
    }
}

/// Brings a window to the front. The bar never takes focus itself (its clicks land in
/// WebView2's process), so Windows may refuse a plain SetForegroundWindow; then input is
/// briefly attached to the window in front, which Windows accepts.
pub fn force_foreground(h: HWND) {
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        if SetForegroundWindow(h).as_bool() {
            return;
        }
        let me = GetCurrentThreadId();
        let front = GetWindowThreadProcessId(GetForegroundWindow(), None);
        let attached = front != 0 && front != me && AttachThreadInput(me, front, true).as_bool();
        let _ = BringWindowToTop(h);
        let _ = SetForegroundWindow(h);
        if attached {
            let _ = AttachThreadInput(me, front, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> WinInfo {
        WinInfo {
            visible: true,
            title_len: 5,
            ..Default::default()
        }
    }

    #[test]
    fn a_plain_titled_window_counts() {
        assert!(is_app_window(&app()));
    }

    #[test]
    fn helpers_hidden_and_our_own_windows_do_not() {
        assert!(!is_app_window(&WinInfo {
            visible: false,
            ..app()
        }));
        assert!(!is_app_window(&WinInfo {
            owned: true,
            ..app()
        }));
        assert!(!is_app_window(&WinInfo {
            tool_window: true,
            ..app()
        }));
        assert!(!is_app_window(&WinInfo {
            cloaked: true,
            ..app()
        }));
        assert!(!is_app_window(&WinInfo {
            title_len: 0,
            ..app()
        }));
        assert!(!is_app_window(&WinInfo {
            ours: true,
            ..app()
        }));
        assert!(!is_app_window(&WinInfo {
            shell: true,
            ..app()
        }));
    }

    #[test]
    fn order_is_first_seen_and_closed_windows_drop_out() {
        assert_eq!(merge_order(&[1, 2, 3], &[3, 1, 4]), vec![1, 3, 4]);
        assert_eq!(merge_order(&[], &[7, 5]), vec![7, 5]);
        assert_eq!(merge_order(&[1, 2], &[]), Vec::<isize>::new());
    }

    #[test]
    fn live_list_finds_open_windows() {
        let (dots, _) = refresh();
        assert!(
            !dots.is_empty(),
            "at least the terminal running the tests is open"
        );
        assert!(dots.iter().all(|d| !d.title.is_empty()));
    }

    #[test]
    fn a_silent_window_of_our_own_does_not_block() {
        use std::sync::mpsc::channel;
        use std::time::Duration;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, WINDOW_EX_STYLE, WINDOW_STYLE,
        };
        use windows::core::w;
        // like the hidden window of Windows' media player: its thread answers no messages
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let h = unsafe {
                let (ex, style) = (WINDOW_EX_STYLE(0), WINDOW_STYLE(0));
                CreateWindowExW(
                    ex,
                    w!("STATIC"),
                    w!("x"),
                    style,
                    0,
                    0,
                    1,
                    1,
                    None,
                    None,
                    None,
                    None,
                )
            };
            tx.send(h.unwrap().0 as isize).unwrap();
            std::thread::sleep(Duration::from_secs(3));
        });
        let id = rx.recv().unwrap();
        let (tx, rx) = channel();
        std::thread::spawn(move || tx.send(info(HWND(id as _)).ours));
        assert_eq!(rx.recv_timeout(Duration::from_secs(1)), Ok(true));
    }
}

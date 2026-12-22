//! The tray host: a hidden window of class `Shell_TrayWnd` that apps find before Explorer's,
//! so their `Shell_NotifyIcon` calls reach us. Everything is forwarded to Explorer's real tray
//! too, so Explorer stays in sync and nothing is lost when stip·ple quits.

use crate::sheet;
use crate::tray_data::{TrayStore, parse};
use crate::window_list::{is_ours, pid_of};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Emitter};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, CopyIcon, CreateWindowExW, DefWindowProcW, DestroyIcon, EnumWindows,
    FindWindowExW, GetCursorPos, GetMessageW, HICON, HWND_TOPMOST, MSG, PostMessageW,
    RegisterClassW, RegisterWindowMessageW, SMTO_ABORTIFHUNG, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SendMessageTimeoutW, SendNotifyMessageW, SetWindowPos, WM_COPYDATA,
    WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{BOOL, w};

/// One icon as the flyout shows it. `icon` is a PNG data URL.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct TrayItem {
    pub id: String,
    pub tip: String,
    pub icon: Option<String>,
}

static APP: OnceLock<AppHandle> = OnceLock::new();
static STORE: Mutex<Option<TrayStore>> = Mutex::new(None);
/// PNG per icon id, with the 32-bit icon handle it was drawn from.
type Pngs = HashMap<String, (u32, Option<String>)>;
static PNGS: Mutex<Option<Pngs>> = Mutex::new(None);
static HOST: Mutex<isize> = Mutex::new(0);
static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();

pub fn with_store<R>(f: impl FnOnce(&mut TrayStore) -> R) -> R {
    f(STORE.lock().unwrap().get_or_insert_with(TrayStore::default))
}

/// A 32-bit handle from a tray message, widened the way Windows does (sign-extended).
pub fn handle(v: u32) -> isize {
    v as i32 as isize
}

/// Explorer's real tray, skipping our own window of the same class.
pub fn explorer_tray() -> Option<HWND> {
    let mut after: Option<HWND> = None;
    loop {
        let h = unsafe { FindWindowExW(None, after, w!("Shell_TrayWnd"), None) }.ok()?;
        if !is_ours(h) {
            return Some(h);
        }
        after = Some(h);
    }
}

/// Puts our window first in line again, so `FindWindow("Shell_TrayWnd")` returns it.
pub fn raise() {
    let h = *HOST.lock().unwrap();
    if h != 0 {
        unsafe {
            let _ = SetWindowPos(
                HWND(h as _),
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
            );
        }
    }
}

pub fn items() -> Vec<TrayItem> {
    let list = with_store(|s| s.list());
    let mut pngs = PNGS.lock().unwrap();
    let pngs = pngs.get_or_insert_with(HashMap::new);
    list.into_iter()
        .map(|i| TrayItem {
            icon: pngs.get(&i.id).and_then(|(_, p)| p.clone()),
            id: i.id,
            tip: i.tip,
        })
        .collect()
}

#[tauri::command]
pub fn tray_icons() -> Vec<TrayItem> {
    items()
}

/// Draws icons whose handle changed. Runs inside the message, while the app's handle is valid.
fn refresh_pngs() {
    let list = with_store(|s| s.list());
    let mut pngs = PNGS.lock().unwrap();
    let pngs = pngs.get_or_insert_with(HashMap::new);
    pngs.retain(|id, _| list.iter().any(|i| &i.id == id));
    for i in list {
        if pngs.get(&i.id).is_some_and(|(h, _)| *h == i.hicon) {
            continue;
        }
        let png = unsafe { CopyIcon(HICON(handle(i.hicon) as _)) }
            .ok()
            .and_then(|copy| {
                let url = crate::icons::png_url_colour(copy);
                unsafe {
                    let _ = DestroyIcon(copy);
                }
                url
            });
        pngs.insert(i.id, (i.hicon, png));
    }
}

fn forward(msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let Some(real) = explorer_tray() else {
        return LRESULT(0);
    };
    let mut result = 0usize;
    unsafe {
        SendMessageTimeoutW(real, msg, wp, lp, SMTO_ABORTIFHUNG, 500, Some(&mut result));
    }
    LRESULT(result as isize)
}

/// Asks apps to add their icons again. Sent to every top-level window but ours: our own bar
/// treats this message as an Explorer restart.
fn announce() {
    unsafe extern "system" fn each(h: HWND, msg: LPARAM) -> BOOL {
        if !is_ours(h) {
            unsafe {
                let _ = SendNotifyMessageW(h, msg.0 as u32, WPARAM(0), LPARAM(0));
            }
        }
        true.into()
    }
    if let Some(&m) = TASKBAR_CREATED.get() {
        unsafe {
            let _ = EnumWindows(Some(each), LPARAM(m as isize));
        }
    }
}

unsafe extern "system" fn host_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_COPYDATA && lp.0 != 0 {
        let cds = unsafe { &*(lp.0 as *const COPYDATASTRUCT) };
        let bytes: &[u8] = if cds.lpData.is_null() || cds.cbData == 0 {
            &[]
        } else {
            unsafe { std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize) }
        };
        match cds.dwData {
            1 => {
                let _ = forward(msg, wp, lp);
                if let Some(m) = parse(bytes)
                    && with_store(|s| s.apply(&m))
                {
                    refresh_pngs();
                    if let Some(app) = APP.get() {
                        let _ = app.emit("tray", items());
                    }
                }
                return LRESULT(1);
            }
            3 if !bytes.is_empty() => {
                // where is the icon? (apps place their flyouts there): answer with the cursor
                let kind = bytes
                    .get(4..8)
                    .map(|b| u32::from_le_bytes(b.try_into().unwrap()));
                let mut p = POINT::default();
                unsafe {
                    let _ = GetCursorPos(&mut p);
                }
                let pack =
                    |x: i32, y: i32| LRESULT(((y as isize & 0xFFFF) << 16) | (x as isize & 0xFFFF));
                return match kind {
                    Some(1) => pack(p.x, p.y + 1),
                    Some(2) => pack(p.x + 1, p.y - 1),
                    _ => LRESULT(0),
                };
            }
            // dwData 0 is SHAppBarMessage (our own bar uses it too): Explorer answers it
            _ => return forward(msg, wp, lp),
        }
    }
    if TASKBAR_CREATED.get() == Some(&msg) {
        // Explorer restarted and made a new tray: get back in front of it
        raise();
        announce();
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

fn create_window() -> Option<HWND> {
    let _ = TASKBAR_CREATED.set(unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) });
    unsafe {
        let module = GetModuleHandleW(None).ok()?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(host_proc),
            hInstance: module.into(),
            lpszClassName: w!("Shell_TrayWnd"),
            ..Default::default()
        };
        RegisterClassW(&class);
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            w!("Shell_TrayWnd"),
            None,
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(module.into()),
            None,
        )
        .ok()?;
        *HOST.lock().unwrap() = h.0 as isize;
        Some(h)
    }
}

/// Starts the host on its own thread with its own message loop: every app's tray and app-bar
/// calls pass through it, so it must never wait on the UI thread.
pub fn start(app: &AppHandle) {
    let _ = APP.set(app.clone());
    std::thread::Builder::new()
        .name("tray-host".into())
        .spawn(|| unsafe {
            if create_window().is_none() {
                return;
            }
            raise();
            announce();
            // hiding the taskbar at startup briefly puts Explorer's tray in front again, and icons
            // re-added in that moment go to Explorer: ask once more after it settles (one-shot)
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_secs(2));
                raise();
                announce();
            });
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                windows::Win32::UI::WindowsAndMessaging::DispatchMessageW(&msg);
            }
        })
        .ok();
}

#[derive(serde::Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum TrayButton {
    Left,
    Right,
    Double,
}

const WM_LBUTTONDOWN: u32 = 0x201;
const WM_LBUTTONUP: u32 = 0x202;
const WM_LBUTTONDBLCLK: u32 = 0x203;
const WM_RBUTTONDOWN: u32 = 0x204;
const WM_RBUTTONUP: u32 = 0x205;
const WM_CONTEXTMENU: u32 = 0x7B;
const NIN_SELECT: u32 = 0x400;

/// The `(wParam, lParam)` pairs to post to the app's callback message, in order.
/// Version 4 apps get the cursor in wParam and (message, uID) in lParam; older ones get
/// uID in wParam and the bare message in lParam.
pub fn click_messages(
    version: u32,
    uid: u32,
    button: TrayButton,
    x: i16,
    y: i16,
) -> Vec<(usize, isize)> {
    let v4 = version >= 4;
    let mut msgs = match button {
        TrayButton::Left => vec![WM_LBUTTONDOWN, WM_LBUTTONUP],
        TrayButton::Right => vec![WM_RBUTTONDOWN, WM_RBUTTONUP],
        TrayButton::Double => vec![WM_LBUTTONDOWN, WM_LBUTTONUP, WM_LBUTTONDBLCLK, WM_LBUTTONUP],
    };
    if v4 {
        match button {
            TrayButton::Left => msgs.push(NIN_SELECT),
            TrayButton::Right => msgs.push(WM_CONTEXTMENU),
            TrayButton::Double => {}
        }
    }
    msgs.into_iter()
        .map(|m| {
            if v4 {
                let wp = ((y as u16 as usize) << 16) | x as u16 as usize;
                (wp, ((uid as u16 as isize) << 16) | m as isize)
            } else {
                (uid as usize, m as isize)
            }
        })
        .collect()
}

/// Clicks a tray icon the way the taskbar does: the app gets its callback messages, and is
/// allowed to bring its own window or menu to the front.
#[tauri::command]
pub fn tray_click(id: String, button: TrayButton) {
    let Some(icon) = with_store(|s| s.get(&id).cloned()) else {
        return;
    };
    let target = HWND(handle(icon.hwnd) as _);
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
        let _ = AllowSetForegroundWindow(pid_of(target));
    }
    // a menu opens over the flyout, which waits below it
    sheet::menu_of((button == TrayButton::Right).then(|| pid_of(target)));
    // the flyout stays up and hides on its own when the app comes forward: hiding it first
    // would hand the foreground to another window and cancel the app's right to take it
    for (wp, lp) in click_messages(icon.version, icon.uid, button, p.x as i16, p.y as i16) {
        unsafe {
            let _ = PostMessageW(Some(target), icon.callback, WPARAM(wp), LPARAM(lp));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v4_right_click_ends_with_context_menu() {
        let m = click_messages(4, 7, TrayButton::Right, 100, 20);
        let (wp, lp) = *m.last().unwrap();
        assert_eq!(lp & 0xFFFF, 0x7B);
        assert_eq!(lp >> 16, 7);
        assert_eq!(wp, (20 << 16) | 100);
        assert_eq!(m.len(), 3);
    }

    #[test]
    fn old_version_left_click_is_down_up() {
        assert_eq!(
            click_messages(0, 7, TrayButton::Left, 1, 1),
            vec![(7, 0x201), (7, 0x202)]
        );
    }

    #[test]
    fn v4_left_click_selects() {
        let m = click_messages(4, 7, TrayButton::Left, 1, 1);
        assert_eq!(m.last().unwrap().1 & 0xFFFF, 0x400);
    }

    #[test]
    fn double_click_has_dblclk() {
        let msgs: Vec<isize> = click_messages(0, 7, TrayButton::Double, 1, 1)
            .into_iter()
            .map(|(_, l)| l)
            .collect();
        assert_eq!(msgs, vec![0x201, 0x202, 0x203, 0x202]);
    }
    use windows::Win32::UI::WindowsAndMessaging::{DestroyWindow, FindWindowW, GetClassNameW};
    use windows::core::w;

    /// Lists the icons apps hand over, by program, and whether Windows lets us click them.
    #[test]
    #[ignore = "asks every running app for its icon; stop stip·ple's own tests first"]
    fn live_icons_of_running_apps() {
        use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, PM_REMOVE, PeekMessageW};
        let ours = create_window().expect("host window");
        raise();
        announce();
        let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let mut msg = MSG::default();
        while std::time::Instant::now() < until {
            while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
                unsafe { DispatchMessageW(&msg) };
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let all = with_store(|s| s.all().to_vec());
        for i in &all {
            let h = HWND(handle(i.hwnd) as _);
            // a harmless "the mouse is over you": refused by a program run as administrator
            let hover =
                unsafe { PostMessageW(Some(h), i.callback, WPARAM(i.uid as usize), LPARAM(0x200)) };
            println!(
                "{} | {} | {} | {:x} | hidden {} | version {} | window {} | {:?}",
                crate::icons::app_for(h),
                i.id,
                i.tip,
                i.hwnd,
                i.hidden,
                i.version,
                i.hwnd != 0,
                hover.map_err(|e| e.message())
            );
        }
        unsafe {
            let _ = DestroyWindow(ours);
        }
        assert!(!all.is_empty());
    }

    #[test]
    #[ignore = "needs a desktop session with Explorer running"]
    fn explorer_tray_is_never_ours() {
        let ours = create_window().expect("host window");
        raise();
        unsafe {
            assert_eq!(FindWindowW(w!("Shell_TrayWnd"), None).ok(), Some(ours));
            let real = explorer_tray().expect("Explorer's tray");
            assert!(!is_ours(real));
            let mut class = [0u16; 32];
            let n = GetClassNameW(real, &mut class) as usize;
            assert_eq!(String::from_utf16_lossy(&class[..n]), "Shell_TrayWnd");
            let _ = DestroyWindow(ours);
        }
    }
}

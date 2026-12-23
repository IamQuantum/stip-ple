//! The Sheet window: shown under the Dot, hidden on Esc or when it loses focus. It also shows
//! the Background apps flyout and Seek (a second WebView costs about 24 MB).

use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow, WindowEvent,
};

use crate::geometry::{self, Rect};
use crate::{seek, window_list};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

/// Clicking the Dot while the Sheet is open first blurs the Sheet (hiding it), then toggles.
/// A toggle this soon after a blur-hide is that same click, so it must not reopen the Sheet.
const BLUR_GRACE: Duration = Duration::from_millis(300);

#[derive(Default)]
pub struct SheetState {
    /// The bar rect Windows granted, and the Sheet's scale: the monitor's, less on a small screen.
    pub bar: Mutex<Option<(Rect, f64)>>,
    /// When the window last hid because it lost focus, and what it showed then.
    blur_hidden_at: Mutex<Option<(Instant, Mode)>>,
}

pub fn should_open(visible: bool, since_blur_hide: Option<Duration>) -> bool {
    !visible && since_blur_hide.is_none_or(|d| d > BLUR_GRACE)
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    Sheet,
    Tray,
    Seek,
}

static MODE: Mutex<Mode> = Mutex::new(Mode::Sheet);
static VISIBLE: AtomicBool = AtomicBool::new(false);

/// The person can see the Sheet, not Seek or the tray flyout.
pub fn showing() -> bool {
    VISIBLE.load(Ordering::Relaxed) && mode() == Mode::Sheet
}

pub fn window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("sheet")
}

pub fn mode() -> Mode {
    *MODE.lock().unwrap()
}

/// Switches what the window shows and tells the bar whether the flyout is open.
pub fn set_mode(app: &AppHandle, mode: Mode) {
    *MODE.lock().unwrap() = mode;
    if mode != Mode::Seek {
        seek::unload();
    }
    let _ = app.emit("panel-mode", mode);
    let _ = app.emit("tray-open", mode == Mode::Tray);
}

/// Tells the page whether it can be seen: hiding the window alone doesn't, and its timers go on.
fn page_visible(w: &WebviewWindow, on: bool) {
    VISIBLE.store(on, Ordering::Relaxed);
    let _ = w.with_webview(move |v| {
        let _ = unsafe { v.controller().SetIsVisible(on) };
    });
}

/// Hides the window from view while Windows still treats it as open, so the page can draw.
fn cloak(w: &WebviewWindow, on: bool) {
    if let Ok(h) = w.hwnd() {
        let on = windows::core::BOOL::from(on);
        let _ = unsafe { DwmSetWindowAttribute(h, DWMWA_CLOAK, (&raw const on).cast(), 4) };
    }
}

/// Counts openings, so that an old timer does not reveal a newer one too early.
static OPENING: AtomicU64 = AtomicU64::new(0);

/// Opens the window there as `mode` and gives it the keyboard. It stays out of sight until the
/// page has drawn (`panel_ready`): before that it still holds the picture of what it showed last.
pub fn open_as(app: &AppHandle, w: &WebviewWindow, mode: Mode, r: Rect) {
    let mine = OPENING.fetch_add(1, Ordering::SeqCst) + 1;
    // an open window can be revealed a frame before the new view: open it from hidden, as always
    if w.is_visible().unwrap_or(false) {
        let _ = w.hide();
    }
    cloak(w, true);
    let _ = w.set_size(PhysicalSize::new(r.width() as u32, r.height() as u32));
    let _ = w.set_position(PhysicalPosition::new(r.left, r.top));
    // after the resize, or the page draws the new view at the old size
    set_mode(app, mode);
    // after the mode, or a view that is on its way out thinks it was opened
    page_visible(w, true);
    let _ = w.show();
    // the bar never holds focus, so a plain focus request can be refused
    if let Ok(h) = w.hwnd() {
        window_list::force_foreground(h);
    }
    // a page that is stuck must not leave an invisible window with the keyboard
    let w = w.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        if OPENING.load(Ordering::SeqCst) == mine {
            cloak(&w, false);
        }
    });
}

#[tauri::command]
pub fn panel_ready(app: AppHandle, mode: Mode) {
    if let Some(w) = window(&app).filter(|_| mode == self::mode()) {
        cloak(&w, false);
    }
}

/// How long ago the window hid because it lost focus while showing `mode`.
/// Closing one by clicking the other's button must still open the other.
pub fn since_blur_hide(app: &AppHandle, mode: Mode) -> Option<Duration> {
    app.state::<SheetState>()
        .blur_hidden_at
        .lock()
        .unwrap()
        .filter(|(_, was)| *was == mode)
        .map(|(t, _)| t.elapsed())
}

pub fn hide(app: &AppHandle, w: &WebviewWindow) {
    let focused = window_list::is_ours(unsafe { GetForegroundWindow() });
    let _ = w.hide();
    page_visible(w, false);
    match mode() {
        Mode::Tray => {
            let _ = app.emit("tray-open", false);
        }
        shown => {
            if shown == Mode::Seek {
                set_mode(app, Mode::Sheet); // drops the list and what was typed
            }
            if focused {
                // left alone, Windows gives the focus to the bar and the next keys go nowhere
                window_list::focus_last_app();
            }
        }
    }
}

/// Seek has opened something: that window keeps the keyboard.
pub fn hide_after_opening(app: &AppHandle) {
    if let Some(w) = window(app) {
        let _ = w.hide();
        page_visible(&w, false);
        set_mode(app, Mode::Sheet);
    }
}

pub fn place(app: &AppHandle) {
    if mode() != Mode::Sheet {
        return; // the others are placed when they open
    }
    let (Some(w), Some((bar, scale))) =
        (window(app), *app.state::<SheetState>().bar.lock().unwrap())
    else {
        return;
    };
    let r = geometry::sheet_rect(&bar, scale);
    let _ = w.set_size(PhysicalSize::new(r.width() as u32, r.height() as u32));
    let _ = w.set_position(PhysicalPosition::new(r.left, r.top));
}

#[tauri::command]
pub fn toggle_sheet(app: AppHandle) {
    toggle(app, false);
}

/// `home`: it opens on Home, not on the page it showed last.
pub fn toggle(app: AppHandle, home: bool) {
    let Some(w) = window(&app) else { return };
    let visible = w.is_visible().unwrap_or(false);
    // open on something else: switch straight to the Sheet
    if (visible && mode() != Mode::Sheet)
        || should_open(visible, since_blur_hide(&app, Mode::Sheet))
    {
        if let Some((bar, scale)) = *app.state::<SheetState>().bar.lock().unwrap() {
            if home {
                let _ = app.emit("go-home", ());
            }
            open_as(&app, &w, Mode::Sheet, geometry::sheet_rect(&bar, scale));
        }
    } else {
        hide(&app, &w);
    }
}

#[tauri::command]
pub fn hide_sheet(app: AppHandle) {
    if let Some(w) = window(&app) {
        hide(&app, &w);
    }
}

/// The bar's network icon: the Sheet with the Wi-Fi list. The page closes it if that is on already.
#[tauri::command]
pub fn toggle_wifi(app: AppHandle) {
    let open =
        mode() == Mode::Sheet && window(&app).is_some_and(|w| w.is_visible().unwrap_or(false));
    let _ = app.emit("wifi-list", open);
    if !open {
        toggle_sheet(app);
    }
}

/// Hide the Sheet whenever it loses focus (a click on the desktop or another window).
pub fn hide_on_blur(app: &AppHandle) {
    let Some(w) = window(app) else { return };
    page_visible(&w, false); // it starts closed
    let handle = app.clone();
    w.on_window_event(move |e| {
        if let WindowEvent::Focused(false) = e {
            front_changed(&handle, unsafe { GetForegroundWindow() });
        }
    });
}

/// The app whose tray icon was right-clicked, and when: its menu takes the focus.
static MENU: Mutex<Option<(u32, Instant)>> = Mutex::new(None);
/// How long an app may take to put its menu up.
const MENU_GRACE: Duration = Duration::from_secs(1);

pub fn menu_of(pid: Option<u32>) {
    *MENU.lock().unwrap() = pid.map(|p| (p, Instant::now()));
}

/// Whether the flyout stays: the app in front is only showing the menu of its icon.
/// `front` is 0 while Windows moves the focus.
fn menu_is_up(menu: Option<(u32, Duration)>, front: u32, app_window: bool) -> bool {
    menu.is_some_and(|(pid, age)| {
        (front == pid && !app_window) || (age < MENU_GRACE && (front == pid || front == 0))
    })
}

/// Another window came to the front: whatever is open closes, unless it is an icon's menu.
pub fn front_changed(app: &AppHandle, front: HWND) {
    // our own window in front: this window was just reopened, not left
    let Some(w) = window(app).filter(|w| w.is_visible().unwrap_or(false)) else {
        return;
    };
    if window_list::is_ours(front) {
        return;
    }
    let menu = MENU.lock().unwrap().map(|(pid, at)| (pid, at.elapsed()));
    if mode() == Mode::Tray
        && menu_is_up(
            menu,
            window_list::pid_of(front),
            window_list::is_app_window(&window_list::info(front)),
        )
    {
        return;
    }
    *app.state::<SheetState>().blur_hidden_at.lock().unwrap() = Some((Instant::now(), mode()));
    hide(app, &w);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flyout_stays_under_the_menu_of_its_icon() {
        let soon = Duration::from_millis(100);
        let later = Duration::from_secs(20);
        assert!(menu_is_up(Some((7, soon)), 7, false));
        assert!(menu_is_up(Some((7, later)), 7, false)); // the menu is still open
        assert!(menu_is_up(Some((7, soon)), 0, false)); // the focus is on its way
        assert!(menu_is_up(Some((7, soon)), 7, true)); // some use their main window for it
        assert!(!menu_is_up(Some((7, later)), 7, true)); // "Open" was chosen
        assert!(!menu_is_up(Some((7, soon)), 8, false)); // a click somewhere else
        assert!(!menu_is_up(None, 7, false)); // a left click
    }

    #[test]
    fn opens_when_hidden() {
        assert!(should_open(false, None));
        assert!(should_open(false, Some(Duration::from_secs(2))));
    }

    #[test]
    fn closes_when_visible() {
        assert!(!should_open(true, None));
    }

    #[test]
    fn the_click_that_blurred_it_does_not_reopen_it() {
        assert!(!should_open(false, Some(Duration::from_millis(50))));
    }
}

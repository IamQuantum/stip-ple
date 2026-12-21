//! The Sheet window: shown under the Dot, hidden on Esc or when it loses focus.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow, WindowEvent,
};

use crate::geometry::{self, Rect};
use crate::window_list;
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

/// Clicking the Dot while the Sheet is open first blurs the Sheet (hiding it), then toggles.
/// A toggle this soon after a blur-hide is that same click, so it must not reopen the Sheet.
const BLUR_GRACE: Duration = Duration::from_millis(300);

#[derive(Default)]
pub struct SheetState {
    /// The bar rect Windows granted and the primary monitor's scale.
    pub bar: Mutex<Option<(Rect, f64)>>,
    /// When the window last hid because it lost focus, and whether it showed the flyout then.
    blur_hidden_at: Mutex<Option<(Instant, bool)>>,
}

pub fn should_open(visible: bool, since_blur_hide: Option<Duration>) -> bool {
    !visible && since_blur_hide.is_none_or(|d| d > BLUR_GRACE)
}

/// Whether the window currently shows the Background apps flyout instead of the Sheet
/// (one window serves both: a second WebView costs about 24 MB).
static TRAY_MODE: AtomicBool = AtomicBool::new(false);

pub fn window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("sheet")
}

pub fn tray_mode() -> bool {
    TRAY_MODE.load(Ordering::SeqCst)
}

/// Switches what the window shows and tells the bar whether the flyout is open.
pub fn set_mode(app: &AppHandle, tray: bool) {
    TRAY_MODE.store(tray, Ordering::SeqCst);
    let _ = app.emit("panel-mode", if tray { "tray" } else { "sheet" });
    let _ = app.emit("tray-open", tray);
}

/// How long ago the window hid because it lost focus while showing `tray` (the flyout) or the
/// Sheet. Closing one by clicking the other's button must still open the other.
pub fn since_blur_hide(app: &AppHandle, tray: bool) -> Option<Duration> {
    app.state::<SheetState>()
        .blur_hidden_at
        .lock()
        .unwrap()
        .filter(|(_, was_tray)| *was_tray == tray)
        .map(|(t, _)| t.elapsed())
}

pub fn hide(app: &AppHandle, w: &WebviewWindow) {
    let focused = window_list::is_ours(unsafe { GetForegroundWindow() });
    let _ = w.hide();
    if tray_mode() {
        let _ = app.emit("tray-open", false);
    } else if focused {
        // left alone, Windows gives the focus to the bar and the next keys go nowhere
        window_list::focus_last_app();
    }
}

pub fn place(app: &AppHandle) {
    if tray_mode() {
        return; // the flyout is placed by tray_window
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
    let Some(w) = window(&app) else { return };
    let visible = w.is_visible().unwrap_or(false);
    // open on the flyout: switch straight to the Sheet
    if (visible && tray_mode()) || should_open(visible, since_blur_hide(&app, false)) {
        set_mode(&app, false);
        place(&app);
        let _ = w.show();
        // the bar never holds focus, so a plain focus request can be refused
        if let Ok(h) = w.hwnd() {
            window_list::force_foreground(h);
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

/// Hide the Sheet whenever it loses focus (a click on the desktop or another window).
pub fn hide_on_blur(app: &AppHandle) {
    let Some(w) = window(app) else { return };
    let handle = app.clone();
    w.on_window_event(move |e| {
        if let WindowEvent::Focused(false) = e
            && let Some(w) = window(&handle)
            && w.is_visible().unwrap_or(false)
        {
            *handle.state::<SheetState>().blur_hidden_at.lock().unwrap() =
                Some((Instant::now(), tray_mode()));
            hide(&handle, &w);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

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

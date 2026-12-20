//! The Sheet window: shown under the Dot, hidden on Esc or when it loses focus.

use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewWindow, WindowEvent};

use crate::geometry::{self, Rect};

/// Clicking the Dot while the Sheet is open first blurs the Sheet (hiding it), then toggles.
/// A toggle this soon after a blur-hide is that same click, so it must not reopen the Sheet.
const BLUR_GRACE: Duration = Duration::from_millis(300);

#[derive(Default)]
pub struct SheetState {
    /// The bar rect Windows granted and the primary monitor's scale.
    pub bar: Mutex<Option<(Rect, f64)>>,
    blur_hidden_at: Mutex<Option<Instant>>,
}

pub fn should_open(visible: bool, since_blur_hide: Option<Duration>) -> bool {
    !visible && since_blur_hide.is_none_or(|d| d > BLUR_GRACE)
}

fn window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("sheet")
}

pub fn place(app: &AppHandle) {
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
    let since = app
        .state::<SheetState>()
        .blur_hidden_at
        .lock()
        .unwrap()
        .map(|t| t.elapsed());
    if should_open(w.is_visible().unwrap_or(false), since) {
        place(&app);
        let _ = w.show();
        // the bar never holds focus, so a plain focus request can be refused
        if let Ok(h) = w.hwnd() {
            crate::window_list::force_foreground(h);
        }
    } else {
        let _ = w.hide();
    }
}

#[tauri::command]
pub fn hide_sheet(app: AppHandle) {
    if let Some(w) = window(&app) {
        let _ = w.hide();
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
            *handle.state::<SheetState>().blur_hidden_at.lock().unwrap() = Some(Instant::now());
            let _ = w.hide();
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

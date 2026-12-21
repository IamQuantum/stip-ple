//! The Background apps flyout, shown in the Sheet's window under the arrow on the right.

use crate::sheet::{self, Mode, SheetState, should_open};
use crate::{geometry, tray_host};
use tauri::{AppHandle, Emitter, Manager};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::IsWindow;

#[tauri::command]
pub fn toggle_tray(app: AppHandle) {
    let Some(w) = sheet::window(&app) else { return };
    let visible = w.is_visible().unwrap_or(false);
    // open on something else: switch straight to the flyout
    let open = (visible && sheet::mode() != Mode::Tray)
        || should_open(visible, sheet::since_blur_hide(&app, Mode::Tray));
    if !open {
        sheet::hide(&app, &w);
        return;
    }
    // apps that died without removing their icon: drop them before showing the list
    let alive = |h| unsafe { IsWindow(Some(HWND(tray_host::handle(h) as _))) }.as_bool();
    if tray_host::with_store(|s| s.prune(alive)) {
        let _ = app.emit("tray", tray_host::items());
    }
    tray_host::raise();
    sheet::set_mode(&app, Mode::Tray);
    if let Some((bar, scale)) = *app.state::<SheetState>().bar.lock().unwrap() {
        let r = geometry::tray_rect(&bar, scale, tray_host::items().len());
        sheet::show_at(&w, r);
    }
}

#[tauri::command]
pub fn hide_tray(app: AppHandle) {
    if let Some(w) = sheet::window(&app) {
        sheet::hide(&app, &w);
    }
}

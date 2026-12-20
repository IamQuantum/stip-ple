//! The Background apps flyout, shown in the Sheet's window under the arrow on the right.

use crate::sheet::{self, SheetState, should_open};
use crate::{geometry, tray_host};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::IsWindow;

#[tauri::command]
pub fn toggle_tray(app: AppHandle) {
    let Some(w) = sheet::window(&app) else { return };
    let visible = w.is_visible().unwrap_or(false);
    // open on the Sheet: switch straight to the flyout
    let open = (visible && !sheet::tray_mode())
        || should_open(visible, sheet::since_blur_hide(&app, true));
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
    sheet::set_mode(&app, true);
    if let Some((bar, scale)) = *app.state::<SheetState>().bar.lock().unwrap() {
        let r = geometry::tray_rect(&bar, scale, tray_host::items().len());
        let _ = w.set_size(PhysicalSize::new(r.width() as u32, r.height() as u32));
        let _ = w.set_position(PhysicalPosition::new(r.left, r.top));
    }
    let _ = w.show();
    // the bar never holds focus, so a plain focus request can be refused
    if let Ok(h) = w.hwnd() {
        crate::window_list::force_foreground(h);
    }
}

#[tauri::command]
pub fn hide_tray(app: AppHandle) {
    if let Some(w) = sheet::window(&app) {
        sheet::hide(&app, &w);
    }
}

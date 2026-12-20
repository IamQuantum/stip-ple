mod appbar;
mod geometry;
mod sheet;

use std::sync::OnceLock;
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, RunEvent, WindowEvent};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::WM_DISPLAYCHANGE;

use geometry::Monitor;
use sheet::SheetState;

static APP: OnceLock<AppHandle> = OnceLock::new();

fn monitors(app: &AppHandle) -> Vec<Monitor> {
    let primary = app.primary_monitor().ok().flatten().map(|m| *m.position());
    app.available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let (p, s) = (m.position(), m.size());
            Monitor {
                rect: geometry::Rect { left: p.x, top: p.y, right: p.x + s.width as i32, bottom: p.y + s.height as i32 },
                primary: Some(*p) == primary,
                scale: m.scale_factor(),
            }
        })
        .collect()
}

/// Put the bar across the top of the primary monitor and (re)claim its space as an app bar.
fn place_bar(app: &AppHandle) {
    let Some(bar) = app.get_webview_window("bar") else { return };
    let ms = monitors(app);
    let Some(m) = geometry::primary(&ms) else { return };
    let Ok(hwnd) = bar.hwnd() else { return };
    let want = geometry::bar_rect(m);
    let got = appbar::register(hwnd, want).unwrap_or(want);
    let _ = bar.set_size(PhysicalSize::new(got.width() as u32, got.height() as u32));
    let _ = bar.set_position(PhysicalPosition::new(got.left, got.top));
    *app.state::<SheetState>().bar.lock().unwrap() = Some((got, m.scale));
    sheet::place(app);
}

/// Sees messages Tauri does not surface: display changes (a monitor plugged in, unplugged or made primary).
unsafe extern "system" fn bar_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    if msg == WM_DISPLAYCHANGE {
        if let Some(app) = APP.get() {
            let a = app.clone();
            // re-place after the message is handled, not inside this window procedure
            let _ = app.run_on_main_thread(move || place_bar(&a));
        }
    }
    unsafe { DefSubclassProc(hwnd, msg, wp, lp) }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(SheetState::default())
        .invoke_handler(tauri::generate_handler![sheet::toggle_sheet, sheet::hide_sheet])
        .setup(|app| {
            let handle = app.handle().clone();
            let _ = APP.set(handle.clone());
            place_bar(&handle);
            sheet::hide_on_blur(&handle);
            if let Some(bar) = handle.get_webview_window("bar") {
                if let Ok(hwnd) = bar.hwnd() {
                    unsafe {
                        let _ = SetWindowSubclass(hwnd, Some(bar_proc), 1, 0);
                    }
                }
                let h = handle.clone();
                bar.on_window_event(move |e| {
                    if let WindowEvent::ScaleFactorChanged { .. } = e {
                        place_bar(&h);
                    }
                });
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building stip-ple")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                if let Some(Ok(hwnd)) = app.get_webview_window("bar").map(|b| b.hwnd()) {
                    appbar::unregister(hwnd);
                }
            }
        });
}

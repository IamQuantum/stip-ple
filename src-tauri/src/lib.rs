mod appbar;
mod audio;
mod brightness;
mod chat;
mod claude;
mod clipboard;
mod codex;
mod connections;
mod decode;
mod dsp;
mod geometry;
mod google;
pub mod guard;
mod handoff;
mod http;
mod icons;
mod instance;
mod kdeconnect;
mod keys;
mod lyrics;
mod meters;
mod network;
mod now_playing;
mod phone;
mod player;
mod queue;
mod remember;
mod seek;
mod settings;
mod sheet;
mod songs;
mod sound;
mod store;
pub mod taskbar;
mod toggles;
mod tray_data;
mod tray_host;
mod tray_window;
mod update;
mod weather;
mod window_list;
mod ytdlp;
mod ytmusic;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use tauri::Emitter;
use tauri::{
    AppHandle, DragDropEvent, Manager, PhysicalPosition, PhysicalSize, RunEvent, WindowEvent,
};
use windows::Win32::Foundation::POINT;
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint, MonitorFromWindow,
};
use windows::Win32::System::DataExchange::AddClipboardFormatListener;
use windows::Win32::System::Power::{POWERBROADCAST_SETTING, RegisterPowerSettingNotification};
use windows::Win32::System::SystemServices::{
    GUID_BATTERY_PERCENTAGE_REMAINING, GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS,
};
use windows::Win32::UI::Shell::ABN_FULLSCREENAPP;
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    DEVICE_NOTIFY_WINDOW_HANDLE, WM_CLIPBOARDUPDATE, WM_HOTKEY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, SetWindowLongPtrW, WS_EX_NOACTIVATE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, PBT_APMPOWERSTATUSCHANGE, SW_HIDE, SW_SHOWNOACTIVATE, ShowWindow,
};
use windows::Win32::UI::WindowsAndMessaging::{PBT_POWERSETTINGCHANGE, WM_POWERBROADCAST};
use windows::Win32::UI::WindowsAndMessaging::{
    RegisterWindowMessageW, SWP_NOMOVE, SWP_NOSIZE, WINDOWPOS, WM_DISPLAYCHANGE, WM_ENDSESSION,
    WM_WINDOWPOSCHANGED,
};
use windows::core::w;

use geometry::Monitor;
use sheet::SheetState;
use taskbar::{TaskbarApi, TaskbarGuard, Win32Taskbar};

static APP: OnceLock<AppHandle> = OnceLock::new();
/// Last seen charger state, so only plugging in (not every battery tick) pulses.
static ON_AC: AtomicBool = AtomicBool::new(false);
static GUARD: Mutex<Option<TaskbarGuard<Win32Taskbar>>> = Mutex::new(None);
/// Explorer broadcasts this when it (re)creates its taskbar, which also drops every app bar.
static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();

fn monitors(app: &AppHandle) -> Vec<Monitor> {
    let primary = app.primary_monitor().ok().flatten().map(|m| *m.position());
    app.available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let (p, s) = (m.position(), m.size());
            Monitor {
                rect: geometry::Rect {
                    left: p.x,
                    top: p.y,
                    right: p.x + s.width as i32,
                    bottom: p.y + s.height as i32,
                },
                primary: Some(*p) == primary,
                scale: m.scale_factor(),
            }
        })
        .collect()
}

fn own_page(url: &tauri::Url) -> bool {
    url.host_str() == Some("tauri.localhost")
        || cfg!(debug_assertions) && url.host_str() == Some("localhost")
}

/// The windows show stip·ple's own pages only. That is also why Tauri's default of leaving
/// SmartScreen off (`msSmartScreenProtection` in tauri.conf.json) is safe to keep.
fn stay() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::new("stay")
        .on_navigation(|_, url| own_page(url))
        .build()
}

/// Put the bar across the top of the primary monitor and (re)claim its space as an app bar.
fn place_bar(app: &AppHandle) {
    let Some(bar) = app.get_webview_window("bar") else {
        return;
    };
    let ms = monitors(app);
    let Some(m) = geometry::primary(&ms) else {
        return;
    };
    let Ok(hwnd) = bar.hwnd() else { return };
    let want = geometry::bar_rect(m);
    let got = appbar::register(hwnd, want).unwrap_or(want);
    let _ = bar.set_size(PhysicalSize::new(got.width() as u32, got.height() as u32));
    let _ = bar.set_position(PhysicalPosition::new(got.left, got.top));
    let fit = geometry::fit(m);
    if let Some(w) = sheet::window(app) {
        let _ = w.set_zoom(fit);
    }
    *app.state::<SheetState>().bar.lock().unwrap() = Some((got, m.scale * fit));
    sheet::place(app);
}

/// Sees messages Tauri does not surface: display changes (a monitor plugged in, unplugged or
/// made primary), Explorer restarts, and Windows signing out.
unsafe extern "system" fn bar_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    let explorer_restarted = TASKBAR_CREATED.get() == Some(&msg);
    if (msg == WM_DISPLAYCHANGE || explorer_restarted)
        && let Some(app) = APP.get()
    {
        let a = app.clone();
        // re-place after the message is handled, not inside this window procedure
        let _ = app.run_on_main_thread(move || {
            if explorer_restarted {
                // a stale registration makes Windows grant the space below it; start fresh
                if let Some(Ok(hwnd)) = a.get_webview_window("bar").map(|b| b.hwnd()) {
                    appbar::unregister(hwnd);
                }
            }
            place_bar(&a);
            if explorer_restarted {
                taskbar::on_taskbar_created(&Win32Taskbar);
            }
        });
    }
    if msg == WM_CLIPBOARDUPDATE
        && let Some(app) = APP.get()
    {
        kdeconnect::copied(app);
    }
    if msg == WM_HOTKEY
        && let Some(app) = APP.get()
    {
        let a = app.clone();
        let _ = app.run_on_main_thread(move || seek::toggle_seek(a));
    }
    if msg == WM_WINDOWPOSCHANGED {
        let pos = unsafe { &*(lp.0 as *const WINDOWPOS) };
        let moved_or_sized = !pos.flags.contains(SWP_NOMOVE | SWP_NOSIZE);
        if let (true, Some(app)) = (moved_or_sized, APP.get()) {
            let a = app.clone();
            // something else moved the bar (Explorer does after it restarts): take the granted spot back
            let _ = app.run_on_main_thread(move || {
                let Some(bar) = a.get_webview_window("bar") else {
                    return;
                };
                let granted = a.state::<SheetState>().bar.lock().unwrap().map(|(r, _)| r);
                let (Ok(p), Ok(s), Some(r)) = (bar.outer_position(), bar.outer_size(), granted)
                else {
                    return;
                };
                if (p.x, p.y, s.width as i32, s.height as i32)
                    != (r.left, r.top, r.width(), r.height())
                {
                    place_bar(&a);
                }
            });
        }
    }
    if msg == WM_POWERBROADCAST && wp.0 as u32 == PBT_POWERSETTINGCHANGE {
        let s = unsafe { &*(lp.0 as *const POWERBROADCAST_SETTING) };
        if s.PowerSetting == GUID_BATTERY_PERCENTAGE_REMAINING
            && let Some(app) = APP.get()
        {
            let _ = app.emit("power", meters::power_now());
        }
        if s.PowerSetting == GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS {
            let data =
                unsafe { std::slice::from_raw_parts(s.Data.as_ptr(), s.DataLength as usize) };
            if let (Some(level), Some(app)) =
                (brightness::brightness_from_power_setting(data), APP.get())
                && brightness::report(level)
            {
                let _ = app.emit("brightness", level);
            }
        }
    }
    if msg == appbar::APPBAR_CALLBACK && wp.0 as u32 == ABN_FULLSCREENAPP {
        let fullscreen = lp.0 != 0;
        let on_primary = unsafe {
            MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTONEAREST)
                == MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY)
        };
        // the app bar stays registered: only the window steps aside
        let hide = appbar::should_hide(fullscreen, on_primary);
        keys::BAR_HIDDEN.store(hide, Ordering::Relaxed);
        let show = if hide { SW_HIDE } else { SW_SHOWNOACTIVATE };
        unsafe {
            let _ = ShowWindow(hwnd, show);
        }
    }
    if msg == WM_POWERBROADCAST && wp.0 as u32 == PBT_APMPOWERSTATUSCHANGE {
        let (battery, ac) = meters::power();
        if let Some(app) = APP.get() {
            let _ = app.emit("power", meters::power_now());
        }
        let was = ON_AC.swap(ac, Ordering::Relaxed);
        if let (true, Some(level), Some(app)) =
            (meters::charger_connected(was, ac), battery, APP.get())
        {
            let _ = app.emit("charging", level);
        }
    }
    if msg == WM_ENDSESSION && wp.0 != 0 {
        // signing out or shutting down may skip RunEvent::Exit
        Win32Taskbar.set_visible(true);
    }
    unsafe { DefSubclassProc(hwnd, msg, wp, lp) }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    if !instance::only_one() {
        return;
    }
    taskbar::install_panic_restore();
    window_list::note_current_app();
    tauri::Builder::default()
        // raw input for a focused window would keep the keys from our own hook (keys.rs)
        .device_event_filter(tauri::DeviceEventFilter::Always)
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(stay())
        .manage(SheetState::default())
        .manage(meters::MeterState::default())
        .invoke_handler(tauri::generate_handler![
            sheet::toggle_sheet,
            sheet::hide_sheet,
            sheet::panel_ready,
            meters::read_meters,
            window_list::list_windows,
            window_list::focus_window,
            audio::get_volume,
            audio::set_volume,
            audio::set_muted,
            brightness::get_brightness,
            brightness::set_brightness,
            toggles::get_toggles,
            toggles::set_toggle,
            connections::connections,
            connections::connected_name,
            connections::wifi_scan,
            connections::wifi_connect,
            connections::connection_panel,
            sheet::toggle_wifi,
            icons::window_icon,
            network::get_network,
            meters::get_power,
            tray_host::tray_icons,
            tray_host::tray_click,
            tray_window::toggle_tray,
            tray_window::hide_tray,
            ytmusic::search_songs,
            ytmusic::similar_songs,
            remember::recent_songs,
            remember::recent_clear,
            player::player_state,
            player::play_song,
            player::play_list,
            player::queue_song,
            player::queue_remove,
            player::queue_jump,
            player::player_toggle,
            player::player_next,
            player::player_previous,
            player::player_seek,
            player::queue_move,
            player::queue_shuffle,
            player::player_repeat,
            player::player_endless,
            player::player_volume,
            player::player_sleep,
            player::player_shape,
            now_playing::now_playing,
            now_playing::media_toggle,
            now_playing::media_next,
            now_playing::media_previous,
            google::account,
            google::google_sign_in,
            google::google_sign_out,
            google::playlists,
            google::playlist_songs,
            google::google_guide,
            seek::seek,
            seek::seek_open,
            seek::seek_icon,
            seek::toggle_seek,
            store::todos,
            store::todo_add,
            store::todo_set,
            store::todo_remove,
            store::note,
            store::note_save,
            settings::settings,
            settings::settings_set,
            settings::theme_file,
            settings::autostart,
            settings::autostart_set,
            settings::quit,
            update::update,
            update::update_open,
            sound::click,
            store::ink,
            store::ink_set,
            weather::weather,
            weather::weather_places,
            weather::weather_set,
            lyrics::lyrics,
            lyrics::lyrics_on,
            lyrics::lyrics_set,
            clipboard::clips,
            clipboard::clip_copy,
            clipboard::clipboard_settings,
            clipboard::capture,
            kdeconnect::phone,
            kdeconnect::phone_seen,
            kdeconnect::phone_ring,
            kdeconnect::phone_send_file,
            kdeconnect::phone_share_clipboard,
            kdeconnect::phone_screenshot,
            kdeconnect::phone_got,
            claude::chat,
            claude::chat_send,
            claude::chat_answer,
            claude::chat_stop,
            claude::chat_new,
            claude::chat_sign_in
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            let _ = APP.set(handle.clone());
            settings::first_run();
            settings::first_autostart(&handle);
            let _ = TASKBAR_CREATED.set(unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) });
            place_bar(&handle);
            *GUARD.lock().unwrap() = Some(TaskbarGuard::new(Win32Taskbar));
            taskbar::keep_hidden();
            guard::start();
            tray_host::start(&handle);
            window_list::watch(&handle);
            audio::init(&handle);
            keys::install(&handle);
            network::watch(&handle);
            now_playing::watch(&handle);
            player::start(&handle);
            kdeconnect::start(&handle);
            sheet::hide_on_blur(&handle);
            if let Some(bar) = handle.get_webview_window("bar") {
                if let Ok(hwnd) = bar.hwnd() {
                    brightness::init(hwnd);
                    // clicks on the bar never take focus from the app in front: the first
                    // click on an icon then switches apps instead of activating the bar
                    unsafe {
                        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_NOACTIVATE.0 as isize);
                    }
                    ON_AC.store(meters::power().1, Ordering::Relaxed);
                    unsafe {
                        let _ = SetWindowSubclass(hwnd, Some(bar_proc), 1, 0);
                        // on battery, PBT_APMPOWERSTATUSCHANGE does not come for every percent
                        let _ = RegisterPowerSettingNotification(
                            HANDLE(hwnd.0),
                            &GUID_BATTERY_PERCENTAGE_REMAINING,
                            DEVICE_NOTIFY_WINDOW_HANDLE,
                        );
                    }
                    let _ = unsafe { AddClipboardFormatListener(hwnd) };
                    // Windows releases it when the bar's window goes
                    settings::register(hwnd, settings::load().shortcut);
                }
                let h = handle.clone();
                bar.on_window_event(move |e| match e {
                    WindowEvent::ScaleFactorChanged { .. } => place_bar(&h),
                    // closing the bar (Alt+F4) quits the whole app, so the taskbar comes back
                    WindowEvent::CloseRequested { .. } => h.exit(0),
                    WindowEvent::DragDrop(DragDropEvent::Enter { .. }) => kdeconnect::hovered(&h),
                    WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) => {
                        kdeconnect::dropped(&h, paths.clone())
                    }
                    _ => {}
                });
            }
            window_list::focus_last_app();
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building stip-ple")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                GUARD.lock().unwrap().take();
                remember::now();
                if let Some(Ok(hwnd)) = app.get_webview_window("bar").map(|b| b.hwnd()) {
                    appbar::unregister(hwnd);
                }
            }
        });
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_own_pages_open() {
        let own = |u: &str| super::own_page(&u.parse().unwrap());
        assert!(own("http://tauri.localhost/sheet.html"));
        assert!(!own("https://example.com/"));
        assert!(!own("https://tauri.localhost.example.com/"));
        assert!(!own("file:///C:/a.html"));
        assert!(!own("data:text/html,x"));
    }
}

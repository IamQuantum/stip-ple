//! Screen brightness through WMI, and every change as a "brightness" event.
//! WMI calls take 50–200 ms, so they all run on one worker thread, never the UI thread.

use serde::Deserialize;
use std::sync::OnceLock;
use std::sync::mpsc::{Receiver, Sender, channel};
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::System::Power::RegisterPowerSettingNotification;
use windows::Win32::System::SystemServices::GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS;
use windows::Win32::UI::WindowsAndMessaging::DEVICE_NOTIFY_WINDOW_HANDLE;
use wmi::WMIConnection;

/// The DWORD percentage Windows sends with GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS.
pub fn brightness_from_power_setting(data: &[u8]) -> Option<f64> {
    let bytes: [u8; 4] = data.get(..4)?.try_into().ok()?;
    Some(u32::from_le_bytes(bytes) as f64)
}

enum Req {
    Get(Sender<Option<f64>>),
    Set(f64),
}

static WORKER: OnceLock<Sender<Req>> = OnceLock::new();

#[derive(Deserialize)]
#[allow(non_camel_case_types, non_snake_case)]
struct WmiMonitorBrightness {
    CurrentBrightness: u8,
}

#[derive(Deserialize)]
#[allow(non_camel_case_types, non_snake_case)]
struct WmiMonitorBrightnessMethods {
    __Path: String,
}

#[derive(serde::Serialize)]
#[allow(non_snake_case)]
struct SetArgs {
    Timeout: u32,
    Brightness: u8,
}

fn serve(rx: Receiver<Req>) {
    // None when the screen has no WMI brightness (external monitor, desktop PC)
    let con = WMIConnection::with_namespace_path("ROOT\\WMI").ok();
    while let Ok(mut req) = rx.recv() {
        // a dragged slider sends many values: only the newest matters
        while let Ok(next) = rx.try_recv() {
            if let (Req::Set(_), Req::Set(_)) = (&req, &next) {
                req = next;
            } else {
                handle(&con, req);
                req = next;
            }
        }
        handle(&con, req);
    }
}

fn handle(con: &Option<WMIConnection>, req: Req) {
    match req {
        Req::Get(reply) => {
            let level = con.as_ref().and_then(|c| {
                let rows: Vec<WmiMonitorBrightness> = c.query().ok()?;
                rows.first().map(|r| r.CurrentBrightness as f64)
            });
            let _ = reply.send(level);
        }
        Req::Set(level) => {
            let Some(c) = con else { return };
            let Ok(methods) = c.query::<WmiMonitorBrightnessMethods>() else {
                return;
            };
            for m in methods {
                let args = SetArgs {
                    Timeout: 0,
                    Brightness: level.clamp(0.0, 100.0).round() as u8,
                };
                let _: Result<(), _> = c.exec_instance_method::<WmiMonitorBrightnessMethods, ()>(
                    &m.__Path,
                    "WmiSetBrightness",
                    args,
                );
            }
        }
    }
}

/// Starts the worker and asks Windows to tell the bar window about brightness changes
/// (WM_POWERBROADCAST / PBT_POWERSETTINGCHANGE, handled in lib.rs). No polling.
pub fn init(bar: HWND) {
    let (tx, rx) = channel();
    if WORKER.set(tx).is_ok() {
        let _ = std::thread::Builder::new()
            .name("brightness".into())
            .spawn(move || serve(rx));
    }
    unsafe {
        let _ = RegisterPowerSettingNotification(
            HANDLE(bar.0),
            &GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS,
            DEVICE_NOTIFY_WINDOW_HANDLE,
        );
    }
}

#[tauri::command]
pub async fn get_brightness() -> Option<f64> {
    let (tx, rx) = channel();
    WORKER.get()?.send(Req::Get(tx)).ok()?;
    rx.recv().ok().flatten()
}

#[tauri::command]
pub fn set_brightness(level: f64) {
    if let Some(w) = WORKER.get() {
        let _ = w.send(Req::Set(level));
    }
}

/// Windows sends the current level once right after registering; only later, different values are changes.
pub fn is_change(prev: Option<f64>, now: f64) -> bool {
    prev.is_some_and(|p| p != now)
}

static LAST: std::sync::Mutex<Option<f64>> = std::sync::Mutex::new(None);

/// Records a reported level; true when it should pulse the Dot.
pub fn report(level: f64) -> bool {
    let mut last = LAST.lock().unwrap();
    let change = is_change(*last, level);
    *last = Some(level);
    change
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_new_level_after_the_first_report_is_a_change() {
        assert!(!is_change(None, 20.0));
        assert!(!is_change(Some(20.0), 20.0));
        assert!(is_change(Some(20.0), 30.0));
    }

    #[test]
    fn reads_the_percentage_from_the_notification() {
        assert_eq!(brightness_from_power_setting(&[0x37, 0, 0, 0]), Some(55.0));
        assert_eq!(brightness_from_power_setting(&[0x37, 0]), None);
    }

    #[test]
    fn live_wmi_round_trip_keeps_the_level() {
        let (tx, rx) = channel();
        std::thread::spawn(move || serve(rx));
        let get = || {
            let (r, w) = channel();
            tx.send(Req::Get(r)).unwrap();
            w.recv().unwrap()
        };
        let before = get().expect("this laptop's panel has WMI brightness");
        tx.send(Req::Set(before)).unwrap();
        assert_eq!(get(), Some(before));
    }
}

//! System volume of the default output device: read, set, and every change as a "volume" event.

use serde::Serialize;
use std::cell::RefCell;
use std::sync::OnceLock;
use tauri::{AppHandle, Emitter};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl,
};
use windows::Win32::Media::Audio::{
    AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE, EDataFlow, ERole, IMMDeviceEnumerator,
    IMMNotificationClient, IMMNotificationClient_Impl, MMDeviceEnumerator, eMultimedia, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::core::PCWSTR;
use windows_core::implement;

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct Volume {
    pub level: f64,
    pub muted: bool,
}

/// 0..100 → the 0.0..1.0 scalar Core Audio uses.
pub fn level_to_scalar(level: f64) -> f32 {
    (level.clamp(0.0, 100.0) / 100.0) as f32
}

static APP: OnceLock<AppHandle> = OnceLock::new();

/// What Core Audio sends when there is no output device at all.
const SILENT: Volume = Volume {
    level: 0.0,
    muted: true,
};

struct Bound {
    endpoint: IAudioEndpointVolume,
    callback: IAudioEndpointVolumeCallback,
}

thread_local! {
    // COM objects live on the main thread; commands and key presses run there too.
    static ENUMERATOR: RefCell<Option<(IMMDeviceEnumerator, IMMNotificationClient)>> = const { RefCell::new(None) };
    static BOUND: RefCell<Option<Bound>> = const { RefCell::new(None) };
}

#[implement(IAudioEndpointVolumeCallback)]
struct VolumeChanged;

impl IAudioEndpointVolumeCallback_Impl for VolumeChanged_Impl {
    fn OnNotify(&self, data: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows::core::Result<()> {
        // called on a Core Audio worker thread; emitting is thread-safe
        if let (Some(app), Some(d)) = (APP.get(), unsafe { data.as_ref() }) {
            let _ = app.emit(
                "volume",
                Volume {
                    level: d.fMasterVolume as f64 * 100.0,
                    muted: d.bMuted.as_bool(),
                },
            );
        }
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct DeviceChanged;

impl IMMNotificationClient_Impl for DeviceChanged_Impl {
    fn OnDefaultDeviceChanged(
        &self,
        flow: EDataFlow,
        role: ERole,
        _: &PCWSTR,
    ) -> windows::core::Result<()> {
        if flow == eRender && role == eMultimedia {
            if let Some(app) = APP.get() {
                // headphones plugged in: follow the new default device, on the main thread
                let a = app.clone();
                let _ = app.run_on_main_thread(move || {
                    bind();
                    let _ = a.emit("volume", get_volume());
                });
            }
        }
        Ok(())
    }
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> windows::core::Result<()> {
        Ok(())
    }
}

/// (Re)attach to the current default output device. No device leaves nothing bound.
fn bind() {
    BOUND.with_borrow_mut(|bound| {
        if let Some(old) = bound.take() {
            unsafe {
                let _ = old.endpoint.UnregisterControlChangeNotify(&old.callback);
            }
        }
        *bound = ENUMERATOR.with_borrow(|e| {
            let (enumerator, _) = e.as_ref()?;
            unsafe {
                let device = enumerator
                    .GetDefaultAudioEndpoint(eRender, eMultimedia)
                    .ok()?;
                let endpoint: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
                let callback: IAudioEndpointVolumeCallback = VolumeChanged.into();
                endpoint.RegisterControlChangeNotify(&callback).ok()?;
                Some(Bound { endpoint, callback })
            }
        });
    });
}

/// Call once on the main thread (COM is already initialised there by the window system).
pub fn init(app: &AppHandle) {
    let _ = APP.set(app.clone());
    let created = || unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let client: IMMNotificationClient = DeviceChanged.into();
        enumerator
            .RegisterEndpointNotificationCallback(&client)
            .ok()?;
        Some((enumerator, client))
    };
    ENUMERATOR.with_borrow_mut(|e| *e = created());
    bind();
}

fn with_endpoint<T>(f: impl FnOnce(&IAudioEndpointVolume) -> Option<T>) -> Option<T> {
    BOUND.with_borrow(|b| b.as_ref().and_then(|b| f(&b.endpoint)))
}

#[tauri::command]
pub fn get_volume() -> Volume {
    with_endpoint(|e| unsafe {
        Some(Volume {
            level: e.GetMasterVolumeLevelScalar().ok()? as f64 * 100.0,
            muted: e.GetMute().ok()?.as_bool(),
        })
    })
    .unwrap_or(SILENT)
}

#[tauri::command]
pub fn set_volume(level: f64) {
    with_endpoint(|e| unsafe {
        e.SetMasterVolumeLevelScalar(level_to_scalar(level), std::ptr::null())
            .ok()
    });
}

#[tauri::command]
pub fn set_muted(muted: bool) {
    with_endpoint(|e| unsafe { e.SetMute(muted, std::ptr::null()).ok() });
}

/// Moves the volume by `delta` points (used by the volume keys); unmutes when going up.
pub fn step_volume(delta: f64) {
    let v = get_volume();
    if delta > 0.0 && v.muted {
        set_muted(false);
    }
    set_volume(v.level + delta);
}

pub fn toggle_mute() {
    set_muted(!get_volume().muted);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_maps_to_scalar_and_clamps() {
        assert_eq!(level_to_scalar(55.0), 0.55);
        assert_eq!(level_to_scalar(-5.0), 0.0);
        assert_eq!(level_to_scalar(120.0), 1.0);
    }
}

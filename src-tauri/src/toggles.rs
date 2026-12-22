//! Quick toggles: Wi-Fi, Bluetooth, Do not disturb and Night light.

use serde::{Deserialize, Serialize};
use windows::Devices::Radios::{Radio, RadioKind, RadioState};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_BINARY, RRF_RT_REG_BINARY, RegGetValueW, RegSetKeyValueW,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, w};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum Toggle {
    Wifi,
    Bluetooth,
    DoNotDisturb,
    NightLight,
}

// Night light's CloudStore blob, as Windows 11 writes it:
//   0..10  header            43 42 01 00 0a 02 01 00 2a 06
//   10..15 change time       5-byte varint, Unix seconds (Windows ignores a write without a newer one)
//   15..18                   2a 2b 0e
//   18     inner length
//   19..23 inner header      43 42 01 00
//   23..25 "10 00" only when on
const HEAD: [u8; 10] = [0x43, 0x42, 0x01, 0x00, 0x0a, 0x02, 0x01, 0x00, 0x2a, 0x06];
const ON: [u8; 2] = [0x10, 0x00];

/// Some(state) when the blob has the layout above.
pub fn night_light_is_on(data: &[u8]) -> Option<bool> {
    let known = data.len() > 25
        && data[..10] == HEAD
        && data[10..14].iter().all(|b| b & 0x80 != 0)
        && data[14] & 0x80 == 0
        && data[15..18] == [0x2a, 0x2b, 0x0e]
        && data[19..23] == HEAD[..4]
        && data.len() >= 19 + data[18] as usize;
    known.then(|| data[23..25] == ON)
}

/// The blob with Night light set to `on` and a newer change time; None for an unknown layout.
pub fn night_light_flip(data: &[u8], on: bool) -> Option<Vec<u8>> {
    let was = night_light_is_on(data)?;
    let mut out = data.to_vec();
    if on && !was {
        out.splice(23..23, ON);
        out[18] = out[18].checked_add(2)?;
    } else if !on && was {
        out.drain(23..25);
        out[18] -= 2;
    }
    let old = data[10..15]
        .iter()
        .rev()
        .fold(0u64, |acc, b| (acc << 7) | (b & 0x7f) as u64);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    let mut t = now.max(old + 1);
    for (i, b) in out[10..15].iter_mut().enumerate() {
        *b = (t & 0x7f) as u8 | if i < 4 { 0x80 } else { 0 };
        t >>= 7;
    }
    Some(out)
}

const NIGHT_LIGHT_KEY: windows::core::PCWSTR = w!(
    "Software\\Microsoft\\Windows\\CurrentVersion\\CloudStore\\Store\\DefaultAccount\\Current\\default$windows.data.bluelightreduction.bluelightreductionstate\\windows.data.bluelightreduction.bluelightreductionstate"
);

fn radio(kind: RadioKind) -> Option<Radio> {
    let radios = Radio::GetRadiosAsync().ok()?.join().ok()?;
    (0..radios.Size().ok()?)
        .filter_map(|i| radios.GetAt(i).ok())
        .find(|r| r.Kind().ok() == Some(kind))
}

fn radio_kind(t: Toggle) -> Option<RadioKind> {
    match t {
        Toggle::Wifi => Some(RadioKind::WiFi),
        Toggle::Bluetooth => Some(RadioKind::Bluetooth),
        _ => None,
    }
}

fn night_light_blob() -> Option<Vec<u8>> {
    let mut len = 0u32;
    unsafe {
        let ok = RegGetValueW(
            HKEY_CURRENT_USER,
            NIGHT_LIGHT_KEY,
            w!("Data"),
            RRF_RT_REG_BINARY,
            None,
            None,
            Some(&mut len),
        );
        if ok != ERROR_SUCCESS {
            return None;
        }
        let mut buf = vec![0u8; len as usize];
        let ok = RegGetValueW(
            HKEY_CURRENT_USER,
            NIGHT_LIGHT_KEY,
            w!("Data"),
            RRF_RT_REG_BINARY,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut len),
        );
        (ok == ERROR_SUCCESS).then(|| buf[..len as usize].to_vec())
    }
}

// WNF_SHEL_QUIETHOURS_ACTIVE_PROFILE_CHANGED: the shell's Do not disturb profile (0 = off).
// Windows 11 has no public API and no registry value for it, so it can only be read here.
const WNF_QUIET_HOURS: u64 = 0x0D83_063E_A3BF_1C75;

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQueryWnfStateData(
        name: *const u64,
        type_id: *const u8,
        scope: *const u8,
        stamp: *mut u32,
        buf: *mut u8,
        size: *mut u32,
    ) -> i32;
}

fn do_not_disturb() -> Option<bool> {
    let (mut stamp, mut buf, mut size) = (0u32, [0u8; 4], 4u32);
    let status = unsafe {
        NtQueryWnfStateData(
            &WNF_QUIET_HOURS,
            std::ptr::null(),
            std::ptr::null(),
            &mut stamp,
            buf.as_mut_ptr(),
            &mut size,
        )
    };
    (status == 0 && size == 4).then(|| u32::from_le_bytes(buf) != 0)
}

pub(crate) fn open_settings(page: &str) {
    unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(page),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}

fn state(t: Toggle) -> Option<bool> {
    match t {
        Toggle::Wifi | Toggle::Bluetooth => {
            Some(radio(radio_kind(t)?)?.State().ok()? == RadioState::On)
        }
        Toggle::NightLight => night_light_is_on(&night_light_blob()?),
        Toggle::DoNotDisturb => do_not_disturb(),
    }
}

/// Toggles this PC has (no Bluetooth radio → no Bluetooth toggle). Blocking WinRT calls: async command, off the UI thread.
#[tauri::command]
pub async fn get_toggles() -> Vec<(Toggle, bool)> {
    [
        Toggle::Wifi,
        Toggle::Bluetooth,
        Toggle::DoNotDisturb,
        Toggle::NightLight,
    ]
    .into_iter()
    .filter_map(|t| Some((t, state(t)?)))
    .collect()
}

#[tauri::command]
pub async fn set_toggle(toggle: Toggle, on: bool) -> bool {
    match toggle {
        Toggle::Wifi | Toggle::Bluetooth => {
            let set = || -> Option<()> {
                Radio::RequestAccessAsync().ok()?.join().ok()?;
                let r = radio(radio_kind(toggle)?)?;
                r.SetStateAsync(if on { RadioState::On } else { RadioState::Off })
                    .ok()?
                    .join()
                    .ok()?;
                Some(())
            };
            set();
        }
        Toggle::NightLight => match night_light_blob().and_then(|d| night_light_flip(&d, on)) {
            Some(next) => unsafe {
                let _ = RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    NIGHT_LIGHT_KEY,
                    w!("Data"),
                    REG_BINARY.0,
                    Some(next.as_ptr().cast()),
                    next.len() as u32,
                );
            },
            None => open_settings("ms-settings:nightlight"),
        },
        // no way for an app to switch it: hand over to Windows' own switch
        Toggle::DoNotDisturb => open_settings("ms-settings:notifications"),
    }
    state(toggle).unwrap_or(!on)
}

#[cfg(test)]
mod tests {
    use super::*;

    const OFF: &[u8] = include_bytes!("../tests/fixtures/nightlight-off.bin");

    #[test]
    fn captured_blob_reads_as_off() {
        assert_eq!(night_light_is_on(OFF), Some(false));
    }

    #[test]
    fn flipping_on_and_back_round_trips() {
        let on = night_light_flip(OFF, true).unwrap();
        assert_eq!(night_light_is_on(&on), Some(true));
        let off = night_light_flip(&on, false).unwrap();
        assert_eq!(night_light_is_on(&off), Some(false));
        // only the change timestamp differs from the original (Windows ignores a write without a newer one)
        assert_eq!(off.len(), OFF.len());
        assert_eq!(off[..10], OFF[..10]);
        assert_eq!(off[15..], OFF[15..]);
        assert!(stamp(&off) > stamp(OFF));
    }

    #[test]
    fn flipping_to_the_current_state_changes_nothing_but_the_stamp() {
        assert_eq!(
            night_light_is_on(&night_light_flip(OFF, false).unwrap()),
            Some(false)
        );
    }

    #[test]
    fn unknown_blobs_are_refused() {
        assert_eq!(night_light_is_on(&[1, 2, 3]), None);
        assert_eq!(night_light_flip(&[1, 2, 3], true), None);
        let mut odd = OFF.to_vec();
        odd[16] = 0x99;
        assert_eq!(night_light_flip(&odd, true), None);
    }

    #[test]
    fn toggles_serialise_kebab_case() {
        assert_eq!(
            serde_json::to_string(&Toggle::DoNotDisturb).unwrap(),
            "\"do-not-disturb\""
        );
    }

    #[test]
    fn live_states_read_without_crashing() {
        // this laptop has Wi-Fi and Night light; DND can always be read
        assert!(state(Toggle::Wifi).is_some());
        assert!(state(Toggle::NightLight).is_some());
        assert!(do_not_disturb().is_some());
    }

    fn stamp(d: &[u8]) -> u64 {
        d[10..15]
            .iter()
            .rev()
            .fold(0, |acc, b| (acc << 7) | (b & 0x7f) as u64)
    }
}

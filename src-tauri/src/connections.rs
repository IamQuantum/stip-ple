//! The lists behind the Wi-Fi and Bluetooth toggles: what is connected and what is in reach.

use std::time::Duration;

use serde::Serialize;
use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice};
use windows::Devices::Enumeration::DeviceInformation;
use windows::Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation};
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, HANDLE};
use windows::Win32::NetworkManagement::WiFi::{
    WLAN_AVAILABLE_NETWORK_CONNECTED, WLAN_AVAILABLE_NETWORK_HAS_PROFILE,
    WLAN_AVAILABLE_NETWORK_LIST, WLAN_CONNECTION_PARAMETERS, WLAN_INTERFACE_INFO_LIST,
    WlanCloseHandle, WlanConnect, WlanEnumInterfaces, WlanFreeMemory, WlanGetAvailableNetworkList,
    WlanOpenHandle, WlanScan, dot11_BSS_type_any, wlan_connection_mode_profile,
};
use windows::core::{GUID, HSTRING, PCWSTR};

use crate::toggles::{Toggle, open_settings};

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Connection {
    pub name: String,
    pub connected: bool,
    /// Windows has it saved: it can connect without asking anything.
    pub known: bool,
    pub secured: bool,
    /// 1 to 4; None for Bluetooth.
    pub signal: Option<u8>,
}

/// Windows lists a network once per saved profile and once without: one row each here, the
/// connected one first, then the saved ones, then by signal.
fn tidy(rows: Vec<Connection>) -> Vec<Connection> {
    let mut out: Vec<Connection> = Vec::new();
    for r in rows.into_iter().filter(|r| !r.name.trim().is_empty()) {
        match out.iter_mut().find(|o| o.name == r.name) {
            Some(o) => {
                o.connected |= r.connected;
                o.known |= r.known;
                o.signal = o.signal.max(r.signal);
            }
            None => out.push(r),
        }
    }
    out.sort_by_key(|r| {
        (
            !r.connected,
            !r.known,
            std::cmp::Reverse(r.signal),
            r.name.to_lowercase(),
        )
    });
    out
}

fn bars(quality: u32) -> u8 {
    (quality.min(100).div_ceil(25) as u8).max(1)
}

/// Windows' Wi-Fi service, closed again when dropped.
struct Wlan(HANDLE, GUID);

impl Drop for Wlan {
    fn drop(&mut self) {
        unsafe { WlanCloseHandle(self.0, None) };
    }
}

impl Wlan {
    fn open() -> Option<Wlan> {
        unsafe {
            let (mut version, mut h) = (0, HANDLE::default());
            if WlanOpenHandle(2, None, &mut version, &mut h) != 0 {
                return None;
            }
            let mut wlan = Wlan(h, GUID::zeroed());
            let mut list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
            if WlanEnumInterfaces(h, None, &mut list) != 0 {
                return None;
            }
            let first = ((*list).dwNumberOfItems > 0).then(|| (*list).InterfaceInfo[0]);
            WlanFreeMemory(list.cast());
            wlan.1 = first?.InterfaceGuid;
            Some(wlan)
        }
    }

    /// Every network in reach, each with the name of its saved profile ("" without one).
    fn networks(&self) -> Result<Vec<(Connection, String)>, String> {
        let mut out = Vec::new();
        unsafe {
            let mut list: *mut WLAN_AVAILABLE_NETWORK_LIST = std::ptr::null_mut();
            let code = WlanGetAvailableNetworkList(self.0, &self.1, 0, None, &mut list);
            if code == ERROR_ACCESS_DENIED.0 {
                return Err("location".into());
            }
            if code != 0 {
                return Err("Can't list the networks".into());
            }
            let rows = std::slice::from_raw_parts(
                (&raw const (*list).Network)
                    .cast::<windows::Win32::NetworkManagement::WiFi::WLAN_AVAILABLE_NETWORK>(),
                (*list).dwNumberOfItems as usize,
            );
            for n in rows {
                let len = (n.dot11Ssid.uSSIDLength as usize).min(32);
                let end = n.strProfileName.iter().position(|&c| c == 0).unwrap_or(0);
                let has = |flag| n.dwFlags & flag != 0;
                out.push((
                    Connection {
                        name: String::from_utf8_lossy(&n.dot11Ssid.ucSSID[..len]).into_owned(),
                        connected: has(WLAN_AVAILABLE_NETWORK_CONNECTED),
                        known: has(WLAN_AVAILABLE_NETWORK_HAS_PROFILE),
                        secured: n.bSecurityEnabled.as_bool(),
                        signal: Some(bars(n.wlanSignalQuality)),
                    },
                    String::from_utf16_lossy(&n.strProfileName[..end]),
                ));
            }
            WlanFreeMemory(list.cast());
        }
        Ok(out)
    }
}

fn bluetooth() -> windows::core::Result<Vec<Connection>> {
    let mut out = Vec::new();
    let mut add = |name: String, status: BluetoothConnectionStatus| {
        out.push(Connection {
            name,
            connected: status == BluetoothConnectionStatus::Connected,
            known: true,
            secured: false,
            signal: None,
        })
    };
    let paired = BluetoothDevice::GetDeviceSelectorFromPairingState(true)?;
    for d in DeviceInformation::FindAllAsyncAqsFilter(&paired)?.join()? {
        // one that can't be opened is left out, not the end of the list
        if let Ok(b) = BluetoothDevice::FromIdAsync(&d.Id()?).and_then(|b| b.join()) {
            add(b.Name()?.to_string(), b.ConnectionStatus()?);
        }
    }
    let paired = BluetoothLEDevice::GetDeviceSelectorFromPairingState(true)?;
    for d in DeviceInformation::FindAllAsyncAqsFilter(&paired)?.join()? {
        if let Ok(b) = BluetoothLEDevice::FromIdAsync(&d.Id()?).and_then(|b| b.join()) {
            add(b.Name()?.to_string(), b.ConnectionStatus()?);
        }
    }
    Ok(out)
}

/// Wi-Fi networks in reach, or paired Bluetooth devices. "location": Windows keeps the networks
/// from programs until location access is on.
#[tauri::command]
pub async fn connections(kind: Toggle) -> Result<Vec<Connection>, String> {
    if kind == Toggle::Bluetooth {
        let list = bluetooth().map_err(|_| "Can't list the devices")?;
        return Ok(tidy(list));
    }
    let wlan = Wlan::open().ok_or("Can't list the networks")?;
    Ok(tidy(wlan.networks()?.into_iter().map(|(c, _)| c).collect()))
}

/// The Wi-Fi network in use, also behind a VPN. Asked without the list, which counts as using
/// the location.
fn wifi_name() -> Option<String> {
    NetworkInformation::GetConnectionProfiles()
        .ok()?
        .into_iter()
        .find(|p| {
            p.IsWlanConnectionProfile().unwrap_or(false)
                && p.GetNetworkConnectivityLevel()
                    .is_ok_and(|l| l != NetworkConnectivityLevel::None)
        })
        .and_then(|p| Some(p.ProfileName().ok()?.to_string()))
}

/// What to show on the toggle: the network, or the device and how many more; None for nothing.
#[tauri::command]
pub async fn connected_name(kind: Toggle) -> Option<String> {
    if kind == Toggle::Wifi {
        return wifi_name();
    }
    let mut on = tidy(bluetooth().ok()?);
    on.retain(|d| d.connected);
    let first = on.first()?.name.clone();
    Some(match on.len() {
        1 => first,
        n => format!("{first} +{}", n - 1),
    })
}

/// Looks for networks; the list is up to date when it returns (Windows gives a scan 4 seconds).
#[tauri::command]
pub async fn wifi_scan() {
    let scan = || {
        if let Some(w) = Wlan::open()
            && unsafe { WlanScan(w.0, &w.1, None, None, None) } == 0
        {
            std::thread::sleep(Duration::from_secs(4));
        }
    };
    let _ = tauri::async_runtime::spawn_blocking(scan).await;
}

/// Connects to a saved network and waits until it is up.
#[tauri::command]
pub async fn wifi_connect(name: String) -> Result<(), String> {
    let failed = format!("Couldn't connect to {name}");
    let join = move || -> Option<()> {
        let wlan = Wlan::open()?;
        let all = wlan.networks().ok()?;
        let (_, profile) = all.iter().find(|(c, p)| c.name == name && !p.is_empty())?;
        let profile = HSTRING::from(profile);
        let how = WLAN_CONNECTION_PARAMETERS {
            wlanConnectionMode: wlan_connection_mode_profile,
            strProfile: PCWSTR(profile.as_ptr()),
            dot11BssType: dot11_BSS_type_any,
            ..Default::default()
        };
        if unsafe { WlanConnect(wlan.0, &wlan.1, &how, None) } != 0 {
            return None;
        }
        (0..30).find_map(|_| {
            std::thread::sleep(Duration::from_millis(500));
            let now = wlan.networks().ok()?;
            now.iter()
                .any(|(c, _)| c.connected && c.name == name)
                .then_some(())
        })
    };
    let done = tauri::async_runtime::spawn_blocking(join).await;
    done.ok().flatten().ok_or(failed)
}

/// Windows' own panel: it asks for a new network's password, and connects Bluetooth devices.
#[tauri::command]
pub fn connection_panel(kind: Toggle) {
    open_settings(match kind {
        Toggle::Bluetooth => "ms-actioncenter:controlcenter/bluetooth",
        _ => "ms-availablenetworks:",
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn net(name: &str, connected: bool, known: bool, signal: u8) -> Connection {
        Connection {
            name: name.into(),
            connected,
            known,
            secured: true,
            signal: Some(signal),
        }
    }

    #[test]
    fn one_row_per_network_the_useful_ones_first() {
        let rows = vec![
            net("Cafe", false, false, 4),
            net("Home", false, false, 2),
            net("", false, false, 4), // hidden
            net("Work", false, true, 1),
            net("Home", true, true, 3),
            net("Attic", false, false, 4),
        ];
        let out = tidy(rows);
        let names: Vec<_> = out.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Home", "Work", "Attic", "Cafe"]);
        assert_eq!(out[0], net("Home", true, true, 3));
    }

    #[test]
    fn signal_has_four_steps() {
        assert_eq!(
            [0, 1, 25, 26, 75, 100, 250].map(bars),
            [1, 1, 1, 2, 3, 4, 4]
        );
    }

    #[test]
    #[ignore = "needs Wi-Fi on; changes nothing"]
    fn live_lists_can_be_read() {
        tauri::async_runtime::block_on(async {
            wifi_scan().await;
            let nets = connections(Toggle::Wifi).await.unwrap();
            let name = connected_name(Toggle::Wifi).await;
            println!(
                "{} networks, {} saved",
                nets.len(),
                nets.iter().filter(|n| n.known).count()
            );
            assert!(nets[0].connected && name.as_deref() == Some(nets[0].name.as_str()));
            let devices = connections(Toggle::Bluetooth).await.unwrap();
            println!(
                "{} paired devices, {} connected",
                devices.len(),
                devices.iter().filter(|d| d.connected).count()
            );
        });
    }
}

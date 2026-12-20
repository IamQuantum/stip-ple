//! Network state for the bar: Wi-Fi, Ethernet or none, and every change as a "network" event.

use serde::Serialize;
use std::sync::OnceLock;
use tauri::{AppHandle, Emitter};
use windows::Networking::Connectivity::{
    NetworkConnectivityLevel, NetworkInformation, NetworkStatusChangedEventHandler,
};

#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum NetKind {
    Wifi,
    Ethernet,
    None,
}

pub fn net_kind(connected: bool, wlan: bool) -> NetKind {
    match (connected, wlan) {
        (false, _) => NetKind::None,
        (true, true) => NetKind::Wifi,
        (true, false) => NetKind::Ethernet,
    }
}

fn read() -> NetKind {
    let Ok(profile) = NetworkInformation::GetInternetConnectionProfile() else {
        return NetKind::None;
    };
    let connected = profile.GetNetworkConnectivityLevel().ok()
        == Some(NetworkConnectivityLevel::InternetAccess);
    net_kind(
        connected,
        profile.IsWlanConnectionProfile().unwrap_or(false),
    )
}

#[tauri::command]
pub async fn get_network() -> NetKind {
    read()
}

static APP: OnceLock<AppHandle> = OnceLock::new();

/// Windows calls back on every network change (on its own thread); nothing polls.
pub fn watch(app: &AppHandle) {
    let _ = APP.set(app.clone());
    let handler = NetworkStatusChangedEventHandler::new(|_| {
        if let Some(app) = APP.get() {
            let _ = app.emit("network", read());
        }
        Ok(())
    });
    let _ = NetworkInformation::NetworkStatusChanged(&handler);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_from_connection() {
        assert_eq!(net_kind(false, true), NetKind::None);
        assert_eq!(net_kind(false, false), NetKind::None);
        assert_eq!(net_kind(true, true), NetKind::Wifi);
        assert_eq!(net_kind(true, false), NetKind::Ethernet);
    }

    #[test]
    fn kinds_serialise_kebab_case() {
        assert_eq!(serde_json::to_string(&NetKind::Wifi).unwrap(), "\"wifi\"");
    }
}

//! CPU, RAM, battery and network for the System Tile. Read only when the Sheet asks.

use serde::Serialize;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct Meters {
    pub cpu: f64,
    pub ram: f64,
    pub battery: Option<f64>,
    pub charging: bool,
    pub net_bps: f64,
}

/// Cumulative times from `GetSystemTimes`; `kernel` includes `idle`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CpuTimes {
    pub idle: u64,
    pub kernel: u64,
    pub user: u64,
}

pub fn cpu_percent(prev: CpuTimes, now: CpuTimes) -> f64 {
    let total = (now.kernel + now.user).saturating_sub(prev.kernel + prev.user);
    let idle = now.idle.saturating_sub(prev.idle);
    if total == 0 {
        return 0.0;
    }
    (total.saturating_sub(idle)) as f64 * 100.0 / total as f64
}

pub fn net_rate(prev: u64, now: u64, elapsed: Duration) -> f64 {
    let secs = elapsed.as_secs_f64();
    if now < prev || secs == 0.0 {
        return 0.0;
    }
    (now - prev) as f64 / secs
}

/// The previous CPU and network sample, so each read reports the rate since the last one.
#[derive(Default)]
pub struct MeterState(Mutex<Option<(Instant, CpuTimes, u64)>>);

fn ft(f: FILETIME) -> u64 {
    ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
}

fn cpu_times() -> CpuTimes {
    let (mut idle, mut kernel, mut user) = Default::default();
    unsafe {
        let _ = GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user));
    }
    CpuTimes {
        idle: ft(idle),
        kernel: ft(kernel),
        user: ft(user),
    }
}

fn ram_percent() -> f64 {
    let mut m = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    unsafe {
        let _ = GlobalMemoryStatusEx(&mut m);
    }
    m.dwMemoryLoad as f64
}

/// (battery percent or None when there is no battery, charger connected)
pub fn power() -> (Option<f64>, bool) {
    let mut p = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut p) }.is_err() {
        return (None, false);
    }
    let battery = (p.BatteryFlag != 128 && p.BatteryLifePercent <= 100)
        .then_some(p.BatteryLifePercent as f64);
    (battery, p.ACLineStatus == 1)
}

/// Bytes in + out on physical interfaces that are up (virtual adapters would count traffic twice).
fn net_bytes() -> u64 {
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    unsafe {
        if GetIfTable2(&mut table).is_err() || table.is_null() {
            return 0;
        }
        let t = &*table;
        let rows = std::slice::from_raw_parts(t.Table.as_ptr(), t.NumEntries as usize);
        let sum = rows
            .iter()
            .filter(|r| {
                r.InterfaceAndOperStatusFlags._bitfield & 1 != 0 && r.OperStatus == IfOperStatusUp
            })
            .map(|r| r.InOctets + r.OutOctets)
            .sum();
        FreeMibTable(table as *const _);
        sum
    }
}

#[tauri::command]
pub fn read_meters(state: tauri::State<'_, MeterState>) -> Meters {
    let now = Instant::now();
    let (cpu_now, net_now) = (cpu_times(), net_bytes());
    let mut last = state.0.lock().unwrap();
    let (cpu, net_bps) = match *last {
        Some((t, c, n)) => (cpu_percent(c, cpu_now), net_rate(n, net_now, now - t)),
        None => (0.0, 0.0),
    };
    *last = Some((now, cpu_now, net_now));
    let (battery, charging) = power();
    Meters {
        cpu,
        ram: ram_percent(),
        battery,
        charging,
        net_bps,
    }
}

#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
pub struct Power {
    pub battery: Option<f64>,
    pub charging: bool,
}

pub fn power_now() -> Power {
    let (battery, charging) = power();
    Power { battery, charging }
}

#[tauri::command]
pub fn get_power() -> Power {
    power_now()
}

/// True only at the moment the charger is plugged in.
pub fn charger_connected(prev_ac: bool, now_ac: bool) -> bool {
    !prev_ac && now_ac
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn charger_connected_only_on_plug_in() {
        assert!(charger_connected(false, true));
        assert!(!charger_connected(true, true));
        assert!(!charger_connected(true, false));
        assert!(!charger_connected(false, false));
    }

    #[test]
    fn cpu_is_busy_share_of_elapsed_time() {
        let prev = CpuTimes {
            idle: 100,
            kernel: 200,
            user: 100,
        };
        let now = CpuTimes {
            idle: 150,
            kernel: 300,
            user: 200,
        };
        assert_eq!(cpu_percent(prev, now), 75.0);
    }

    #[test]
    fn cpu_with_no_elapsed_time_is_zero() {
        let t = CpuTimes {
            idle: 1,
            kernel: 2,
            user: 3,
        };
        assert_eq!(cpu_percent(t, t), 0.0);
    }

    #[test]
    fn net_rate_is_bytes_per_second() {
        assert_eq!(net_rate(1_000, 3_000, Duration::from_secs(2)), 1000.0);
    }

    #[test]
    fn a_counter_reset_reads_as_zero() {
        assert_eq!(net_rate(5_000, 100, Duration::from_secs(2)), 0.0);
        assert_eq!(net_rate(0, 100, Duration::ZERO), 0.0);
    }

    #[test]
    fn live_reads_are_sane() {
        let r = ram_percent();
        assert!(r > 0.0 && r <= 100.0, "ram {r}");
        let a = cpu_times();
        std::thread::sleep(Duration::from_millis(100));
        let p = cpu_percent(a, cpu_times());
        assert!((0.0..=100.0).contains(&p), "cpu {p}");
        assert!(net_bytes() > 0, "a connected laptop has moved some bytes");
        let (battery, _) = power();
        assert!(battery.is_none_or(|b| (0.0..=100.0).contains(&b)));
    }
}

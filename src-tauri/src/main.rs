// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use stip_ple_lib::taskbar::{TaskbarApi, Win32Taskbar, wants_restore};

fn main() {
    // `stip-ple --restore-taskbar` brings the Windows taskbar back if the bar was killed
    if wants_restore(&std::env::args().collect::<Vec<_>>()) {
        Win32Taskbar.set_visible(true);
        return;
    }
    if stip_ple_lib::guard::ran(&std::env::args().collect::<Vec<_>>()) {
        return;
    }
    stip_ple_lib::run()
}

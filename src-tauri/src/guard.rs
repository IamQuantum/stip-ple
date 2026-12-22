//! Brings the Windows taskbar back when stip·ple was ended by force: a second, tiny process
//! waits for the app to go. It has no window and does nothing until then.

use crate::{instance, taskbar};
use std::os::windows::process::CommandExt;
use std::process::Command;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
};

const ARG: &str = "--guard";

/// The process to wait for, the taskbar's state from before it was hidden, and whether this
/// copy is the one that stays.
fn read(args: &[String]) -> Option<(u32, isize, bool)> {
    let at = args.iter().position(|a| a == ARG)?;
    let pid = args.get(at + 1)?.parse().ok()?;
    let state = args.get(at + 2)?.parse().ok()?;
    Some((pid, state, args.get(at + 3).is_some_and(|a| a == "stay")))
}

fn spawn(pid: u32, state: isize, stay: bool) {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let mut c = Command::new(exe);
    c.args([ARG, &pid.to_string(), &state.to_string()]);
    if stay {
        c.arg("stay");
    }
    let _ = c.creation_flags(CREATE_NO_WINDOW.0).spawn();
}

/// Call once the taskbar is hidden.
pub fn start() {
    spawn(std::process::id(), taskbar::previous_state(), false);
}

/// Whether the program was started as the guard; true once that work is done.
pub fn ran(args: &[String]) -> bool {
    let Some((pid, state, stay)) = read(args) else {
        return args.iter().any(|a| a == ARG);
    };
    if !stay {
        // started again by a process that ends at once: ending the app's whole tree misses it
        spawn(pid, state, true);
        return true;
    }
    unsafe {
        // gone already: no waiting
        if let Ok(app) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            WaitForSingleObject(app, INFINITE);
            let _ = CloseHandle(app);
        }
    }
    // after a normal quit the taskbar is back; a newer copy has a guard of its own
    if !taskbar::is_shown() && instance::free() {
        taskbar::bring_back(state);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_its_own_arguments() {
        let r = |a: &[&str]| read(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(r(&["x", "--guard", "12", "2"]), Some((12, 2, false)));
        assert_eq!(
            r(&["x", "--guard", "12", "-1", "stay"]),
            Some((12, -1, true))
        );
        for bad in [
            &["x"][..],
            &["x", "--guard"],
            &["x", "--guard", "a", "1"],
            &["x", "--guard", "1"],
        ] {
            assert_eq!(r(bad), None);
        }
        // damaged arguments must not start a second bar
        assert!(ran(&["x".into(), "--guard".into(), "a".into()]));
        assert!(!ran(&["x".into()]));
    }
}

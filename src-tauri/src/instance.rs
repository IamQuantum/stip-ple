//! One stip·ple at a time: a second bar would lie over the first, with a player of its own.

use windows::Win32::Foundation::{WAIT_ABANDONED, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};
use windows::core::HSTRING;

/// A debug build may run beside the installed app.
const NAME: &str = if cfg!(debug_assertions) {
    "Local\\stip-ple-dev"
} else {
    "Local\\stip-ple"
};

/// Long enough for a copy that is just quitting.
const WAIT_MS: u32 = 3000;

/// Whether no other copy runs. Held by the calling thread until it ends.
fn claim(name: &str, wait_ms: u32) -> bool {
    // never closed: Windows lets go of it with the app, after a crash too
    let Ok(mutex) = (unsafe { CreateMutexW(None, false, &HSTRING::from(name)) }) else {
        return true;
    };
    let got = unsafe { WaitForSingleObject(mutex, wait_ms) };
    got == WAIT_OBJECT_0 || got == WAIT_ABANDONED
}

/// Whether no copy of the app runs now.
pub fn free() -> bool {
    claim(NAME, 0)
}

pub fn only_one() -> bool {
    claim(NAME, WAIT_MS)
}

#[cfg(test)]
mod tests {
    use super::claim;
    use std::sync::mpsc::channel;
    use std::thread;

    #[test]
    fn a_second_copy_gives_up_and_one_after_a_quit_starts() {
        const NAME: &str = "Local\\stip-ple-test";
        let (quit, wait) = channel::<()>();
        let (tell, told) = channel();
        let first = thread::spawn(move || {
            tell.send(claim(NAME, 0)).unwrap();
            let _ = wait.recv();
        });
        assert!(told.recv().unwrap());
        assert!(!thread::spawn(|| claim(NAME, 50)).join().unwrap());
        // it quits while the next one is already waiting
        let next = thread::spawn(|| claim(NAME, 2000));
        quit.send(()).unwrap();
        first.join().unwrap();
        assert!(next.join().unwrap());
    }
}

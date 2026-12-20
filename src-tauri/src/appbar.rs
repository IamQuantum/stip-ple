//! Registers the bar as a top-edge Windows app bar, so maximised windows start below it.

use crate::geometry::Rect;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Shell::{
    ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, APPBARDATA, SHAppBarMessage,
};
use windows::Win32::UI::WindowsAndMessaging::WM_APP;

/// The message Windows sends the bar about other apps (ABN_FULLSCREENAPP), handled in lib.rs.
pub const APPBAR_CALLBACK: u32 = WM_APP + 1;

fn data(hwnd: HWND) -> APPBARDATA {
    APPBARDATA {
        cbSize: std::mem::size_of::<APPBARDATA>() as u32,
        hWnd: hwnd,
        uEdge: ABE_TOP,
        uCallbackMessage: APPBAR_CALLBACK,
        ..Default::default()
    }
}

/// ABM_NEW (a no-op if already registered), then ABM_QUERYPOS / ABM_SETPOS on the top edge.
/// Returns the rect Windows granted, which can sit lower if another top app bar exists.
pub fn register(hwnd: HWND, rect: Rect) -> windows::core::Result<Rect> {
    let height = rect.height();
    let mut abd = data(hwnd);
    unsafe {
        // FALSE here only means "already registered", which is fine on re-placement
        SHAppBarMessage(ABM_NEW, &mut abd);
        abd.rc = RECT {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        };
        SHAppBarMessage(ABM_QUERYPOS, &mut abd);
        abd.rc.bottom = abd.rc.top + height;
        SHAppBarMessage(ABM_SETPOS, &mut abd);
    }
    Ok(Rect {
        left: abd.rc.left,
        top: abd.rc.top,
        right: abd.rc.right,
        bottom: abd.rc.top + height,
    })
}

pub fn unregister(hwnd: HWND) {
    let mut abd = data(hwnd);
    unsafe {
        SHAppBarMessage(ABM_REMOVE, &mut abd);
    }
}

/// The bar steps aside only for a fullscreen app on its own (primary) monitor.
pub fn should_hide(fullscreen: bool, on_primary: bool) -> bool {
    fullscreen && on_primary
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_only_for_fullscreen_on_the_primary_monitor() {
        assert!(should_hide(true, true));
        assert!(!should_hide(true, false));
        assert!(!should_hide(false, true));
        assert!(!should_hide(false, false));
    }
}

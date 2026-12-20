//! Registers the bar as a top-edge Windows app bar, so maximised windows start below it.

use crate::geometry::Rect;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Shell::{
    ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, APPBARDATA, SHAppBarMessage,
};

fn data(hwnd: HWND) -> APPBARDATA {
    APPBARDATA {
        cbSize: std::mem::size_of::<APPBARDATA>() as u32,
        hWnd: hwnd,
        uEdge: ABE_TOP,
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

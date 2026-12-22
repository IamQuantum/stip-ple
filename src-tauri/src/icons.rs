//! Each window's own icon (as a PNG data URL) and its app's name, cached per executable.

use base64::Engine;
use std::collections::HashMap;
use std::sync::Mutex;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GetDIBits, GetObjectW, HGDIOBJ, RGBQUAD,
};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GCLP_HICON, GCLP_HICONSM, GetClassLongPtrW, GetIconInfo, GetWindowThreadProcessId, HICON,
    ICONINFO, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_GETICON,
};
use windows::core::{HSTRING, PWSTR};

const ICON_BIG: usize = 1;
const ICON_SMALL2: usize = 2;
/// A hung app answers nothing: never wait longer than this for its icon.
const ICON_TIMEOUT_MS: u32 = 50;

static NAMES: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
static ICONS: Mutex<Option<HashMap<String, Option<String>>>> = Mutex::new(None);

/// The app's name: its FileDescription, else the executable's file name without `.exe`.
pub fn app_name(description: Option<&str>, exe_path: &str) -> String {
    match description.map(str::trim) {
        Some(d) if !d.is_empty() => d.to_string(),
        _ => {
            let file = exe_path.rsplit(['\\', '/']).next().unwrap_or(exe_path);
            file.strip_suffix(".exe")
                .or_else(|| file.strip_suffix(".EXE"))
                .unwrap_or(file)
                .to_string()
        }
    }
}

/// 32-bit BGRA icon pixels (top-down) to RGBA. Old icons carry no alpha: then the
/// 1-bit AND mask (rows padded to 32 bits, 1 = transparent) decides.
pub fn icon_rgba(bgra: &[u8], and_mask: Option<&[u8]>, width: u32, height: u32) -> Vec<u8> {
    debug_assert_eq!(bgra.len(), (width * height * 4) as usize);
    let has_alpha = bgra.as_chunks::<4>().0.iter().any(|p| p[3] != 0);
    let stride = width.div_ceil(32) as usize * 4;
    let mut out = Vec::with_capacity(bgra.len());
    for (i, p) in bgra.as_chunks::<4>().0.iter().enumerate() {
        let a = if has_alpha {
            p[3]
        } else {
            let (x, y) = (i % width as usize, i / width as usize);
            let transparent = and_mask
                .and_then(|m| m.get(y * stride + x / 8))
                .is_some_and(|b| b & (0x80 >> (x % 8)) != 0);
            if transparent { 0 } else { 255 }
        };
        out.extend_from_slice(&[p[2], p[1], p[0], a]);
    }
    out
}

/// For icons that are a solid tile (Terminal, Claude), drops the tile's colour so the
/// symbol drawn on it becomes the stencil. Mostly-transparent icons are left alone.
pub fn stencil(rgba: &mut [u8], width: u32, height: u32) {
    let total = (width * height) as usize;
    let px = rgba.as_chunks_mut::<4>().0;
    let opaque = px.iter().filter(|p| p[3] > 128).count();
    // a tile covers most of its canvas (Terminal 75%, Claude 95%); icons with their own
    // outline cover less (Files 55%, VS Code 56%) and read better as a plain silhouette
    if total == 0 || opaque * 5 < total * 3 {
        return;
    }
    // the tile colour: the most common colour (16 levels a channel) among opaque pixels
    let mut counts = HashMap::new();
    for p in px.iter().filter(|p| p[3] > 128) {
        *counts
            .entry((p[0] >> 4, p[1] >> 4, p[2] >> 4))
            .or_insert(0usize) += 1;
    }
    let Some((&bucket, _)) = counts.iter().max_by_key(|(_, n)| **n) else {
        return;
    };
    let bg = px
        .iter()
        .find(|p| p[3] > 128 && (p[0] >> 4, p[1] >> 4, p[2] >> 4) == bucket)
        .copied()
        .unwrap_or_default();
    let original = px.to_vec();
    for p in px.iter_mut() {
        let diff = (0..3).map(|c| p[c].abs_diff(bg[c])).max().unwrap_or(0) as u32;
        // near the tile colour → gone; clearly different → kept; a soft edge between
        let keep = diff.saturating_sub(40).min(80) * 255 / 80;
        p[3] = (p[3] as u32 * keep / 255) as u8;
    }
    // nothing but the tile: keep the tile rather than an empty icon
    if px.iter().filter(|p| p[3] > 128).count() * 20 < total {
        px.copy_from_slice(&original);
    }
}

fn exe_path(h: HWND) -> Option<String> {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    process_path(pid)
}

pub(crate) fn process_path(pid: u32) -> Option<String> {
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
    };
    unsafe {
        let _ = CloseHandle(process);
    }
    ok.ok()?;
    Some(String::from_utf16_lossy(&buf[..len as usize]))
}

fn description(path: &str) -> Option<String> {
    let file = HSTRING::from(path);
    unsafe {
        let size = GetFileVersionInfoSizeW(&file, None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(&file, None, size, data.as_mut_ptr().cast()).ok()?;
        let (mut ptr, mut len) = (std::ptr::null_mut(), 0u32);
        if !VerQueryValueW(
            data.as_ptr().cast(),
            &HSTRING::from("\\VarFileInfo\\Translation"),
            &mut ptr,
            &mut len,
        )
        .as_bool()
            || len < 4
        {
            return None;
        }
        let pair = std::slice::from_raw_parts(ptr as *const u16, 2);
        let key = HSTRING::from(format!(
            "\\StringFileInfo\\{:04x}{:04x}\\FileDescription",
            pair[0], pair[1]
        ));
        if !VerQueryValueW(data.as_ptr().cast(), &key, &mut ptr, &mut len).as_bool() || len == 0 {
            return None;
        }
        let text = std::slice::from_raw_parts(ptr as *const u16, len as usize);
        Some(
            String::from_utf16_lossy(text)
                .trim_end_matches('\0')
                .to_string(),
        )
    }
}

/// The app's name for a window, cached per executable.
pub fn app_for(h: HWND) -> String {
    let Some(path) = exe_path(h) else {
        return String::new();
    };
    let mut names = NAMES.lock().unwrap();
    names
        .get_or_insert_with(HashMap::new)
        .entry(path.clone())
        .or_insert_with(|| app_name(description(&path).as_deref(), &path))
        .clone()
}

fn window_hicon(h: HWND) -> Option<HICON> {
    for kind in [ICON_BIG, ICON_SMALL2] {
        let mut result = 0usize;
        unsafe {
            SendMessageTimeoutW(
                h,
                WM_GETICON,
                WPARAM(kind),
                LPARAM(0),
                SMTO_ABORTIFHUNG,
                ICON_TIMEOUT_MS,
                Some(&mut result),
            );
        }
        if result != 0 {
            return Some(HICON(result as _));
        }
    }
    [GCLP_HICON, GCLP_HICONSM]
        .into_iter()
        .map(|i| unsafe { GetClassLongPtrW(h, i) })
        .find(|&v| v != 0)
        .map(|v| HICON(v as _))
}

#[repr(C)]
struct MaskInfo {
    header: BITMAPINFOHEADER,
    colors: [RGBQUAD; 2],
}

fn header(width: i32, height: i32, bits: u16) -> BITMAPINFOHEADER {
    BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: width,
        biHeight: -height, // top-down rows
        biPlanes: 1,
        biBitCount: bits,
        biCompression: BI_RGB.0,
        ..Default::default()
    }
}

fn png_url(icon: HICON) -> Option<String> {
    png_url_with(icon, true)
}

/// The icon in its own colours (tray icons: a VPN's colour is its state).
pub fn png_url_colour(icon: HICON) -> Option<String> {
    png_url_with(icon, false)
}

fn png_url_with(icon: HICON, one_colour: bool) -> Option<String> {
    let mut info = ICONINFO::default();
    unsafe { GetIconInfo(icon, &mut info) }.ok()?;
    let (color, mask) = (info.hbmColor, info.hbmMask);
    let result = (|| {
        if color.is_invalid() {
            return None; // monochrome icon: nothing worth drawing
        }
        let mut bm = BITMAP::default();
        if unsafe {
            GetObjectW(
                HGDIOBJ(color.0),
                std::mem::size_of::<BITMAP>() as i32,
                Some((&mut bm as *mut BITMAP).cast()),
            )
        } == 0
        {
            return None;
        }
        let (w, h) = (bm.bmWidth, bm.bmHeight);
        let dc = unsafe { CreateCompatibleDC(None) };
        let mut bgra = vec![0u8; (w * h * 4) as usize];
        let mut bmi = BITMAPINFO {
            bmiHeader: header(w, h, 32),
            ..Default::default()
        };
        let rows = unsafe {
            GetDIBits(
                dc,
                color,
                0,
                h as u32,
                Some(bgra.as_mut_ptr().cast()),
                &mut bmi,
                DIB_RGB_COLORS,
            )
        };
        let stride = (w as u32).div_ceil(32) as usize * 4;
        let mut and = vec![0u8; stride * h as usize];
        let mut mi = MaskInfo {
            header: header(w, h, 1),
            colors: [RGBQUAD::default(); 2],
        };
        let mask_rows = unsafe {
            GetDIBits(
                dc,
                mask,
                0,
                h as u32,
                Some(and.as_mut_ptr().cast()),
                (&mut mi as *mut MaskInfo).cast(),
                DIB_RGB_COLORS,
            )
        };
        unsafe {
            let _ = DeleteDC(dc);
        }
        if rows == 0 {
            return None;
        }
        let mut rgba = icon_rgba(
            &bgra,
            (mask_rows != 0).then_some(&and[..]),
            w as u32,
            h as u32,
        );
        if one_colour {
            stencil(&mut rgba, w as u32, h as u32);
        }
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, w as u32, h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().ok()?.write_image_data(&rgba).ok()?;
        Some(format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(out)
        ))
    })();
    for b in [color, mask] {
        if !b.is_invalid() {
            unsafe {
                let _ = DeleteObject(HGDIOBJ(b.0));
            }
        }
    }
    result
}

/// The window's icon as a PNG data URL, cached per executable; None when it has none.
#[tauri::command]
pub fn window_icon(id: isize) -> Option<String> {
    let h = HWND(id as _);
    let key = exe_path(h).unwrap_or_else(|| format!("hwnd:{id}"));
    if let Some(hit) = ICONS
        .lock()
        .unwrap()
        .get_or_insert_with(HashMap::new)
        .get(&key)
    {
        return hit.clone();
    }
    let url = window_hicon(h).and_then(png_url);
    ICONS
        .lock()
        .unwrap()
        .get_or_insert_with(HashMap::new)
        .insert(key, url.clone());
    url
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_name_prefers_the_description() {
        assert_eq!(
            app_name(Some("Visual Studio Code"), r"C:\x\Code.exe"),
            "Visual Studio Code"
        );
        assert_eq!(
            app_name(None, r"C:\x\WindowsTerminal.exe"),
            "WindowsTerminal"
        );
        assert_eq!(app_name(Some("  "), r"C:\x\foo.exe"), "foo");
    }

    #[test]
    fn icon_pixels_keep_their_alpha() {
        let out = icon_rgba(&[1, 2, 3, 200, 4, 5, 6, 0], None, 2, 1);
        assert_eq!(out, vec![3, 2, 1, 200, 6, 5, 4, 0]);
    }

    #[test]
    fn live_icon_for_a_real_window() {
        let wins = crate::window_list::list_windows();
        if wins.is_empty() {
            return;
        }
        let urls: Vec<_> = wins.iter().filter_map(|w| window_icon(w.id)).collect();
        assert!(
            urls.iter().any(|u| u.starts_with("data:image/png;base64,")),
            "no icon for any of {} windows",
            wins.len()
        );
        assert!(wins.iter().any(|w| !w.app.is_empty()));
    }

    fn tile(w: u32, h: u32, symbol: impl Fn(u32, u32) -> bool) -> Vec<u8> {
        (0..w * h)
            .flat_map(|i| {
                if symbol(i % w, i / w) {
                    [255, 255, 255, 255]
                } else {
                    [200, 40, 30, 255]
                }
            })
            .collect()
    }

    #[test]
    fn a_solid_tile_keeps_only_its_symbol() {
        let mut px = tile(8, 8, |x, y| (3..5).contains(&x) && (3..5).contains(&y));
        stencil(&mut px, 8, 8);
        assert_eq!(px[3], 0, "tile corner is cut away");
        assert_eq!(px[(3 * 8 + 3) * 4 + 3], 255, "symbol stays");
    }

    #[test]
    fn an_icon_with_its_own_shape_is_left_alone() {
        // a filled 2×2 block in an otherwise transparent 8×8 icon
        let mut px: Vec<u8> = (0..64u32)
            .flat_map(|i| {
                if (3..5).contains(&(i % 8)) && (3..5).contains(&(i / 8)) {
                    [200, 40, 30, 255]
                } else {
                    [0, 0, 0, 0]
                }
            })
            .collect();
        let before = px.clone();
        stencil(&mut px, 8, 8);
        assert_eq!(px, before);
    }

    #[test]
    fn a_shape_covering_just_over_half_is_left_alone() {
        // like the Files folder: 55% of a 20×20 canvas, two-toned
        let mut px: Vec<u8> = (0..400u32)
            .flat_map(|i| match (i % 20, i / 20) {
                (_, y) if y < 9 => [0, 0, 0, 0],
                (x, _) if x < 10 => [240, 200, 60, 255],
                _ => [200, 150, 40, 255],
            })
            .collect();
        let before = px.clone();
        stencil(&mut px, 20, 20);
        assert_eq!(px, before);
    }

    #[test]
    fn a_plain_tile_with_no_symbol_stays_a_tile() {
        let mut px = tile(8, 8, |_, _| false);
        stencil(&mut px, 8, 8);
        assert!(px.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
    }

    #[test]
    fn icons_without_alpha_use_the_mask() {
        let mask = [0b0100_0000, 0, 0, 0];
        let out = icon_rgba(&[1, 2, 3, 0, 4, 5, 6, 0], Some(&mask), 2, 1);
        assert_eq!(out, vec![3, 2, 1, 255, 6, 5, 4, 0]);
    }
}

//! Pictures and files on their way between the phone and Windows' clipboard. What is on the
//! clipboard is read only when the person asks for it to be sent.

use crate::clipboard::press;
use crate::{icons, window_list};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};
use windows::ApplicationModel::DataTransfer::{Clipboard, DataPackage};
use windows::Graphics::Imaging::{BitmapDecoder, BitmapEncoder};
use windows::Storage::Streams::{
    DataReader, DataWriter, InMemoryRandomAccessStream, RandomAccessStreamReference,
};
use windows::Storage::{IStorageItem, StorageFile};
use windows::Win32::Foundation::HGLOBAL;
use windows::Win32::System::DataExchange::{
    CloseClipboard, GetClipboardData, GetClipboardOwner, GetClipboardSequenceNumber,
    IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW,
};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_LWIN, VK_S, VK_SHIFT};
use windows::Win32::UI::Shell::{
    DragQueryFileW, HDROP, ILCreateFromPathW, ILFree, SHOpenFolderAndSelectItems, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow, SW_SHOWNORMAL};
use windows::core::{HSTRING, Interface, Result, w};

/// How long the area picker may stay open.
const PICKING: Duration = Duration::from_secs(60);
/// The phone fetches a file after it was offered, so pictures made for it stay a while.
const KEEP: Duration = Duration::from_secs(60 * 60);

/// Puts a file on the clipboard; a picture can also be pasted as a picture.
pub fn copy(path: &Path, picture: bool) -> Result<()> {
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path))?.join()?;
    let data = DataPackage::new()?;
    if picture {
        // a file that only calls itself a picture ends here
        BitmapDecoder::CreateAsync(&file.OpenReadAsync()?.join()?)?.join()?;
        data.SetBitmap(&RandomAccessStreamReference::CreateFromFile(&file)?)?;
    }
    let items: Vec<Option<IStorageItem>> = vec![Some(file.cast()?)];
    data.SetStorageItemsReadOnly(&windows_collections::IIterable::from(items))?;
    Clipboard::SetContent(&data)?;
    // or it is gone with this thread
    Clipboard::Flush()
}

pub fn copy_text(text: &str) -> Result<()> {
    let data = DataPackage::new()?;
    data.SetText(&HSTRING::from(text))?;
    Clipboard::SetContent(&data)?;
    Clipboard::Flush()
}

/// Whether KDE Connect was the last to copy something here: then it came from the phone.
pub fn from_phone() -> bool {
    let owner = unsafe { GetClipboardOwner() }.ok();
    let exe = owner.and_then(|h| icons::process_path(window_list::pid_of(h)));
    exe.is_some_and(|e| is_kde_connect(&e))
}

fn is_kde_connect(exe: &str) -> bool {
    exe.to_lowercase().ends_with("\\kdeconnectd.exe")
}

/// The text on the clipboard; None when there is none, or it asks not to be shown.
pub fn text() -> Option<String> {
    unsafe {
        let _opened = opened()?;
        let hidden = RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"));
        if IsClipboardFormatAvailable(hidden).is_ok() {
            return None;
        }
        let memory = HGLOBAL(GetClipboardData(TEXT).ok()?.0);
        let start = GlobalLock(memory) as *const u16;
        if start.is_null() {
            return None;
        }
        let all = std::slice::from_raw_parts(start, GlobalSize(memory) / 2);
        let end = all.iter().position(|&c| c == 0).unwrap_or(all.len());
        let text = String::from_utf16_lossy(&all[..end]);
        let _ = GlobalUnlock(memory);
        Some(text)
    }
}

/// Opens the file, or its folder with the file marked.
pub fn show(path: &Path, folder: bool) -> bool {
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        if folder {
            let id = ILCreateFromPathW(&HSTRING::from(path));
            let done = !id.is_null() && SHOpenFolderAndSelectItems(id, None, 0).is_ok();
            ILFree(Some(id));
            return done;
        }
        let r = ShellExecuteW(None, None, &HSTRING::from(path), None, None, SW_SHOWNORMAL);
        r.0 as isize > 32 // Windows' own rule: 32 and below are errors
    }
}

/// What the clipboard has for the phone.
pub enum Held {
    Files(Vec<PathBuf>),
    /// KDE Connect sends text itself.
    Text,
    Nothing,
}

/// Windows' numbers for the kinds of content.
const DIB: u32 = 8;
const TEXT: u32 = 13;
const FILES: u32 = 15;

struct Opened;
impl Drop for Opened {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

fn opened() -> Option<Opened> {
    // another program can have it open for a moment
    (0..10).find_map(|_| {
        unsafe { OpenClipboard(None) }
            .inspect_err(|_| std::thread::sleep(Duration::from_millis(50)))
            .ok()
            .map(|_| Opened)
    })
}

/// None when Windows or the program that copied doesn't give it. Windows' newer way to read
/// (`Clipboard::GetContent`) works only on a thread with a window in front.
pub fn held() -> Option<Held> {
    let dib = unsafe {
        let _opened = opened()?;
        let has = |kind| IsClipboardFormatAvailable(kind).is_ok();
        if has(FILES) {
            let drop = HDROP(GetClipboardData(FILES).ok()?.0);
            let files = (0..DragQueryFileW(drop, u32::MAX, None))
                .map(|i| {
                    let mut name = vec![0; DragQueryFileW(drop, i, None) as usize + 1];
                    let len = DragQueryFileW(drop, i, Some(&mut name)) as usize;
                    PathBuf::from(String::from_utf16_lossy(&name[..len]))
                })
                .filter(|f| f.is_file())
                .collect::<Vec<_>>();
            return Some(if files.is_empty() {
                Held::Nothing
            } else {
                Held::Files(files)
            });
        }
        if !has(DIB) {
            return Some(if has(TEXT) { Held::Text } else { Held::Nothing });
        }
        let memory = HGLOBAL(GetClipboardData(DIB).ok()?.0);
        let start = GlobalLock(memory) as *const u8;
        if start.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(start, GlobalSize(memory)).to_vec();
        let _ = GlobalUnlock(memory);
        bytes
    };
    let png = png(&bmp(&dib)?).ok()?;
    Some(Held::Files(vec![keep(&png).ok()?]))
}

/// The clipboard's picture as a BMP file: the same bytes after a file header.
fn bmp(dib: &[u8]) -> Option<Vec<u8>> {
    let number = |at: usize| Some(u32::from_le_bytes(dib.get(at..at + 4)?.try_into().ok()?));
    let (header, bits, packing, colours) =
        (number(0)?, number(12)? >> 16, number(16)?, number(32)?);
    let masks = if header == 40 && packing == 3 { 12 } else { 0 };
    let colours = if colours == 0 && bits <= 8 {
        1 << bits
    } else {
        colours
    };
    let pixels = 14
        + header
            .checked_add(masks)?
            .checked_add(colours.checked_mul(4)?)?;
    let size = 14 + dib.len() as u32;
    let head = [
        &b"BM"[..],
        &size.to_le_bytes(),
        &[0; 4],
        &pixels.to_le_bytes(),
    ];
    (pixels < size).then(|| [&head.concat(), dib].concat())
}

fn png(picture: &[u8]) -> Result<Vec<u8>> {
    let from = InMemoryRandomAccessStream::new()?;
    let writer = DataWriter::CreateDataWriter(&from)?;
    writer.WriteBytes(picture)?;
    writer.StoreAsync()?.join()?;
    from.Seek(0)?;
    let picture = BitmapDecoder::CreateAsync(&from)?
        .join()?
        .GetSoftwareBitmapAsync()?
        .join()?;
    let to = InMemoryRandomAccessStream::new()?;
    let encoder = BitmapEncoder::CreateAsync(BitmapEncoder::PngEncoderId()?, &to)?.join()?;
    encoder.SetSoftwareBitmap(&picture)?;
    encoder.FlushAsync()?.join()?;
    let size = to.Size()? as u32;
    let reader = DataReader::CreateDataReader(&to.GetInputStreamAt(0)?)?;
    reader.LoadAsync(size)?.join()?;
    let mut bytes = vec![0; size as usize];
    reader.ReadBytes(&mut bytes)?;
    Ok(bytes)
}

/// Saves a picture for the phone to fetch, and removes the older ones.
fn keep(png: &[u8]) -> std::io::Result<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA").unwrap_or_default();
    let dir = PathBuf::from(base).join("stip-ple").join("to-phone");
    std::fs::create_dir_all(&dir)?;
    for old in std::fs::read_dir(&dir)?.flatten() {
        let made = old.metadata().and_then(|m| m.modified());
        if made.is_ok_and(|t| is_old(t, SystemTime::now())) {
            let _ = std::fs::remove_file(old.path());
        }
    }
    let t = unsafe { GetLocalTime() };
    let name = format!(
        "Screenshot {:04}-{:02}-{:02} {:02}{:02}{:02}.png",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    );
    let to = dir.join(name);
    std::fs::write(&to, png)?;
    Ok(to)
}

fn is_old(made: SystemTime, now: SystemTime) -> bool {
    now.duration_since(made).is_ok_and(|age| age > KEEP)
}

/// Windows' own area picker is what puts screenshots on the clipboard.
fn is_picker(exe: &str) -> bool {
    let name = exe.rsplit('\\').next().unwrap_or(exe).to_lowercase();
    ["snippingtool.exe", "screenclippinghost.exe"].contains(&name.as_str())
}

/// Starts the area picker and waits for its picture; false when none came. Anything another
/// program copies meanwhile is left alone. Blocking.
pub fn snip() -> bool {
    let sequence = || unsafe { GetClipboardSequenceNumber() };
    let mut seen = sequence();
    press(&[VK_LWIN, VK_SHIFT, VK_S]);
    let start = Instant::now();
    // the only wait with a clock: it ends with the picture, or after a minute
    while start.elapsed() < PICKING {
        std::thread::sleep(Duration::from_millis(250));
        let now = sequence();
        if now == seen {
            continue;
        }
        seen = now;
        let owner = unsafe { GetClipboardOwner() }.ok();
        let exe = owner.and_then(|h| icons::process_path(window_list::pid_of(h)));
        if exe.is_some_and(|e| is_picker(&e)) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_picker_counts() {
        assert!(is_picker(
            r"C:\Program Files\WindowsApps\x\SnippingTool\SnippingTool.exe"
        ));
        assert!(is_picker("ScreenClippingHost.exe"));
        assert!(!is_picker(r"C:\SnippingTool.exe\brave.exe"));
        assert!(!is_picker(""));
    }

    #[test]
    fn only_kde_connects_service_is_the_phone() {
        assert!(is_kde_connect(
            r"C:\Program Files\WindowsApps\KDE\bin\kdeconnectd.exe"
        ));
        assert!(!is_kde_connect(r"C:\kdeconnectd.exe\brave.exe"));
        assert!(!is_kde_connect(r"C:\bin\not-kdeconnectd.exe"));
    }

    #[test]
    fn a_copied_picture_becomes_a_png() {
        // 2 x 1 pixels of 24 bits, one row padded to 8 bytes
        let mut dib = vec![40, 0, 0, 0, 2, 0, 0, 0, 1, 0, 0, 0, 1, 0, 24, 0];
        dib.extend([0; 24]);
        dib.extend([10, 20, 200, 10, 20, 200, 0, 0]);
        let file = bmp(&dib).unwrap();
        assert_eq!((&file[..2], file[10]), (&b"BM"[..], 54));
        assert!(png(&file).unwrap().starts_with(b"\x89PNG"));
        // with masks (32 bits) and with a palette (8 bits) the pixels start later
        let mut masks = [&dib[..14], &[32, 0, 3, 0, 0, 0], &[0; 200]].concat();
        assert_eq!(bmp(&masks).unwrap()[10], 66);
        masks[14] = 8;
        masks[16] = 0;
        assert!(bmp(&masks).is_none()); // too short for its 256 colours
        for cut in 0..40 {
            assert!(bmp(&dib[..cut]).is_none());
        }
    }

    #[test]
    fn pictures_for_the_phone_stay_an_hour() {
        let now = SystemTime::now();
        assert!(!is_old(now - Duration::from_secs(60), now));
        assert!(is_old(now - KEEP - Duration::from_secs(1), now));
        assert!(!is_old(now + Duration::from_secs(60), now));
    }
}

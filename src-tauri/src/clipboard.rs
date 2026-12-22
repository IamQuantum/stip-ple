//! The clipboard card: Windows' own clipboard history, read when the card appears. Nothing of
//! it is kept by stip·ple.

use crate::seek::on_shell;
use serde::Serialize;
use windows::ApplicationModel::DataTransfer::{
    Clipboard, ClipboardHistoryItem, ClipboardHistoryItemsResultStatus,
    SetHistoryItemAsContentStatus, StandardDataFormats,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_LWIN,
    VK_R, VK_S, VK_SHIFT,
};

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Clip {
    pub id: String,
    /// None: a picture.
    pub text: Option<String>,
}

/// The first 200 characters on one line.
pub(crate) fn preview(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    line.chars().take(200).collect()
}

fn history() -> windows::core::Result<Option<Vec<ClipboardHistoryItem>>> {
    if !Clipboard::IsHistoryEnabled()? {
        return Ok(None);
    }
    let found = Clipboard::GetHistoryItemsAsync()?.join()?;
    if found.Status()? != ClipboardHistoryItemsResultStatus::Success {
        return Ok(None);
    }
    Ok(Some(found.Items()?.into_iter().collect()))
}

fn read() -> windows::core::Result<Option<Vec<Clip>>> {
    let Some(items) = history()? else {
        return Ok(None);
    };
    let (text, picture) = (StandardDataFormats::Text()?, StandardDataFormats::Bitmap()?);
    let mut out = Vec::new();
    for item in items {
        let content = item.Content()?;
        let text = if content.Contains(&text)? {
            Some(preview(&content.GetTextAsync()?.join()?.to_string()))
        } else if content.Contains(&picture)? {
            None
        } else {
            continue; // files and other kinds: Windows + V shows them
        };
        out.push(Clip {
            id: item.Id()?.to_string(),
            text,
        });
    }
    Ok(Some(out))
}

fn copy(id: &str) -> windows::core::Result<bool> {
    let Some(items) = history()? else {
        return Ok(false);
    };
    for item in items {
        if item.Id()? == id {
            return Ok(Clipboard::SetHistoryItemAsContent(&item)?
                == SetHistoryItemAsContentStatus::Success);
        }
    }
    Ok(false)
}

/// None: clipboard history is off.
#[tauri::command]
pub async fn clips() -> Option<Vec<Clip>> {
    on_shell(|| read().ok().flatten()).await.flatten()
}

/// false: the item is gone.
#[tauri::command]
pub async fn clip_copy(id: String) -> bool {
    on_shell(move || copy(&id).unwrap_or(false))
        .await
        .unwrap_or(false)
}

/// The Windows page that turns clipboard history on.
#[tauri::command]
pub fn clipboard_settings() {
    crate::toggles::open_settings("ms-settings:clipboard");
}

/// Presses the keys together, as Windows' own shortcuts expect.
pub(crate) fn press(keys: &[VIRTUAL_KEY]) {
    let key = |k: VIRTUAL_KEY, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: k,
                dwFlags: if up {
                    KEYEVENTF_KEYUP
                } else {
                    Default::default()
                },
                ..Default::default()
            },
        },
    };
    let down = keys.iter().map(|&k| key(k, false));
    let all: Vec<INPUT> = down
        .chain(keys.iter().rev().map(|&k| key(k, true)))
        .collect();
    unsafe { SendInput(&all, std::mem::size_of::<INPUT>() as i32) };
}

/// Closes the Sheet and starts Snipping Tool's area picker at once: Win + Shift + S for a
/// picture, Win + Shift + R for a recording. Its links open the app window instead.
#[tauri::command]
pub fn capture(app: tauri::AppHandle, video: bool) {
    crate::sheet::hide_after_opening(&app);
    std::thread::spawn(move || {
        // Snipping Tool freezes the screen as it starts: the Sheet must be gone by then
        std::thread::sleep(std::time::Duration::from_millis(200));
        press(&[VK_LWIN, VK_SHIFT, if video { VK_R } else { VK_S }]);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previews_are_short_and_on_one_line() {
        assert_eq!(
            preview("  aws ec2\n\n  describe-vpcs\t "),
            "aws ec2 describe-vpcs"
        );
        assert_eq!(preview(&"a".repeat(300)).chars().count(), 200);
        let emoji = "😀".repeat(300);
        assert_eq!(preview(&emoji), "😀".repeat(200));
    }

    #[test]
    #[ignore = "reads this PC's clipboard history"]
    fn live_history_can_be_read() {
        crate::seek::com();
        let found = read().unwrap();
        println!("history items: {:?}", found.map(|c| c.len()));
    }

    #[test]
    #[ignore = "puts one line on this PC's clipboard, then deletes it"]
    fn live_round_trip() {
        crate::seek::com();
        let line = "stip-ple clipboard check";
        let data = windows::ApplicationModel::DataTransfer::DataPackage::new().unwrap();
        data.SetText(&windows::core::HSTRING::from(line)).unwrap();
        Clipboard::SetContent(&data).unwrap();
        Clipboard::Flush().unwrap();
        let mut ours = None;
        for _ in 0..20 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            ours = read()
                .unwrap()
                .unwrap()
                .into_iter()
                .find(|c| c.text.as_deref() == Some(line));
            if ours.is_some() {
                break;
            }
        }
        let ours = ours.expect("the line never reached the history");
        assert!(copy(&ours.id).unwrap());
        assert!(!copy("no-such-item").unwrap());
        for item in history().unwrap().unwrap() {
            if item.Id().unwrap() == ours.id.as_str() {
                assert!(Clipboard::DeleteItemFromHistory(&item).unwrap());
            }
        }
        Clipboard::Clear().unwrap();
    }

    #[test]
    #[ignore = "opens Snipping Tool's picker on this screen, then cancels it"]
    fn live_shortcuts_open_the_picker() {
        use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
        use windows::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowThreadProcessId,
        };
        let front = || {
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
            let exe = std::process::Command::new("powershell")
                .args([
                    "-NoProfile",
                    "-Command",
                    &format!("(Get-Process -Id {pid}).Name"),
                ])
                .output()
                .unwrap();
            String::from_utf8_lossy(&exe.stdout).trim().to_string()
        };
        for key in [VK_S, VK_R] {
            press(&[VK_LWIN, VK_SHIFT, key]);
            std::thread::sleep(std::time::Duration::from_millis(1500));
            let got = front();
            press(&[VK_ESCAPE]);
            std::thread::sleep(std::time::Duration::from_millis(800));
            assert_eq!(got, "SnippingTool");
        }
    }
}

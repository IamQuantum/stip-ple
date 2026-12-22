//! Tray icon messages, as `Shell_NotifyIcon` sends them in `WM_COPYDATA` (`dwData == 1`),
//! and the store of icons they describe. Handles inside are 32-bit on every Windows.

use serde::Serialize;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum TrayOp {
    Add,
    Modify,
    Delete,
    SetVersion,
    Other,
}

#[derive(Clone, PartialEq, Debug)]
pub struct TrayMsg {
    pub op: TrayOp,
    pub hwnd: u32,
    pub uid: u32,
    pub flags: u32,
    pub callback: u32,
    pub hicon: u32,
    pub tip: String,
    pub state: u32,
    pub state_mask: u32,
    pub version: u32,
    pub guid: Option<[u8; 16]>,
}

#[derive(Clone, Serialize, PartialEq, Debug)]
pub struct TrayIcon {
    pub id: String,
    pub hwnd: u32,
    pub uid: u32,
    pub callback: u32,
    pub hicon: u32,
    pub tip: String,
    pub version: u32,
    pub hidden: bool,
}

#[derive(Default)]
pub struct TrayStore {
    icons: Vec<TrayIcon>,
}

const NIF_MESSAGE: u32 = 1;
const NIF_ICON: u32 = 2;
const NIF_TIP: u32 = 4;
const NIF_STATE: u32 = 8;
const NIF_GUID: u32 = 0x20;
const NIF_SHOWTIP: u32 = 0x80;
const NIS_HIDDEN: u32 = 1;
/// Offset of `NOTIFYICONDATA` inside `SHELLTRAYDATA` (after signature and message).
const NID: usize = 8;

pub fn parse(bytes: &[u8]) -> Option<TrayMsg> {
    let at = |off: usize| -> Option<u32> {
        Some(u32::from_le_bytes(
            bytes.get(off..off + 4)?.try_into().ok()?,
        ))
    };
    let op = match at(4)? {
        0 => TrayOp::Add,
        1 => TrayOp::Modify,
        2 => TrayOp::Delete,
        4 => TrayOp::SetVersion,
        _ => TrayOp::Other,
    };
    let cb = at(NID)? as usize;
    // a field counts only if both the app's struct size and the payload cover it
    let field = |off: usize| if off + 4 <= cb { at(NID + off) } else { None };
    let flags = field(12)?;
    let tip_units = if cb <= 152 { 64 } else { 128 };
    let tip_bytes =
        bytes.get(NID + 24..(NID + 24 + tip_units * 2).min(NID + cb).min(bytes.len()))?;
    let units: Vec<u16> = tip_bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&c| u16::from_le_bytes(c))
        .take_while(|&u| u != 0)
        .collect();
    let guid = (flags & NIF_GUID != 0 && cb >= 952)
        .then(|| bytes.get(NID + 936..NID + 952)?.try_into().ok())
        .flatten();
    Some(TrayMsg {
        op,
        hwnd: field(4)?,
        uid: field(8)?,
        flags,
        callback: field(16).unwrap_or(0),
        hicon: field(20).unwrap_or(0),
        tip: String::from_utf16_lossy(&units),
        state: field(280).unwrap_or(0),
        state_mask: field(284).unwrap_or(0),
        version: field(800).unwrap_or(0),
        guid,
    })
}

fn key(m: &TrayMsg) -> String {
    match m.guid {
        Some(g) => format!(
            "g:{}",
            g.iter().map(|b| format!("{b:02x}")).collect::<String>()
        ),
        None => format!("{}:{}", m.hwnd, m.uid),
    }
}

impl TrayStore {
    fn find(&self, m: &TrayMsg) -> Option<usize> {
        let id = key(m);
        self.icons.iter().position(|i| i.id == id).or_else(|| {
            self.icons
                .iter()
                .position(|i| i.hwnd == m.hwnd && i.uid == m.uid)
        })
    }

    /// True when the visible list changed.
    pub fn apply(&mut self, m: &TrayMsg) -> bool {
        let found = self.find(m);
        match m.op {
            TrayOp::Delete => found.map(|i| !self.icons.remove(i).hidden).unwrap_or(false),
            TrayOp::SetVersion => {
                if let (Some(i), 1..=4) = (found, m.version) {
                    self.icons[i].version = m.version;
                }
                false
            }
            TrayOp::Add | TrayOp::Modify => {
                let i = found.unwrap_or_else(|| {
                    self.icons.push(TrayIcon {
                        id: key(m),
                        hwnd: m.hwnd,
                        uid: m.uid,
                        callback: 0,
                        hicon: 0,
                        tip: String::new(),
                        version: 0,
                        hidden: false,
                    });
                    self.icons.len() - 1
                });
                let icon = &mut self.icons[i];
                let before = icon.clone();
                // an app known by its GUID comes back with another window after a restart
                if m.hwnd != 0 && icon.hwnd != m.hwnd {
                    (icon.hwnd, icon.uid) = (m.hwnd, m.uid);
                }
                // Add replaces the icon; Modify touches only what its flags name
                if m.op == TrayOp::Add || m.flags & NIF_MESSAGE != 0 {
                    icon.callback = m.callback;
                }
                if m.op == TrayOp::Add || m.flags & NIF_ICON != 0 {
                    icon.hicon = m.hicon;
                }
                if m.op == TrayOp::Add || m.flags & NIF_TIP != 0 {
                    icon.tip = m.tip.clone();
                }
                // apps re-adding after TaskbarCreated skip NIM_SETVERSION; NIF_SHOWTIP exists
                // only in version 4, and such apps usually leave uVersion at 4 in the struct
                if icon.version == 0 && (m.flags & NIF_SHOWTIP != 0 || m.version == 4) {
                    icon.version = 4;
                }
                if m.flags & NIF_STATE != 0 && m.state_mask & NIS_HIDDEN != 0 {
                    icon.hidden = m.state & NIS_HIDDEN != 0;
                }
                found.is_none() || *icon != before
            }
            TrayOp::Other => false,
        }
    }

    pub fn list(&self) -> Vec<TrayIcon> {
        self.icons.iter().filter(|i| !i.hidden).cloned().collect()
    }

    #[cfg(test)]
    pub fn all(&self) -> &[TrayIcon] {
        &self.icons
    }

    pub fn get(&self, id: &str) -> Option<&TrayIcon> {
        self.icons.iter().find(|i| i.id == id)
    }

    /// Drops icons whose window is gone (the app died without removing them).
    pub fn prune(&mut self, alive: impl Fn(u32) -> bool) -> bool {
        let n = self.icons.len();
        self.icons.retain(|i| alive(i.hwnd));
        self.icons.len() != n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(b: &mut [u8], at: usize, v: u32) {
        b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }

    /// A `SHELLTRAYDATA` for hWnd 0x1234, uID 7, callback 0x8001, hIcon 0x55.
    fn payload(msg: u32, cb_size: u32, flags: u32, tip: &str) -> Vec<u8> {
        let mut b = vec![0u8; 8 + 956];
        put(&mut b, 0, 0x34753423);
        put(&mut b, 4, msg);
        let n = 8;
        put(&mut b, n, cb_size);
        put(&mut b, n + 4, 0x1234);
        put(&mut b, n + 8, 7);
        put(&mut b, n + 12, flags);
        put(&mut b, n + 16, 0x8001);
        put(&mut b, n + 20, 0x55);
        for (i, u) in tip.encode_utf16().enumerate() {
            b[n + 24 + i * 2..n + 26 + i * 2].copy_from_slice(&u.to_le_bytes());
        }
        b
    }

    fn store_with(msgs: &[Vec<u8>]) -> TrayStore {
        let mut s = TrayStore::default();
        for m in msgs {
            s.apply(&parse(m).unwrap());
        }
        s
    }

    #[test]
    fn parses_add_with_tip() {
        let m = parse(&payload(0, 956, 1 | 2 | 4, "VPN: connected")).unwrap();
        assert_eq!(m.op, TrayOp::Add);
        assert_eq!(
            (m.hwnd, m.uid, m.callback, m.hicon),
            (0x1234, 7, 0x8001, 0x55)
        );
        assert_eq!(m.tip, "VPN: connected");
    }

    #[test]
    fn parses_v1_short_struct() {
        let tip = "x".repeat(63);
        let mut b = payload(0, 152, 1 | 2 | 4 | 0x20, &tip);
        b.truncate(8 + 152);
        let m = parse(&b).unwrap();
        assert_eq!(m.tip, tip);
        assert_eq!(m.guid, None);
    }

    #[test]
    fn too_short_is_none() {
        assert_eq!(parse(&[0u8; 12]), None);
    }

    #[test]
    fn modify_changes_only_flagged_fields() {
        let mut modify = payload(1, 956, 4, "b");
        put(&mut modify, 8 + 20, 0x99);
        let s = store_with(&[payload(0, 956, 1 | 2 | 4, "a"), modify]);
        let i = &s.list()[0];
        assert_eq!((i.tip.as_str(), i.hicon), ("b", 0x55));
    }

    #[test]
    fn delete_removes() {
        let s = store_with(&[payload(0, 956, 7, "a"), payload(2, 956, 0, "")]);
        assert!(s.list().is_empty());
    }

    #[test]
    fn guid_key_wins() {
        let mut add = payload(0, 956, 7 | 0x20, "a");
        add[8 + 936] = 0xAB;
        let s = store_with(&[add]);
        let id = &s.list()[0].id;
        assert!(id.starts_with("g:ab"), "{id}");
        assert!(s.get(id).is_some());
    }

    #[test]
    fn hidden_icons_are_not_listed() {
        let mut hide = payload(1, 956, 8, "");
        put(&mut hide, 8 + 280, 1);
        put(&mut hide, 8 + 284, 1);
        let mut s = store_with(&[payload(0, 956, 7, "a"), hide]);
        assert!(s.list().is_empty());
        let mut show = payload(1, 956, 8, "");
        put(&mut show, 8 + 284, 1);
        s.apply(&parse(&show).unwrap());
        assert_eq!(s.list().len(), 1);
    }

    #[test]
    fn set_version_is_kept() {
        let mut v = payload(4, 956, 0, "");
        put(&mut v, 8 + 800, 4);
        let s = store_with(&[payload(0, 956, 7, "a"), v]);
        assert_eq!(s.list()[0].version, 4);
    }

    #[test]
    fn showtip_or_a_kept_version_marks_version_4() {
        // apps re-adding after TaskbarCreated skip NIM_SETVERSION
        let s = store_with(&[payload(1, 956, 7 | 0x80, "a")]);
        assert_eq!(s.list()[0].version, 4);
        let mut add = payload(0, 956, 7, "b");
        put(&mut add, 4, 0);
        add[8 + 4] = 0x99; // another window
        put(&mut add, 8 + 800, 4);
        let s = store_with(&[add]);
        assert_eq!(s.list()[0].version, 4);
        let s = store_with(&[payload(0, 956, 7, "c")]);
        assert_eq!(s.list()[0].version, 0);
    }

    #[test]
    fn an_app_that_restarts_keeps_its_icon() {
        // Discord: known by its GUID, back with a new window and uID
        let add = |hwnd, uid| {
            let mut b = payload(0, 956, 7 | 0x20, "a");
            b[8 + 936] = 0xAB;
            put(&mut b, 8 + 4, hwnd);
            put(&mut b, 8 + 8, uid);
            b
        };
        let mut s = store_with(&[add(0x1234, 7), add(0x5678, 9)]);
        assert!(!s.prune(|h| h == 0x5678));
        assert_eq!((s.list()[0].hwnd, s.list()[0].uid), (0x5678, 9));
        // a change that names only the GUID leaves the window as it was
        let mut tip = payload(1, 956, 4 | 0x20, "b");
        tip[8 + 936] = 0xAB;
        put(&mut tip, 8 + 4, 0);
        put(&mut tip, 8 + 8, 0);
        s.apply(&parse(&tip).unwrap());
        assert_eq!((s.list()[0].hwnd, s.list()[0].uid), (0x5678, 9));
    }

    #[test]
    fn prune_drops_dead_windows() {
        let mut s = store_with(&[payload(0, 956, 7, "a")]);
        assert!(s.prune(|h| h != 0x1234));
        assert!(s.list().is_empty());
    }
}

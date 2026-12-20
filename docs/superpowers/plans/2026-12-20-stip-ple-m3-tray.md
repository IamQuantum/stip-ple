# stip·ple Milestone 3: Tray Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every app's tray icon (VPN included) is reachable from an arrow on the right of the bar, which opens a Background apps flyout where left click, right click (the app's own menu) and double click work as on the Windows taskbar.

**Architecture:** A hidden Rust-owned window of class `Shell_TrayWnd`, kept above Explorer's, receives the `WM_COPYDATA` messages that `Shell_NotifyIcon` sends (the method YASB uses; YASB is MIT-licensed, Copyright (c) 2024 amnweb; we reimplement it in Rust, copying no code). Every message is also forwarded to Explorer's real tray, so Explorer stays in sync and nothing is lost when stip·ple quits. Parsed icons live in a store that emits a `tray` event; a new small `tray` WebView window shows them, and clicks are posted back to each app's callback message.

**Tech Stack:** Rust `windows` 0.62 (Win32 UI/Shell), Tauri 2 windows and events, Svelte 5, Vitest.

**Spec:** `docs/superpowers/specs/2026-12-20-stip-ple-design.md` (Right zone row; anti-goal "A tray icon Aditya relies on can't be reached"). Roadmap row 3: "Every app's tray icon shows on the right of the bar, with left/right click and menus working (VPN must work)."

## Global Constraints

- About 80 MB of RAM and near-zero CPU when idle; nothing polls while nothing changes (no repeating timers).
- Primary monitor only. Windows 11 only.
- Colours only from `inks.json` through `--ink-*` CSS variables (tray icon images themselves stay in their own colours).
- Display name `stip·ple`; code `stip-ple`. No AI attribution anywhere. Aditya makes the commits.
- Ask before changing Windows settings outside the app. During hand checks never connect or disconnect the VPN or Wi-Fi (it can drop the remote session): opening the VPN's menu is the check.
- Branch `stip-ple-m3-tray`, cut from `stip-ple-bar-redesign` (this milestone uses its `Status.svelte`).

## Decisions

- **Bar shows only the arrow.** All icons live in the flyout, like Windows' "Show hidden icons", in their own colours (a VPN's colour is its state, so no one-colour stencil here).
- **Flyout is a third WebView window `tray`** (about 240 × up to 320 logical px), right-aligned under the arrow, shown with `force_foreground` and hidden on blur or Esc, copying the Sheet's pattern in `sheet.rs`.
- **Icons are keyed by `(hwnd, uID)`**, or by `guidItem` when `NIF_GUID` is set. Icons with `NIS_HIDDEN` are kept but not shown.
- **Staying first in line without a timer:** our `Shell_TrayWnd` is re-raised to topmost when it is created, on `TaskbarCreated`, and each time the flyout opens; `FindWindowW(w!("Shell_TrayWnd"), None)` must return ours. If the hand check shows Explorer taking the slot back, that is a ruling for the executor (a re-raise on `EVENT_SYSTEM_FOREGROUND`, which `window_list` already hooks), never a polling timer.
- **No DLL injection into Explorer** (YASB's hook). Icons added before stip·ple starts come back because we broadcast `TaskbarCreated` after our window exists; apps that ignore it are a known limit.
- Balloon notifications (`NIF_INFO`) are ignored in this milestone (Phone, Milestone 7, owns notifications).

## Review Focus

1. **Our own fake `Shell_TrayWnd` must never be mistaken for Explorer's.** `taskbar.rs` finds the taskbar with `FindWindowW(w!("Shell_TrayWnd"), None)` in two places, and `SHAppBarMessage` (which our bar's app-bar registration and fullscreen hiding use) sends `WM_COPYDATA` with `dwData == 0` to whichever window that returns. Expected: the taskbar still hides and comes back, the bar still reserves its space, fullscreen hiding still works. Pinned by the test `explorer_tray_is_never_ours` (Task 2) and the Task 2 hand check.
2. **The app's right-click menu must appear and take keyboard focus** (Windows only lets a process bring itself forward if the one in front allows it). Expected: right click on the VPN icon opens its menu; Esc closes it. Pinned by the Task 3 hand check, with `AllowSetForegroundWindow(owner_pid)` called before posting.
3. **Old apps that send a short `NOTIFYICONDATA`** (`cbSize` 152, 64-char tip, no GUID). Expected: their icon and tip still appear. Pinned by `parses_v1_short_struct` (Task 1).
4. **An app that crashes without `NIM_DELETE`.** Expected: its icon disappears the next time the flyout opens, not stays forever as a dead button. Pinned by `prune_drops_dead_windows` (Task 1).
5. **Explorer restarting** (it sends `TaskbarCreated`). Expected: our tray window takes the slot back and icons re-register; the taskbar stays hidden. Pinned by the Task 2 hand check (`taskkill /f /im explorer.exe` then `start explorer`, only with Aditya's OK at execution time; otherwise ledger it as not checked).

---

### Task 1: Parse tray messages and keep the icon store

**Files:**
- Create: `src-tauri/src/tray_data.rs`
- Modify: `src-tauri/src/lib.rs` (`mod tray_data;`)

**Interfaces:**
- Produces:
  - `pub enum TrayOp { Add, Modify, Delete, SetVersion, Other }`
  - `pub struct TrayMsg { pub op: TrayOp, pub hwnd: u32, pub uid: u32, pub flags: u32, pub callback: u32, pub hicon: u32, pub tip: String, pub state: u32, pub state_mask: u32, pub version: u32, pub guid: Option<[u8; 16]> }`
  - `pub fn parse(bytes: &[u8]) -> Option<TrayMsg>`: `bytes` is the whole `WM_COPYDATA` payload for `dwData == 1` (`SHELLTRAYDATA`).
  - `#[derive(Clone, Serialize)] pub struct TrayIcon { pub id: String, pub hwnd: u32, pub uid: u32, pub callback: u32, pub hicon: u32, pub tip: String, pub version: u32, pub hidden: bool }`. `id` is `"g:<32 hex>"` for a GUID key, else `"<hwnd>:<uid>"`.
  - `#[derive(Default)] pub struct TrayStore`, with `pub fn apply(&mut self, m: &TrayMsg) -> bool` (true when something visible changed), `pub fn list(&self) -> Vec<TrayIcon>` (insertion order, hidden ones excluded), `pub fn get(&self, id: &str) -> Option<&TrayIcon>`, `pub fn prune(&mut self, alive: impl Fn(u32) -> bool) -> bool`.

Layout of the payload (32-bit handles, little-endian, offsets from the start of the payload): signature `u32` at 0 (not checked), message `u32` at 4 (`NIM_ADD` 0, `NIM_MODIFY` 1, `NIM_DELETE` 2, `NIM_SETVERSION` 4). `NOTIFYICONDATA` starts at 8, offsets relative to that: `cbSize` 0, `hWnd` 4, `uID` 8, `uFlags` 12, `uCallbackMessage` 16, `hIcon` 20, `szTip` 24 (128 UTF-16 units, NUL-terminated; only 64 when `cbSize` ≤ 152), `dwState` 280, `dwStateMask` 284, `uVersion` 800, `guidItem` 936. Read a field only if both `cbSize` and the payload length cover it. Flags: `NIF_MESSAGE` 1, `NIF_ICON` 2, `NIF_TIP` 4, `NIF_STATE` 8, `NIF_GUID` 0x20; `NIS_HIDDEN` 1.

`apply` rules: Add inserts (or replaces) the icon. Modify changes only the fields its flags name, and creates the icon if it is missing. Delete removes it. SetVersion stores `version` when it is 1–4. State applies `(state & state_mask)` to the `NIS_HIDDEN` bit.

- [ ] **Step 1: Write the failing tests** in `tray_data.rs`, using a test helper `fn payload(msg: u32, cb_size: u32, flags: u32, tip: &str) -> Vec<u8>` that fills hWnd 0x1234, uID 7, callback 0x8001 and hIcon 0x55.
  - `parses_add_with_tip`: `parse(&payload(0, 956, 1|2|4, "VPN: connected"))` gives op Add, hwnd 0x1234, uid 7, callback 0x8001, hicon 0x55, tip `"VPN: connected"`.
  - `parses_v1_short_struct`: `cbSize` 152 with a 63-char tip gives that tip, and `guid` is `None` even with `NIF_GUID` set.
  - `too_short_is_none`: `parse(&[0u8; 12])` is `None`.
  - `modify_changes_only_flagged_fields`: Add with tip "a" and icon 0x55, then Modify with only `NIF_TIP` "b" and hIcon 0x99, gives tip "b" and hicon still 0x55.
  - `delete_removes`, `guid_key_wins`: id starts with `"g:"`.
  - `hidden_icons_are_not_listed`: Modify with `NIF_STATE`, state 1, mask 1 means `list()` is empty; state 0, mask 1 brings it back.
  - `set_version_is_kept`: SetVersion with 4 gives `version == 4`.
  - `prune_drops_dead_windows`: `prune(|h| h != 0x1234)` removes the icon and returns true.
- [ ] **Step 2: Run them to see them fail.** Run `cd src-tauri && cargo test tray_data`. Expected: compile errors or FAIL (no `parse` yet).
- [ ] **Step 3: Implement `parse` and `TrayStore`** as specified above. Read fields with `u32::from_le_bytes` from slices, and decode the tip with `String::from_utf16_lossy` up to the first NUL.
- [ ] **Step 4: Run the tests again.** Run `cargo test tray_data`. Expected: all pass. Also run `cargo clippy` and expect no warnings.
- [ ] **Step 5: Commit**: `Parse tray icon messages`.

### Task 2: Host the tray window and forward to Explorer

**Files:**
- Create: `src-tauri/src/tray_host.rs`
- Modify: `src-tauri/src/taskbar.rs` (both `FindWindowW(w!("Shell_TrayWnd"), None)` calls become `explorer_tray()`), `src-tauri/src/lib.rs` (start the host after the bar is registered as an app bar), `src-tauri/src/icons.rs` (a colour variant of `png_url`), `docs/known-limits.md`

**Interfaces:**
- Consumes: `tray_data::{parse, TrayStore, TrayIcon}`; `icons::icon_rgba`.
- Produces:
  - `pub fn explorer_tray() -> Option<HWND>`: the `Shell_TrayWnd` owned by `explorer.exe`, found with `FindWindowExW` in a loop that skips windows of our own process.
  - `pub fn is_ours(h: HWND) -> bool`.
  - `pub fn start(app: &AppHandle)`.
  - `#[tauri::command] pub fn tray_icons() -> Vec<TrayItem>`, where `#[derive(Serialize, Clone)] pub struct TrayItem { pub id: String, pub tip: String, pub icon: Option<String> }` (`icon` is a PNG data URL).
  - The `tray` event, whose payload is `Vec<TrayItem>`.
  - `pub fn with_store<R>(f: impl FnOnce(&mut TrayStore) -> R) -> R`.
  - `pub fn raise()`: puts our window back to topmost.
  - In `icons.rs`: `pub fn png_url_colour(icon: HICON) -> Option<String>` (`png_url` without `stencil`).

`start` spawns a thread that registers the class `Shell_TrayWnd` and creates a window with `WS_EX_TOOLWINDOW | WS_EX_TOPMOST` and `WS_POPUP`. The window is never shown and has zero size. The thread calls `raise()` and broadcasts `RegisterWindowMessageW(w!("TaskbarCreated"))` with `SendNotifyMessageW(HWND_BROADCAST, …)`, then runs its own `GetMessageW` loop (the same pattern as `keys.rs`).

Window procedure for `WM_COPYDATA`:
- `dwData == 1`: forward to `explorer_tray()` with `SendMessageTimeoutW(SMTO_ABORTIFHUNG, 500 ms)`, then `parse` and `apply`. When `apply` returns true, emit `tray`. Return 1.
- `dwData == 3` (the icon-rect request): return the cursor position packed as YASB does (message 1 → `(x, y+1)`, 2 → `(x+1, y-1)`, otherwise 0).
- Anything else, including `dwData == 0`, which is `SHAppBarMessage`: forward unchanged to Explorer and return its result.

On the registered `TaskbarCreated` message, `raise()` and broadcast again. Icon images come from `CopyIcon(HICON(hicon as isize as _))` and are cached by `(id, hicon)`.

- [ ] **Step 1: Write the failing test** `explorer_tray_is_never_ours` in `tray_host.rs`, `#[ignore]`d like the live icon test because it needs a desktop. With a host window created on a test thread, `explorer_tray()` is `Some(h)`, and `!is_ours(h)` and the class name of `h` is `Shell_TrayWnd`. Also `FindWindowW(w!("Shell_TrayWnd"), None)` returns ours after `raise()`.
- [ ] **Step 2: Run it to see it fail.** Run `cargo test tray_host -- --ignored`. Expected: FAIL, `explorer_tray` not defined.
- [ ] **Step 3: Implement** `tray_host.rs` as above. In `taskbar.rs`, switch to `explorer_tray()`. In `lib.rs`, call `tray_host::start(&handle)` after the app bar is set up. Register `tray_host::tray_icons`.
- [ ] **Step 4: Run the tests again.** Run `cargo test` and `cargo test tray_host -- --ignored`. Expected: all pass. `cargo clippy` shows no warnings.
- [ ] **Step 5: Hand check**, with the app running:
  - (a) the work area is still 44 px short at the top, and the Windows taskbar is hidden;
  - (b) a temporary `eprintln!` of `tray_icons()` after 5 s lists your running tray apps (VPN, KDE Connect, …) with tooltips;
  - (c) quit: the taskbar comes back with its tray icons intact;
  - (d) a fullscreen video still hides the bar.
  Remove the `eprintln!`. Add a "Tray" section to `docs/known-limits.md`: apps that ignore `TaskbarCreated` show up only after they next change their icon; balloons are not shown.
- [ ] **Step 6: Commit**: `Host the tray and forward it to Explorer`.

### Task 3: Deliver clicks to tray apps

**Files:**
- Modify: `src-tauri/src/tray_host.rs`

**Interfaces:**
- Consumes: `TrayStore::get`, `TrayIcon.{hwnd, uid, callback, version}`.
- Produces:
  - `pub enum TrayButton { Left, Right, Double }`, deserialised from `"left" | "right" | "double"`.
  - `pub fn click_messages(version: u32, uid: u32, button: TrayButton, x: i16, y: i16) -> Vec<(usize, isize)>`: the `(wParam, lParam)` pairs to post, in order.
  - `#[tauri::command] pub fn tray_click(id: String, button: TrayButton)`.

Message constants: `WM_LBUTTONDOWN` 0x201, `WM_LBUTTONUP` 0x202, `WM_LBUTTONDBLCLK` 0x203, `WM_RBUTTONDOWN` 0x204, `WM_RBUTTONUP` 0x205, `WM_CONTEXTMENU` 0x7B, `NIN_SELECT` 0x400.
- Version 4: `wParam = MAKEWPARAM(x, y)` (the cursor), `lParam = MAKELPARAM(msg, uid)`.
- Older versions: `wParam = uid`, `lParam = msg`.
- What each button sends:
  - Left: down, up, plus `NIN_SELECT` for version 4.
  - Right: down, up, plus `WM_CONTEXTMENU` for version 4.
  - Double: down, up, dblclk, up.

`tray_click` does the following:
1. Look up the icon, getting the window's process id with `GetWindowThreadProcessId`.
2. Call `AllowSetForegroundWindow(pid)`.
3. Hide the flyout. This comes before posting, so the app's menu isn't closed by our blur.
4. Post each pair with `PostMessageW(HWND(hwnd as isize as _), callback, …)`, using `GetCursorPos` for x and y.

- [ ] **Step 1: Write the failing tests**:
  - `v4_right_click_ends_with_context_menu`: the last pair has `lParam & 0xFFFF == 0x7B` and `lParam >> 16 == uid`; `wParam` packs x and y.
  - `old_version_left_click_is_down_up`: exactly `[(7, 0x201), (7, 0x202)]` for uid 7.
  - `v4_left_click_selects`: the last message is 0x400.
  - `double_click_has_dblclk`.
- [ ] **Step 2: Run them to see them fail.** Run `cargo test click_messages`. Expected: FAIL.
- [ ] **Step 3: Implement `click_messages` and `tray_click`.** Register the command.
- [ ] **Step 4: Run the tests again.** Run `cargo test`. Expected: all pass; clippy is clean.
- [ ] **Step 5: Commit**: `Send tray clicks to their apps`.

### Task 4: The arrow and the Background apps flyout

**Files:**
- Create: `tray.html`, `src/tray/main.ts`, `src/tray/Tray.svelte`, `src/tray/Tray.test.ts`, `src-tauri/src/tray_window.rs`
- Modify: `src-tauri/tauri.conf.json` (window `tray`: 240×320, hidden, the same flags as `sheet`), `src-tauri/capabilities/default.json` (add `"tray"`), `vite.config.ts` (input `tray: 'tray.html'`), `src/bar/Status.svelte` (an arrow button first in the row), `src/bar/Status.test.ts`, `src/lib/ipc.ts`, `src-tauri/src/lib.rs`, the spec's Right row

**Interfaces:**
- Consumes: `tray_icons`, the `tray` event, `tray_click`, `tray_host::raise`, `window_list::force_foreground`, and the bar rectangle in `SheetState.bar`.
- Produces:
  - Rust:
    - `#[tauri::command] pub fn toggle_tray(app: AppHandle)`, which also prunes dead icons with `IsWindow` and calls `raise()`;
    - `#[tauri::command] pub fn hide_tray(app: AppHandle)`;
    - `pub fn tray_rect(bar: &Rect, scale: f64, count: usize) -> Rect`, in `geometry.rs`: right-aligned 8 logical px from the bar's right edge, 4 px below the bar, width 240, height `min(320, 24 + rows*48)` with 4 icons per row.
  - TS in `ipc.ts`:
    - `type TrayItem = { id: string; tip: string; icon: string | null }`;
    - `trayIcons()`, `onTray(cb)`, `trayClick(id, button: 'left'|'right'|'double')`, `toggleTray()`, `hideTray()`.

UI decisions:
- The arrow is a 16 px chevron button, `aria-label="Show background apps"`, `aria-expanded` following the flyout.
- The flyout is a grid of 32 px buttons (4 per row) on `--ink-panel` with a 1px `--ink-border` and 12px radius. Each button shows `<img src={icon}>`, or the first letter of the tip when `icon` is null. The tip is its `aria-label` and `title`.
- Click sends `left`, right click (`contextmenu`, with default prevented) sends `right`, double click sends `double`.
- Esc calls `hideTray()`.
- With no icons it shows "No background apps" in `--ink-quiet`.

- [ ] **Step 1: Write the failing tests.**
  - `Tray.test.ts`:
    - `lists icons with their tooltips`: two items → two buttons, labelled "ProtonVPN" and "KDE Connect".
    - `left, right and double click send the right button`: three `trayClick` calls with `left`, `right` and `double`.
    - `a tray event replaces the list`.
    - `Esc hides the flyout`.
    - `an icon without an image shows its first letter`.
    - `empty shows No background apps`.
  - `Status.test.ts`: `the arrow toggles the tray`, where clicking `Show background apps` calls `invoke('toggle_tray')`.
  - Rust `geometry`: `tray_rect_sits_under_the_right_edge`, for a bar of (0,0,2560,44) at scale 1 with 6 icons, gives right = 2552, top = 48, height = 24+2*48 = 120.
- [ ] **Step 2: Run them to see them fail.** Run `npm test -- Tray Status` and `cargo test tray_rect`. Expected: FAIL.
- [ ] **Step 3: Implement** the window, the commands (`hide_on_blur` like the Sheet's), the ipc helpers, `Tray.svelte` and the arrow. Update the spec Right row to: "Wi-Fi, battery and date, and an arrow that opens the Background apps flyout with every tray icon. Volume and brightness show only in Pulses."
- [ ] **Step 4: Run all checks.** Run `npm test`, `npm run check`, `cargo test`, `cargo clippy`, and grep for hex colours in `src/bar src/tray`. Expected: all pass; no hex.
- [ ] **Step 5: Hand check** (never connect or disconnect the VPN or Wi-Fi):
  - the arrow opens the flyout under it, with the same icons as Windows' hidden-icons area;
  - left click on KDE Connect opens its window;
  - right click on the VPN icon opens its menu, and Esc closes it;
  - a click outside closes the flyout;
  - release-build idle memory is recorded in `docs/perf.md` (target: no more than 10 MB above the 123 MB redesign figure).
- [ ] **Step 6: Commit**: `Background apps flyout on the right of the bar`.

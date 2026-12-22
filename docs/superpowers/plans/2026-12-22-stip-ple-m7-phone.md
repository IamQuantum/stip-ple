# Milestone 7: Phone Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The Phone tab shows the phone's battery and connection, its latest WhatsApp, Instagram, Gmail and call notifications, and offers Ring my phone, Send a file and Share clipboard. New ones show as dots in the Dot and a Pulse, all through KDE Connect.

**Architecture:** stip·ple talks to the KDE Connect daemon over its own D-Bus session bus with `zbus`, and never to the phone itself. The bus address is read from the shared memory KDE Connect's `dbus-daemon` publishes. Bus signals (reachable, battery, notification posted or removed, call) feed one in-memory `PhoneState` in Rust. Every change is emitted as a `phone` event, and every new alert as a `phone-alert` event. Nothing polls: when KDE Connect isn't running, stip·ple tries again only when the Phone tab asks.

**Tech Stack:** Rust, `zbus` 5 (tokio feature, Tauri's runtime), `windows` crate (shared memory, BCrypt SHA-1, `IFileOpenDialog`), Svelte 5, Vitest.

**Spec:** `docs/superpowers/specs/2026-12-20-stip-ple-design.md` (Phone rows of the tile table; Island moments; Decisions: "Phone features go through KDE Connect; the bar never talks to the phone itself.")

## Global Constraints

- Phone features go through KDE Connect; the bar never talks to the phone itself.
- Notification and call text stays in memory only: never in logs, errors, the database or files.
- Nothing polls while nothing changes. About 80 MB of RAM in all; record the Phone row in `docs/perf.md`.
- Colours only from `inks.json` through `--ink-*` variables. Fonts: Doto for the battery number, Space Mono for labels, Inter for text.
- Primary monitor only, Windows 11 only. No new dependency other than `zbus`.
- Copy, exactly: tile labels `PHONE (3)` (the device name from KDE Connect, upper-cased), `NOTIFICATIONS`, `ACTIONS`; buttons `Ring my phone`, `Send a file`, `Share clipboard`; states `KDE Connect isn't running`, `Phone not connected`, `No new notifications`.
- Hand checks never toggle Wi-Fi or the VPN. Ring and send only with Aditya's OK in that session.

## Facts found on this PC (2026-12-22)

- KDE Connect 26.12 is installed from the Store at `C:\Program Files\WindowsApps\KDEe.V.KDEConnect_26.1200.7084.0_x64__7vt06qxq7ptv8\`. It runs `bin\dbus-daemon.exe --session` with `<listen>autolaunch:scope=*install-path</listen>`.
- The bus address is held in the shared memory `DBusDaemonAddressInfo-<sha1>`. `<sha1>` is the lower-case hex SHA-1 of the lower-cased install root with a trailing `\`. That gives `tcp:host=localhost,port=50029,family=ipv4,guid=…`, and the port changes on every start.
- `zbus` 5 connects to that address and signs in with no extra setup, and `org.kde.kdeconnect.daemon.devices(false,false)` returns the paired phone "Nothing Phone 3". `zbus::Connection::session()` cannot find the address by itself ("Unable to open shared memory"), because it ignores the scope.
- The plugin objects (battery, notifications and so on) appear only while the phone is reachable. The names below come from KDE Connect's sources. Task 3 confirms them by introspection on the reachable phone, and if any differ, fix the constants in `kdeconnect.rs` and record a ruling.

| Object (under `/modules/kdeconnect/devices/<id>`) | Interface | Used |
|---|---|---|
| `` (the device) | `org.kde.kdeconnect.device` | property `name`, `isReachable`; signal `reachableChanged(b)` |
| `/battery` | `org.kde.kdeconnect.device.battery` | properties `charge` (i), `isCharging` (b); signal `refreshed(b isCharging, i charge)` |
| `/notifications` | `org.kde.kdeconnect.device.notifications` | `activeNotifications() → as`; signals `notificationPosted(s)`, `notificationRemoved(s)`, `notificationUpdated(s)`, `allNotificationsRemoved()` |
| `/notifications/<publicId>` | `org.kde.kdeconnect.device.notifications.notification` | properties `appName`, `title`, `text` |
| `/telephony` | `org.kde.kdeconnect.device.telephony` | signal `callReceived(s event, s number, s contactName)` |
| `/findmyphone` | `org.kde.kdeconnect.device.findmyphone` | `ring()` |
| `/share` | `org.kde.kdeconnect.device.share` | `shareUrl(s fileUrl)` |
| `/clipboard` | `org.kde.kdeconnect.device.clipboard` | `sendClipboard()` |

Daemon object `/modules/kdeconnect`, interface `org.kde.kdeconnect.daemon`: `devices(b onlyReachable, b onlyPaired) → as`, signals `deviceAdded(s)`, `deviceRemoved(s)`.

## Changes made while building

- The Phone tab is one component, `src/tiles/PhoneTab.svelte`, with one subscription, in place of three tiles.
- A ringing call only pulses; only a missed call gets a row, because KDE Connect sends nothing when a call is answered.
- Notifications with the `silent` flag, and any in the first 5 seconds of a connection, are not news: the phone sends all it has again on every connection.
- The text shown is KDE Connect's `ticker`, one plain line with the newest message. On the real phone, `text` is HTML (`<b>`, `<br/>`) with every unread message of the chat.
- After start-up or a lost link there are up to 10 tries, 30 s apart. stip·ple starts before KDE Connect at sign-in.
- KDE Connect stopping or starting on a bus that stays up is followed too, and nothing stip·ple asks can start KDE Connect.
- The file picker belongs to the Sheet, which stays open behind it.
- `sheet.rs` now tells the page when it is hidden. Without that, everything counted as seen at once.

## Review Focus

1. KDE Connect closed while stip·ple runs (bus connection drops): the tab shows `KDE Connect isn't running` and recovers by itself the next time the Phone tab opens after KDE Connect starts again. Pinned in Task 3 by `bus_loss_marks_off`.
2. Phone leaves Wi-Fi: the tab shows `Phone not connected`, battery shows `—`, and the list keeps nothing stale. Pinned in Task 2 by `unreachable_clears_battery_and_list`.
3. A flood of notifications from one chat (WhatsApp posts one per message): the list shows the 4 newest, and the Dot shows one dot per app, not per message. Pinned in Task 2 by `keeps_four_newest` and `one_dot_per_app`.
4. Notifications from apps not on the list, and ones already on the phone when it connects, raise no Pulse. Pinned in Task 2 by `other_apps_are_ignored` and in Task 3 by `existing_notifications_do_not_pulse`.
5. The file picker closed without a file, or a path with spaces or non-ASCII letters: nothing is sent, or the path arrives intact as a `file:///` URL. Pinned in Task 3 by `file_urls_are_escaped`.

---

### Task 1: Find and join KDE Connect's bus

**Files:**
- Create: `src-tauri/src/kdeconnect.rs`
- Modify: `src-tauri/Cargo.toml` (add `zbus = { version = "5", default-features = false, features = ["tokio"] }`; windows features `Win32_Security_Cryptography`, `Win32_System_Memory` if missing), `src-tauri/src/lib.rs` (`mod kdeconnect;`)

**Interfaces:**
- Produces: `fn shm_name(install_root: &str) -> String`, `fn install_root() -> Option<String>` (from the running `dbus-daemon.exe`: the parent of its `bin` folder), `fn bus_address() -> Option<String>`, `async fn connect() -> Option<zbus::Connection>`, `async fn device(c: &zbus::Connection) -> Option<String>` (first paired device id).

- [ ] **Step 1: Write the failing tests** in `kdeconnect.rs`:

```rust
#[test]
fn shm_name_hashes_the_lower_cased_root() {
    assert_eq!(
        shm_name(r"C:\Program Files\WindowsApps\KDEe.V.KDEConnect_26.1200.7084.0_x64__7vt06qxq7ptv8"),
        "DBusDaemonAddressInfo-3b011241823c72ff54f29a24033cc534caa81a90"
    );
}
#[test]
#[ignore = "needs KDE Connect running"]
fn live_bus_lists_the_paired_phone() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async { let c = connect().await.expect("bus"); assert!(device(&c).await.is_some()) });
}
```

- [ ] **Step 2:** `cd src-tauri && cargo test --offline kdeconnect`. Expected: compile error, `shm_name` not found.
- [ ] **Step 3: Implement.** In `shm_name`, lower-case the root, add a trailing `\` if missing, take the SHA-1 with `BCryptHash(BCRYPT_SHA1_ALG_HANDLE, …)` and write it as lower-case hex. `install_root` uses `CreateToolhelp32Snapshot` and `QueryFullProcessImageNameW` to find `dbus-daemon.exe` with `kdeconnect` in its path. `bus_address` uses `OpenFileMappingW(FILE_MAP_READ)` and `MapViewOfFile`, then reads the NUL-terminated ANSI string. `connect` calls `zbus::connection::Builder::address(addr)?.build()`. `device` calls `devices(false, true)` and returns the first id. Every failure is `None`, with no error text.
- [ ] **Step 4:** `cargo test --offline kdeconnect` then `cargo test --offline -- --ignored live_bus_lists_the_paired_phone`. Expected: 1 passed, then 1 passed.
- [ ] **Step 5: Commit** `Join KDE Connect's message bus`.

### Task 2: Phone state

**Files:**
- Create: `src-tauri/src/phone.rs`
- Modify: `src-tauri/src/lib.rs` (`mod phone;`)

**Interfaces:**
- Produces (serde `camelCase`, sent to the page as-is):

```rust
pub enum Link { Off, Away, On }            // serialised "off" | "away" | "on"
pub struct Battery { pub level: u8, pub charging: bool }
pub struct Alert { pub id: String, pub app: String, pub text: String, pub time: Option<String> } // app: "WHATSAPP" | "INSTAGRAM" | "GMAIL" | "CALL"
pub struct PhoneState { pub link: Link, pub name: String, pub battery: Option<Battery>, pub alerts: Vec<Alert>, pub unread: Vec<String> }
pub fn app_label(app_name: &str) -> Option<&'static str>   // case-insensitive prefix: whatsapp, instagram, gmail
impl PhoneState {
    pub fn reachable(&mut self, on: bool);
    pub fn battery(&mut self, level: i32, charging: bool);
    pub fn posted(&mut self, a: Alert, fresh: bool) -> bool; // true when the page should Pulse
    pub fn removed(&mut self, id: &str);
    pub fn clear(&mut self);
    pub fn seen(&mut self);
}
pub fn call_text(event: &str, number: &str, contact: &str) -> Option<String> // "ringing" → "Incoming call · X", "missedCall" → "Missed call · X", others None; X = contact, else number
```

- [ ] **Step 1: Write the failing tests:**
  - `other_apps_are_ignored`: `app_label("YouTube") == None`, `app_label("WhatsApp Business") == Some("WHATSAPP")`, `app_label("gmail") == Some("GMAIL")`.
  - `keeps_four_newest`: post 6 alerts and `alerts.len() == 4`, newest first.
  - `one_dot_per_app`: 3 fresh WHATSAPP and 1 fresh GMAIL leave `unread == ["GMAIL", "WHATSAPP"]` (newest app first, no repeats); `seen()` empties it.
  - `posted_pulses_only_when_fresh`: `posted(a, false) == false` and `unread` stays empty; `posted(b, true) == true`.
  - `same_id_replaces`: posting an id twice keeps one entry with the new text.
  - `unreachable_clears_battery_and_list`: after `battery(72,false)` and a post, `reachable(false)` leaves `link == Away`, `battery == None`, `alerts` empty, `unread` empty.
  - `call_text_words`: `call_text("missedCall","+91…","Rahul") == Some("Missed call · Rahul")`, `call_text("ringing","+91 98","") == Some("Incoming call · +91 98")`, `call_text("talking","x","y") == None`.
  - `battery_is_clamped`: `battery(140,true)` stores 100.
- [ ] **Step 2:** `cargo test --offline phone::`. Expected: does not compile.
- [ ] **Step 3: Implement** in `phone.rs`. Alert text is `"{title}: {text}"`, or whichever of the two isn't empty. `time` is the local `HH:MM` when stip·ple saw a fresh alert, and `None` for alerts already on the phone.
- [ ] **Step 4:** `cargo test --offline phone::`. Expected: 8 passed.
- [ ] **Step 5: Commit** `Phone state: battery, alerts and unread apps`.

### Task 3: Live link, events and actions

**Files:**
- Modify: `src-tauri/src/kdeconnect.rs`, `src-tauri/src/lib.rs` (managed `Mutex<PhoneState>`, start the link in setup, register commands), `src-tauri/Cargo.toml` (windows feature for `IFileOpenDialog` if missing)

**Interfaces:**
- Consumes: Task 1's `connect`/`device`, Task 2's `PhoneState`.
- Produces: event `phone` with `PhoneState`; event `phone-alert` with `{ app: String }` (no text); commands `phone() -> PhoneState` (when `link == Off`, tries to connect first), `phone_seen()`, `phone_ring() -> Result<(), String>`, `phone_send_file(app) -> Result<(), String>`, `phone_share_clipboard() -> Result<(), String>`; `fn file_url(path: &str) -> String`, `fn on_bus_closed(s: &mut PhoneState)`, `fn load_existing(s: &mut PhoneState, alerts: Vec<Alert>)`. Errors are fixed English strings: `"Phone not connected"`, `"Couldn't reach your phone"`.

- [ ] **Step 1: Write the failing tests:**
  - `file_urls_are_escaped`: `file_url(r"C:\Users\A\My Files\été.pdf") == "file:///C:/Users/A/My%20Files/%C3%A9t%C3%A9.pdf"`.
  - `bus_loss_marks_off`: call `on_bus_closed(&mut s)` on a state with `link == On` and battery set, and get `link == Off`, `battery == None`, `alerts` empty.
  - `existing_notifications_do_not_pulse`: `load_existing(&mut s, vec![alert])` returns no pulses and fills `alerts`.
  - Ignored live test `live_reachable_phone_has_plugins`, which needs the phone on the same Wi-Fi. It introspects the device and asserts the child nodes `battery`, `notifications`, `findmyphone`, `share`, `clipboard`, `telephony` exist, then reads `charge` as 0..=100. If a name differs, fix the table's constant and record a ruling.
- [ ] **Step 2:** `cargo test --offline kdeconnect`. Expected: does not compile.
- [ ] **Step 3: Implement** `pub fn start(app: tauri::AppHandle)`, which spawns one task on `tauri::async_runtime`:
  1. Connect and find the device. With no connection, set `Off` and stop. `phone()` starts it again on demand.
  2. Read `name` and `isReachable`. When reachable, read the battery and call `load_existing` with each `activeNotifications()` id's `appName`, `title` and `text`.
  3. Subscribe with `zbus::MatchRule`s to `reachableChanged`, `refreshed`, the four notification signals, `callReceived`, and the daemon's `deviceAdded` and `deviceRemoved`. Update the state for each and emit `phone`. For a fresh listed alert, also emit `phone-alert`.
  4. When the message stream ends, call `on_bus_closed` and emit `phone`.
  - A `ringing` call alert gets the id `call`. A later `missedCall` replaces it, and any other event removes it.
  - `phone_send_file`: hide the Sheet with `crate::sheet::hide_after_opening`, show `IFileOpenDialog` on `crate::seek::on_shell`, and on Cancel return `Ok` with nothing sent. Otherwise call `shareUrl(file_url(path))`.
  - Log only event names and counts, never text.
- [ ] **Step 4:** `cargo test --offline` (all pass), `cargo clippy --offline --all-targets` (no warnings). With the phone on Wi-Fi: `cargo test --offline -- --ignored live_reachable_phone_has_plugins`. Expected: passes.
- [ ] **Step 5: Commit** `Phone link over KDE Connect: battery, alerts, calls and actions`.

### Task 4: Phone tab

**Files:**
- Create: `src/tiles/PhoneTile.svelte`, `src/tiles/PhoneAlertsTile.svelte`, `src/tiles/PhoneActionsTile.svelte` and a `.test.ts` for each
- Modify: `src/lib/ipc.ts` (types `Link`, `PhoneState`, `Alert`; `phone()`, `phoneSeen()`, `phoneRing()`, `phoneSendFile()`, `phoneShareClipboard()`, `onPhone(cb)`, `onPhoneAlert(cb)`), `src/sheet/Sheet.svelte` (replace the three Phone placeholders; call `phoneSeen()` when the Phone tab shows), `src/sheet/Sheet.test.ts`

**Interfaces:**
- Consumes: Task 3's commands and events.
- Layout as in `docs/design/reference/final-mix.dc.html` (`isPhone` section):
  - `PhoneTile`: label `{NAME}`, the level in Doto at 72 px, 12 battery bars (`dotsForPercent`), and the line `Battery % · connected over Wi-Fi` or `Charging · connected over Wi-Fi`.
  - `PhoneAlertsTile` (span 2): rows of dot, app, text and time. The dot uses `--ink-accent` for apps in `unread`, otherwise `--ink-text`.
  - `PhoneActionsTile`: three buttons, the first filled. While an action runs, its button is disabled; an error shows in `role=status` for 3 s.

- [ ] **Step 1: Write the failing tests:**
  - PhoneTile: shows `72` and `NOTHING PHONE 3` for `{link:'on', name:'Nothing Phone 3', battery:{level:72,charging:false}}`; shows `—` and `Phone not connected` for `link:'away'`; shows `KDE Connect isn't running` for `link:'off'`.
  - PhoneAlertsTile: renders 4 rows with app and text; renders `No new notifications` when empty; an unread app's dot has class `unread`.
  - PhoneActionsTile: clicking `Ring my phone` calls `phoneRing` once; a rejected `phoneShareClipboard` shows its message in the status; every button is disabled when `link !== 'on'`.
  - Sheet: opening the Phone tab calls `phoneSeen`.
- [ ] **Step 2:** `npm test`. Expected: the new tests fail.
- [ ] **Step 3: Implement** the three tiles, the ipc functions and the Sheet change. Format with `npx prettier --single-quote --print-width 160` on new files only.
- [ ] **Step 4:** `npm test` and `npm run check`. Expected: all pass, 0 errors.
- [ ] **Step 5: Commit** `Phone tab: battery, notifications and actions`.

### Task 5: Dots and Pulse in the Dot

**Files:**
- Modify: `src/lib/pulse.ts` (add `| { kind: 'phone'; app: string }`), `src/bar/Pulse.svelte` (render the app name in Space Mono with a red dot, using `--ink-accent`), `src/bar/Dot.svelte` (subscribe to `onPhoneAlert` and `onPhone`, and show up to 3 `unread` dots after the song, newest in accent, with `aria-label="{n} apps with unread notifications"`), `src/bar/Dot.test.ts`

- [ ] **Step 1: Write the failing tests** in `Dot.test.ts`:
  - `phone-alert` `{app:'WHATSAPP'}` shows a Pulse with the text `WHATSAPP`.
  - A `phone` event with `unread: ['GMAIL','WHATSAPP','CALL','INSTAGRAM']` shows 3 dots with the label `4 apps with unread notifications`.
  - `unread: []` shows no dots and no label.
- [ ] **Step 2:** `npm test`. Expected: the 3 new tests fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4:** `npm test` and `npm run check`. Expected: all pass.
- [ ] **Step 5: Commit** `Phone dots and Pulse in the Dot`.

### Task 6: Hand check, numbers and docs

- [ ] With the phone on the same Wi-Fi, run the installed build. Check:
  - battery matches the phone;
  - a WhatsApp message to the phone shows a Pulse, a dot and a row;
  - dismissing it on the phone removes the row;
  - opening the Phone tab clears the dots;
  - Share clipboard puts a test line on the phone;
  - Ring and Send a file, only with Aditya's OK.
  - Then quit KDE Connect and check the tab shows `KDE Connect isn't running`. Start it again, open the tab, and check it comes back.
- [ ] Record the memory and idle CPU in `docs/perf.md` (Phone row), and add a Phone section to `docs/known-limits.md`: one paired phone (the first), times only for alerts seen while stip·ple runs, and the list of apps fixed to WhatsApp, Instagram, Gmail and calls.
- [ ] Update the roadmap row 7 status. `npm run tauri build`.
- [ ] **Commit** `Milestone 7: Phone`.

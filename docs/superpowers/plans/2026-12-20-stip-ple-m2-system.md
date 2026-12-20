# stip·ple Milestone 2: System Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The bar becomes usable every day: live System meters and Toggles in the Sheet, volume and brightness sliders, Pulses on the Dot that replace the Windows volume pop-up, a charging Pulse, one dot per open window on the left of the bar, and the bar steps aside for fullscreen games and videos.

**Architecture:** Each system concern is one Rust module that owns its Win32/WinRT calls and turns them into plain data. Pure maths (CPU deltas, window filtering, Pulse timing) is split out and unit-tested; the Win32 wrappers stay thin. Changes reach the UI as Tauri events (`app.emit`); the UI asks with commands (`invoke`). Nothing polls except the System meters, and only while the Sheet is visible.

**Tech Stack:** as Milestone 1, plus `windows` crate features `Win32_System_SystemInformation`, `Win32_System_Power`, `Win32_NetworkManagement_IpHelper`, `Win32_Media_Audio`, `Win32_Media_Audio_Endpoints`, `Win32_System_Com`, `Win32_UI_Input_KeyboardAndMouse`, `Win32_Graphics_Dwm`, `Devices_Radios`, `Foundation`, `Win32_System_Registry`; crate `wmi` for brightness; npm side uses `@tauri-apps/api/event`.

**Spec:** `docs/superpowers/specs/2026-12-20-stip-ple-design.md` (Look and behaviour, Modules: Home → System, Toggles; Constraints → Resources). Milestone 1 code is the base: `src-tauri/src/{lib,appbar,sheet,taskbar,geometry}.rs`, `src/bar/Dot.svelte`, `src/sheet/Sheet.svelte`, `src/tiles/PlaceholderTile.svelte`.

## Global Constraints

- Windows 11 only (26H2, build 26300); the bar lives on the primary monitor only.
- Budget: about 80 MB RAM and near-zero CPU idle. "System meters update only while the panel is open, at most every 2 seconds. Nothing redraws when nothing changes."
- Pulses: "the pill stretches for about two seconds, then shrinks back". Volume/brightness Pulse is "a dot slider, replacing the Windows pop-up". Charger Pulse: "a ring of dots fills to the battery level, like the Glyph charging meter".
- "The bar hides while a game or video is fullscreen."
- Colours only through `--ink-*` variables; Doto (`'ROND' 100`) for numbers, Space Mono for labels, Inter for body.
- Milestone 2 makes no network calls.
- Commits are made by Aditya; no AI attribution anywhere. Commit steps are for him.
- Every task keeps `npm test`, `npm run check`, `cargo test` and `cargo clippy` clean.

## Review Focus

1. **Volume key held down** → the Dot shows one Pulse whose slider follows the level (no stacked or flickering Pulses), and typing never lags. Test in Task 3 (`pulse` replaces, timer restarts) and Task 4 (hook callback does no blocking work).
2. **Headphones plugged in or the default audio device changes** → volume control and the slider follow the new default device. Test in Task 3 (device-change re-subscribes).
3. **No battery, no WMI brightness (desktop or external monitor)** → BAT meter and brightness slider are hidden, nothing crashes. Tests in Task 1 and Task 5.
4. **A fullscreen video on the second monitor** → the bar stays visible; only fullscreen on the primary monitor hides it. Test in Task 7.
5. **Thirty open windows** → the left zone shows at most 12 dots plus a `+N` count and never runs into the Dot. Test in Task 2.

---

### Task 1: System meters

**Files:**
- Create: `src-tauri/src/meters.rs`, `src/tiles/SystemTile.svelte`, `src/tiles/SystemTile.test.ts`
- Modify: `src-tauri/src/lib.rs` (register command), `src-tauri/Cargo.toml` (features), `src/lib/ipc.ts`, `src/sheet/Sheet.svelte` (replace the System placeholder)

**Interfaces:**
- Produces (Rust): `#[derive(Serialize)] pub struct Meters { pub cpu: f64, pub ram: f64, pub battery: Option<f64>, pub charging: bool, pub net_bps: f64 }` (percentages 0..100, `net_bps` bytes per second down+up); `pub fn cpu_percent(prev: CpuTimes, now: CpuTimes) -> f64` with `#[derive(Clone, Copy)] pub struct CpuTimes { pub idle: u64, pub kernel: u64, pub user: u64 }` (kernel includes idle, as `GetSystemTimes` reports); command `read_meters() -> Meters` (keeps the previous CPU and network sample in managed state; first call reports `cpu: 0`, `net_bps: 0`).
- Produces (TS): `readMeters(): Promise<Meters>` in `ipc.ts`, with a matching `Meters` type.

- [ ] **Step 1: Write the failing tests.** Rust, in `meters.rs`: `cpu_percent({idle:100,kernel:200,user:100}, {idle:150,kernel:300,user:200}) == 75.0` (busy 150 of 200); identical samples → `0.0` (no division by zero); `net_rate(prev: u64, now: u64, elapsed: Duration) -> f64`: `net_rate(1_000, 3_000, Duration::from_secs(2)) == 1000.0`; a counter that went down (adapter reset) → `0.0`. TS, `SystemTile.test.ts` with `invoke` mocked to return `{cpu:12, ram:41, battery:86, charging:false, net_bps:2_400_000}` and fake timers: renders `CPU 12%`, `RAM 41%`, `BAT 86%`, `NET 2.4M`; `invoke('read_meters')` called once on mount, again after 2000 ms; after `document.visibilityState` becomes `hidden` (dispatch `visibilitychange`) no further calls in 10 s; `battery: null` hides the BAT row.
- [ ] **Step 2: Run** `cargo test meters` and `npm test -- SystemTile` → FAIL.
- [ ] **Step 3: Implement.** `GetSystemTimes`, `GlobalMemoryStatusEx` (`dwMemoryLoad`), `GetSystemPowerStatus` (`BatteryFlag == 128` means no battery → `None`; `ACLineStatus == 1` → charging), `GetIfTable2` summing `InOctets + OutOctets` over non-loopback interfaces that are up. Each meter row uses `dotRow(10, dotsForPercent(value, 10))`; NET shows `hotLast` and scales to 10 dots at 10 MB/s. Labels and layout from `final-mix.dc.html` (System section). The tile polls with `setTimeout` every 2000 ms only while visible, the same visibility pattern as `ClockTile.svelte`.
- [ ] **Step 4: Run** both test commands → PASS; `npm test`, `cargo test` all green.
- [ ] **Step 5: Commit.** `git add -A && git commit -m "Add live System meters"`

### Task 2: Window dots

**Files:**
- Create: `src-tauri/src/window_list.rs`, `src/bar/WindowDots.svelte`, `src/bar/WindowDots.test.ts`
- Modify: `src-tauri/src/lib.rs`, `src/bar/Bar.svelte` (left zone), `src/lib/ipc.ts`

**Interfaces:**
- Produces (Rust): `#[derive(Serialize, Clone)] pub struct WinDot { pub id: isize, pub title: String, pub focused: bool }`; `pub struct WinInfo { pub visible: bool, pub owned: bool, pub tool_window: bool, pub cloaked: bool, pub title_len: usize, pub ours: bool }`; `pub fn merge_order(prev: &[isize], now: &[isize]) -> Vec<isize>`; `pub fn is_app_window(w: &WinInfo) -> bool` (visible, not owned, not a tool window, not cloaked, has a title, not one of our windows); event `"windows"` with payload `Vec<WinDot>` in first-seen order; command `focus_window(id: isize)` (restores if minimised, then `SetForegroundWindow`); command `list_windows() -> Vec<WinDot>` for the first paint.
- Produces (TS): `focusWindow(id: number)`, `listWindows()` in `ipc.ts`; `onWindows(cb)` wraps `listen('windows', …)`.

- [ ] **Step 1: Write the failing tests.** Rust: `is_app_window` true for a plain visible titled window; false for each of owned, tool window, cloaked (a hidden UWP or another desktop's window), empty title, ours. `merge_order(prev: &[isize], now: &[isize]) -> Vec<isize>` keeps the previous order and appends new ids at the end, dropping closed ones (`[1,2,3]` + now `{3,1,4}` → `[1,3,4]`). TS: renders one dot per window; the focused one has `aria-current="true"` and the accent colour class `lit`; clicking a dot calls `invoke('focus_window', { id })`; 30 windows render 12 dots and the text `+18`; each dot has `aria-label` = the window title.
- [ ] **Step 2: Run** `cargo test window_list` and `npm test -- WindowDots` → FAIL.
- [ ] **Step 3: Implement.** Enumerate with `EnumWindows`; `cloaked` from `DwmGetWindowAttribute(DWMWA_CLOAKED)`; owned from `GetWindow(GW_OWNER)`; tool window from `WS_EX_TOOLWINDOW`. One `SetWinEventHook` (out of context, on the main thread) for `EVENT_OBJECT_SHOW`, `EVENT_OBJECT_DESTROY`, `EVENT_OBJECT_NAMECHANGE` and `EVENT_SYSTEM_FOREGROUND` (filter `idObject == OBJID_WINDOW`); on any of them re-enumerate, and emit `"windows"` only when the list differs from the last one sent. Dots are 8 px circles, `--ink-off` normally, `--ink-text` for open, `--ink-accent` for focused; the left zone gets `overflow: hidden` and `min-width: 0`.
- [ ] **Step 4: Run** both test commands → PASS.
- [ ] **Step 5: Verify by hand:** open three apps → three dots; focus each → its dot lights; close one → its dot goes; click a dot of a minimised window → it comes back to the front.
- [ ] **Step 6: Commit.** `git add -A && git commit -m "Add a dot per open window"`

### Task 3: Volume and the Pulse

**Files:**
- Create: `src-tauri/src/audio.rs`, `src/lib/pulse.ts`, `src/lib/pulse.test.ts`, `src/bar/Pulse.svelte`
- Modify: `src-tauri/src/lib.rs`, `src/bar/Dot.svelte`, `src/bar/Dot.test.ts`, `src/lib/ipc.ts`

**Interfaces:**
- Produces (Rust): `#[derive(Serialize, Clone, Copy)] pub struct Volume { pub level: f64, pub muted: bool }` (level 0..100); commands `get_volume() -> Volume`, `set_volume(level: f64)`, `set_muted(muted: bool)`; event `"volume"` with `Volume` on every change, from any source; `pub fn step_volume(delta: f64)` and `pub fn toggle_mute()` (used by Task 4).
- Produces (TS): `type Pulse = { kind: 'volume' | 'brightness'; level: number; muted?: boolean } | { kind: 'charging'; level: number }`; `createPulse(onChange: (p: Pulse | null) => void): { show(p: Pulse): void }` in `pulse.ts`; `PULSE_MS = 2000`.

- [ ] **Step 1: Write the failing tests.** `pulse.test.ts` (fake timers): `show(volume 40)` → `onChange` gets it; after 1999 ms still showing; at 2000 ms `onChange(null)`; `show` again at 1500 ms replaces the content and restarts the 2000 ms (null arrives at 3500 ms, not 2000). `Dot.test.ts`: emitting a mocked `volume` event `{level: 60, muted: false}` adds class `pulsing`, shows a 16-dot row with 10 lit (`dotsForPercent(60, 16)`) and `aria-label="Volume 60%"`; `muted: true` shows the row all off and `aria-label="Volume muted"`; the time is hidden while pulsing and back after 2000 ms. Rust: `level_to_scalar(55.0) == 0.55`, clamps `-5 → 0.0`, `120 → 1.0`.
- [ ] **Step 2: Run** `npm test -- pulse Dot` and `cargo test audio` → FAIL.
- [ ] **Step 3: Implement.** COM on the main thread (`CoInitializeEx` apartment-threaded); `IMMDeviceEnumerator::GetDefaultAudioEndpoint(eRender, eMultimedia)` → `IAudioEndpointVolume`. Implement `IAudioEndpointVolumeCallback` (`#[implement]`) to emit `"volume"`, and `IMMNotificationClient::OnDefaultDeviceChanged` to drop the old endpoint, take the new default and emit its state (Review Focus 2). With no render device, commands return `{level: 0, muted: true}` and do nothing. `Pulse.svelte` draws the slider; the Dot widens with the same 150 ms CSS transition as hover.
- [ ] **Step 4: Run** the tests → PASS.
- [ ] **Step 5: Verify by hand:** drag the volume in Windows Quick Settings → the Dot pulses and follows; plug headphones in → changes now follow the headphones.
- [ ] **Step 6: Commit.** `git add -A && git commit -m "Add volume control and the Pulse"`

### Task 4: Take over the volume keys (no Windows pop-up)

The Windows 11 volume pop-up is not a window we can find or hide (checked on 26300: it does not appear in `EnumWindows` while showing). So the bar catches the volume keys before Windows does, swallows them and changes the volume itself; with no key reaching the shell, the pop-up never shows.

**Files:**
- Create: `src-tauri/src/keys.rs`
- Modify: `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: `audio::step_volume(delta: f64)`, `audio::toggle_mute()` (Task 3).
- Produces: `pub enum KeyAction { VolumeUp, VolumeDown, Mute }`; `pub fn action_for(vk: u32, injected: bool) -> Option<KeyAction>`; `pub fn install()` (WH_KEYBOARD_LL hook on the main thread); `VOLUME_STEP = 2.0` (Windows' own step).

- [ ] **Step 1: Write the failing tests.** `action_for(VK_VOLUME_UP, false) == Some(VolumeUp)`, `VK_VOLUME_DOWN → VolumeDown`, `VK_VOLUME_MUTE → Mute`, any letter key → `None`, an injected volume key (`LLKHF_INJECTED`) → `None` (so other tools that send volume keys still work).
- [ ] **Step 2: Run** `cargo test keys` → FAIL.
- [ ] **Step 3: Implement.** The hook proc acts on key-down only, returns `LRESULT(1)` to swallow volume keys (down and up), and passes everything else to `CallNextHookEx` straight away. It must not block: it posts the step to the main thread with `run_on_main_thread` and returns (Review Focus 1; Windows removes slow hooks).
- [ ] **Step 4: Run** `cargo test keys` → PASS.
- [ ] **Step 5: Verify by hand:** press and hold the laptop's volume keys → the Dot pulses, the level changes in steps of 2, and the Windows pop-up never appears; quit the app → the Windows pop-up is back.
- [ ] **Step 6: Commit.** `git add -A && git commit -m "Replace the Windows volume pop-up"`

### Task 5: Brightness

**Files:**
- Create: `src-tauri/src/brightness.rs`, `docs/known-limits.md`
- Modify: `src-tauri/src/lib.rs` (power-setting notification on the bar window, in `bar_proc`), `src-tauri/Cargo.toml` (`wmi`), `src/bar/Dot.svelte`, `src/bar/Dot.test.ts`, `src/lib/ipc.ts`

**Interfaces:**
- Produces: commands `get_brightness() -> Option<f64>` (`None` when the screen has no WMI brightness) and `set_brightness(level: f64)`; event `"brightness"` with `f64` on every change; `pub fn brightness_from_power_setting(data: &[u8]) -> Option<f64>`; `pub const GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS: GUID = 8ffee2c6-2d01-46be-adb9-398addc5b4ff`.

- [ ] **Step 1: Write the failing tests.** Rust: `brightness_from_power_setting(&[0x37,0,0,0]) == Some(55.0)`, a short buffer → `None`. `Dot.test.ts`: a mocked `brightness` event `72` pulses with a sun glyph label `aria-label="Brightness 72%"` and 12 of 16 dots lit.
- [ ] **Step 2: Run** `cargo test brightness` and `npm test -- Dot` → FAIL.
- [ ] **Step 3: Implement.** Read and set through WMI `root\WMI` `WmiMonitorBrightness` / `WmiMonitorBrightnessMethods.WmiSetBrightness(0, level)` on a worker thread (WMI calls can take 50–200 ms; never on the main thread). Listen with `RegisterPowerSettingNotification(bar hwnd, GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS)`; `WM_POWERBROADCAST / PBT_POWERSETTINGCHANGE` in `bar_proc` emits `"brightness"` (no polling). The laptop's brightness keys are handled by the ASUS firmware, not as key presses, so the Windows brightness pop-up still shows alongside the Pulse; record that in `docs/known-limits.md`.
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Verify by hand:** press the brightness keys → the Dot pulses with the level.
- [ ] **Step 6: Commit.** `git add -A && git commit -m "Add brightness control and Pulse"`

### Task 6: Toggles and sliders Tile

**Files:**
- Create: `src-tauri/src/toggles.rs`, `src/tiles/TogglesTile.svelte`, `src/tiles/TogglesTile.test.ts`, `src/tiles/Slider.svelte`
- Modify: `src-tauri/src/lib.rs`, `src/lib/ipc.ts`, `src/sheet/Sheet.svelte` (replace the Toggles placeholder)

**Interfaces:**
- Consumes: `get_volume`, `set_volume`, `"volume"` (Task 3); `get_brightness`, `set_brightness`, `"brightness"` (Task 5).
- Produces: `#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)] #[serde(rename_all = "kebab-case")] pub enum Toggle { Wifi, Bluetooth, DoNotDisturb, NightLight }`; commands `get_toggles() -> Vec<(Toggle, bool)>` and `set_toggle(toggle: Toggle, on: bool) -> bool` (returns the state actually reached); `pub fn night_light_flip(data: &[u8], on: bool) -> Option<Vec<u8>>` and `pub fn night_light_is_on(data: &[u8]) -> Option<bool>`.

- [ ] **Step 1: Write the failing tests.** Rust: `night_light_flip` on the captured "off" blob (save a real one from this laptop as `src-tauri/tests/fixtures/nightlight-off.bin` first) with `on = true` returns bytes that `night_light_is_on` reads as on, and flipping back gives the original; an unknown blob → `None`. TS: four buttons with `aria-pressed` from `get_toggles`; clicking Wi-Fi calls `invoke('set_toggle', { toggle: 'wifi', on: false })` and uses the returned state; two sliders (Volume, Brightness) with `role="slider"`, `aria-valuenow`; the Brightness slider is absent when `get_brightness` returns `null`; dragging the volume slider calls `set_volume` at most once per animation frame.
- [ ] **Step 2: Run** `cargo test toggles` and `npm test -- TogglesTile` → FAIL.
- [ ] **Step 3: Implement.** Wi-Fi and Bluetooth: WinRT `Windows.Devices.Radios.Radio::GetRadiosAsync`, `RequestAccessAsync`, `SetStateAsync`. Night light: rewrite the `Data` value under `HKCU\Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current\default$windows.data.bluelightreduction.bluelightreductionstate\windows.data.bluelightreduction.bluelightreductionstate` with `night_light_flip`; when it returns `None`, open `ms-settings:nightlight` instead and return the old state. Do not disturb: Windows 11 has no public API; write `HKCU\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\NOC_GLOBAL_SETTING_TOASTS_ENABLED` (0 = quiet) and, if the toggle is not reflected in Quick Settings within a second, fall back to opening `ms-settings:notifications`. Layout and colours from `final-mix.dc.html` (Toggles section: 2×2 grid, on = `--ink-text` background).
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Verify by hand:** each toggle matches Windows Quick Settings after a click; both sliders move the real volume and brightness, and moving them in Windows moves the sliders.
- [ ] **Step 6: Commit.** `git add -A && git commit -m "Add Toggles and sliders"`

### Task 7: Fullscreen hiding and the charging Pulse

**Files:**
- Create: `src/bar/ChargeRing.svelte`
- Modify: `src-tauri/src/appbar.rs` (callback message), `src-tauri/src/lib.rs` (`bar_proc`), `src/bar/Dot.svelte`, `src/bar/Dot.test.ts`

**Interfaces:**
- Consumes: `meters` power status read (Task 1), `createPulse` (Task 3).
- Produces: `pub const APPBAR_CALLBACK: u32 = WM_APP + 1` set as `uCallbackMessage` in `appbar::register`; `pub fn should_hide(fullscreen: bool, on_primary: bool) -> bool`; `pub fn charger_connected(prev_ac: bool, now_ac: bool) -> bool`; event `"charging"` with the battery percentage when AC power connects.

- [ ] **Step 1: Write the failing tests.** Rust: `should_hide(true, true) == true`; `should_hide(true, false) == false` (Review Focus 4); `should_hide(false, _) == false`; `charger_connected(prev_ac: false, now_ac: true) == true` and false for every other pair. TS `Dot.test.ts`: a mocked `charging` event `64` pulses with a 20-dot ring where 13 dots are lit (`dotsForPercent(64, 20)`) and `aria-label="Charging 64%"`.
- [ ] **Step 2: Run** `cargo test` and `npm test -- Dot` → FAIL.
- [ ] **Step 3: Implement.** In `bar_proc`, `APPBAR_CALLBACK` with `wParam == ABN_FULLSCREENAPP`: when `lParam != 0`, check that the foreground window's monitor (`MonitorFromWindow`) is the primary; hide the bar window (`ShowWindow SW_HIDE`, keep the app bar registered) when `should_hide`, show it again when the fullscreen app leaves. `WM_POWERBROADCAST / PBT_APMPOWERSTATUSCHANGE` reads `GetSystemPowerStatus` and emits `"charging"` when `charger_connected`. The ring is 20 dots on a circle drawn with CSS transforms, filling one by one over 600 ms.
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Verify by hand:** play a YouTube video fullscreen (F11 in a browser) → the bar disappears and comes back on exit; the same on the second monitor (if connected) → the bar stays; plug the charger in → the ring fills to the battery level.
- [ ] **Step 6: Commit.** `git add -A && git commit -m "Hide for fullscreen apps and add the charging Pulse"`

---

**Done when:** all tests pass, every hand check above passes, idle memory and CPU are measured again and added to `docs/perf.md`, and Aditya has used the bar for a day with the volume keys and window dots. Next: write the Milestone 3 (Tray) plan.

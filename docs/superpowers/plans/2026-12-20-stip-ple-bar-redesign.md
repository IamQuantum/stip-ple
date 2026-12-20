# stip·ple bar redesign Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The bar becomes the design Aditya picked on 2026-12-20: a solid full-width strip with the Dot as a raised capsule, one-colour app icons on the left (the focused window shows its app name), exact numbers in every Pulse with a smooth resize, and Wi-Fi, battery and date on the right.

**Architecture:** The bar window already spans the monitor; it gets a solid `--ink-panel` background instead of floating pills. Window icons are read in Rust (the window's own icon, converted to a PNG data URL, cached per executable) and drawn in the UI as a CSS mask so they take the ink's text colour. Network state comes from WinRT `NetworkInformation` events and power from the existing `WM_POWERBROADCAST` handler: nothing polls.

**Tech Stack:** Tauri 2 · Rust (`windows` 0.62, `png`, `base64`) · Svelte 5 + TypeScript · Vitest.

**Spec:** `docs/superpowers/specs/2026-12-20-stip-ple-design.md` (Look and behaviour). Approved design: artboard "4 · The chosen bar" on https://claude.ai/artifact/VNkYcsQQvBx2YiEZFW5rkH (open the Tweaks button to switch inks).

## Global Constraints

- Never add AI attribution anywhere. Aditya makes the commits; plain one-line messages, no trailers.
- Colours only from `inks.json` through `--ink-*` CSS variables. No hex values in `.svelte` files.
- Fonts: Doto (`'ROND' 100`) for numbers and the time, Space Mono for labels, Inter for names.
- About 80 MB RAM and near-zero idle CPU; nothing polls while nothing changes.
- Primary monitor only, Windows 11 only.
- Motion is off under `prefers-reduced-motion: reduce`.
- Start from a branch `stip-ple-bar-redesign` cut after Milestone 2 is committed.

## Decided in the design review (2026-12-20)

| Part | Decision |
| --- | --- |
| Bar | Full width, `--ink-panel` background, 1px `--ink-border` line along the bottom. |
| Dot | Capsule 34px tall, `--ink-chip` background, 1px `--ink-border` outline (light inks have almost no chip/panel contrast, 1.07–1.10, so the outline is what keeps it visible). |
| Pulse | Short label (`VOL`, `BRI`, `CHG`) in Space Mono 11px `--ink-sub`, the dot row or ring, then the exact value in Doto 900 20px (`42`, `MUTE`, `80`). |
| Resize | The Dot's width animates 280 ms `cubic-bezier(.2,.8,.2,1)`. The outgoing content fades out in 140 ms; the incoming one fades in after a 160 ms delay. |
| Left | One-colour icon per window (16px, `--ink-sub`). The focused window is a `--ink-chip` capsule with its icon and app name (Inter 500 12px, `--ink-text`), max 160px with an ellipsis. Width change animates like the Dot. At most 12 windows plus `+N`. Hover and screen readers get the full window title. |
| Right | Wi-Fi/Ethernet/no-network glyph, `BAT 80%` (hidden without a battery), date `SUN 20 DEC`, all Space Mono 12px. Volume and brightness show only in the Pulse. The tray arrow and Background apps menu are Milestone 3. |

## Review Focus

1. **A hung app** → fetching its icon never freezes the bar: `WM_GETICON` goes through `SendMessageTimeoutW` with `SMTO_ABORTIFHUNG`, 50 ms. Checked in Task 2's review step (a hung window can't be produced in a unit test).
2. **An app with no icon** (some console and UWP windows) → a generic window glyph, never an empty gap. Test in Task 3.
3. **Switching ink while running** → every bar colour follows, because none is hard-coded. Check in Tasks 1, 3, 4: `grep -nE "#[0-9a-fA-F]{3,8}\b" src/bar` finds nothing.
4. **Wi-Fi drops or airplane mode** → the right side changes within a second, from the WinRT event, without polling. Test in Task 4.
5. **Pressing the volume key fast** → the Dot resizes once to the Pulse width and the number follows each press, with no jitter between widths. Test in Task 1 (the Pulse stays and only the number changes).

---

### Task 1: Full-width bar, Dot capsule, exact numbers and smooth resize

**Files:**
- Modify: `src/bar/Bar.svelte`, `src/bar/Dot.svelte`, `src/bar/Pulse.svelte`, `src/bar/ChargeRing.svelte` (size only), `src/bar/Dot.test.ts`

**Interfaces:**
- Consumes: `createPulse`, `Pulse` (`src/lib/pulse.ts`), events `volume`, `brightness`, `charging` (Milestone 2).
- Produces: nothing new for later tasks; `Bar.svelte` keeps `.left` and gains `.right` as a flex row for Task 4.

- [ ] **Step 1: Write the failing tests** in `Dot.test.ts`:
  - `test('a volume Pulse shows the exact level')`: emit `volume {level: 42, muted: false}` → `screen.getByText('42')` exists and the label `VOL` exists.
  - `test('a muted Pulse says MUTE')`: emit `{level: 42, muted: true}` → `getByText('MUTE')`.
  - `test('a charging Pulse shows the battery level')`: emit `charging 64` → `getByText('64')`.
  - `test('fast presses keep one Pulse and update the number')`: emit 42, advance 500 ms, emit 44 → exactly one element with `aria-label` starting `Volume`, text `44`; after 2000 ms more the time is back.
  - `test('while pulsing the time is hidden from screen readers')`: the time layer has `aria-hidden="true"` during a Pulse and not after.
- [ ] **Step 2: Run** `npm test -- Dot` → the five new tests FAIL.
- [ ] **Step 3: Implement.**
  - `Pulse.svelte`: label `VOL`/`BRI`/`CHG`, then row or ring, then the value (`MUTE` when muted, else `Math.round(level)`); keep the existing `aria-label` texts.
  - `Dot.svelte`: render both layers at once, absolutely positioned (the time layer and the Pulse layer), and cross-fade with opacity and the delays from the table. Set the Dot's `width` in px from the active layer's `scrollWidth` plus padding (16px each side, 24px when hovering), read in an `$effect` that runs when `pulse` or `hovering` changes. Transition `width 280ms cubic-bezier(.2,.8,.2,1)`. Capsule height 34px, `--ink-chip` background, 1px `--ink-border`, radius 17px. A `@media (prefers-reduced-motion: reduce)` block removes both transitions.
  - `ChargeRing.svelte`: shrink to 28px so it fits the 34px capsule (dot radius 11px).
  - `Bar.svelte`: `--ink-panel` background, `border-bottom: 1px solid var(--ink-border)`, padding `0 10px`; `.right` is `display: flex; justify-content: flex-end`.
- [ ] **Step 4: Run** `npm test` and `npm run check` → all pass. Run `grep -nE "#[0-9a-fA-F]{3,8}\b" src/bar` → no output.
- [ ] **Step 5: Verify by hand** with `npm run tauri dev`: volume keys grow the Dot smoothly and show the number; the time comes back smoothly; switch `DEFAULT_INK` to `paper` once and confirm the capsule is visible, then switch back.
- [ ] **Step 6: Commit.** `git add -A && git commit -m "Full-width bar and exact numbers in the Pulse"`

### Task 2: Window icons and app names (Rust)

**Files:**
- Create: `src-tauri/src/icons.rs`
- Modify: `src-tauri/src/window_list.rs`, `src-tauri/src/lib.rs`, `src-tauri/Cargo.toml` (`png = "0.18"`, `base64 = "0.23"`, both already in `Cargo.lock`; features `Win32_Storage_FileSystem`, `Win32_Graphics_Gdi`), `docs/known-limits.md`

**Interfaces:**
- Consumes: `WinDot` and the window list (Milestone 2, Task 2).
- Produces: `WinDot { id: isize, title: String, app: String, focused: bool }`; command `window_icon(id: isize) -> Option<String>` returning a `data:image/png;base64,…` URL; `pub fn app_name(description: Option<&str>, exe_path: &str) -> String`; `pub fn icon_rgba(bgra: &[u8], and_mask: Option<&[u8]>, width: u32, height: u32) -> Vec<u8>`.

- [ ] **Step 1: Write the failing tests** in `icons.rs`:
  - `app_name(Some("Visual Studio Code"), r"C:\x\Code.exe") == "Visual Studio Code"`; `app_name(None, r"C:\x\WindowsTerminal.exe") == "WindowsTerminal"`; `app_name(Some("  "), r"C:\x\foo.exe") == "foo"`.
  - `icon_rgba`: a 1×2 BGRA input `[1,2,3,200, 4,5,6,0]` with no mask → `[3,2,1,200, 6,5,4,0]`; an all-zero-alpha input with mask bits `0b01000000` (first pixel opaque, second transparent, rows padded to 32 bits) → alphas `255, 0`.
  - `live_icon_for_a_real_window`: returns early when no window is listed; otherwise at least one listed window gives `Some(url)` starting with `data:image/png;base64,`.
- [ ] **Step 2: Run** `cargo test icons` → FAIL.
- [ ] **Step 3: Implement.**
  - App name: process path via `QueryFullProcessImageNameW`, description via `GetFileVersionInfoW` + `VerQueryValueW` (`\StringFileInfo\<lang><codepage>\FileDescription`, first translation), then `app_name`. Cache by exe path in a `Mutex<HashMap<String, String>>`.
  - Icon: `SendMessageTimeoutW(WM_GETICON, ICON_BIG)` then `ICON_SMALL2`, with `SMTO_ABORTIFHUNG` and 50 ms; then `GetClassLongPtrW(GCLP_HICON)` then `GCLP_HICONSM`. `GetIconInfo` + `GetDIBits` (32-bit top-down) for colour and mask, `icon_rgba`, encode with `png`, `base64` standard. Cache the URL by exe path. Free the bitmaps from `GetIconInfo`.
  - `window_icon` is a sync command (main thread; the window list lives there).
  - `docs/known-limits.md`: icons that are a solid square become a square silhouette; Store (UWP) apps may show the generic glyph because their window belongs to `ApplicationFrameHost`.
- [ ] **Step 4: Run** `cargo test` and `cargo clippy` → pass, no warnings.
- [ ] **Step 5: Verify by hand:** the app names look right for Terminal, VS Code, the browser and Files. A hung window can't be produced on demand, so confirm in review that every `WM_GETICON` call goes through `SendMessageTimeoutW` with `SMTO_ABORTIFHUNG` and 50 ms.
- [ ] **Step 6: Commit.** `git add -A && git commit -m "Read window icons and app names"`

### Task 3: One-colour icons on the left

**Files:**
- Create: `src/bar/WindowIcons.svelte`, `src/bar/WindowIcons.test.ts`
- Delete: `src/bar/WindowDots.svelte`, `src/bar/WindowDots.test.ts` (replaced; ask Aditya before deleting, per CLAUDE.md)
- Modify: `src/bar/Bar.svelte`, `src/lib/ipc.ts` (`WinDot.app`, `windowIcon(id): Promise<string | null>`), `docs/superpowers/specs/2026-12-20-stip-ple-design.md` (Left row: "One-colour app icon per open window; the focused one shows its app name.")

**Interfaces:**
- Consumes: `window_icon`, `WinDot.app` (Task 2); `listWindows`, `focusWindow`, `onWindows` (Milestone 2).
- Produces: nothing for later tasks.

- [ ] **Step 1: Write the failing tests** (mock `invoke` by command, as `TogglesTile.test.ts` does):
  - `shows one button per window, labelled with its title`: three windows → three buttons whose accessible names are the titles.
  - `the focused window shows its app name`: focused `{app: 'Terminal'}` → `getByText('Terminal')`; unfocused app names are not in the document.
  - `icons are drawn as a mask of the app's own icon`: `window_icon` returns `data:image/png;base64,AAA` → that button's icon element's `style` contains `mask-image: url("data:image/png;base64,AAA")` (or `url(data:…)`, as jsdom serialises it).
  - `a window without an icon gets the generic glyph`: `window_icon` returns `null` → the button contains an `svg`.
  - `more than twelve windows show +N`: 15 windows → 12 buttons and the text `+3`.
  - `clicking focuses the window`: click → `invoke('focus_window', { id })`.
- [ ] **Step 2: Run** `npm test -- WindowIcons` → FAIL.
- [ ] **Step 3: Implement** `WindowIcons.svelte` from the table: icons fetched once per window id (a `Map` in the component; Rust caches per exe), `mask-image` + `background: currentColor`, focused capsule with name and width transition, reduced-motion off switch. Use it in `Bar.svelte`.
- [ ] **Step 4: Run** `npm test`, `npm run check`, the hex `grep` → pass, no output.
- [ ] **Step 5: Verify by hand:** you can tell Terminal, VS Code, the browser and Files apart without hovering; clicking switches and the name capsule moves smoothly.
- [ ] **Step 6: Commit.** `git add -A && git commit -m "One-colour window icons with the focused app's name"`

### Task 4: Wi-Fi, battery and date on the right

**Files:**
- Create: `src-tauri/src/network.rs`, `src/bar/Status.svelte`, `src/bar/Status.test.ts`
- Modify: `src-tauri/src/lib.rs` (emit `"power"` on every `PBT_APMPOWERSTATUSCHANGE`, beside `"charging"`), `src-tauri/src/meters.rs` (command `get_power`), `src-tauri/Cargo.toml` (feature `Networking_Connectivity`), `src/lib/clock.ts`, `src/lib/clock.test.ts`, `src/lib/ipc.ts`, `src/bar/Bar.svelte`, the spec (Right row: "Wi-Fi, battery and date; the tray arrives in Milestone 3.")

**Interfaces:**
- Consumes: `meters::power() -> (Option<f64>, bool)`, `everyMinute` (`clock.ts`).
- Produces: `#[serde(rename_all = "kebab-case")] enum NetKind { Wifi, Ethernet, None }`; `pub fn net_kind(connected: bool, wlan: bool) -> NetKind`; commands `get_network() -> NetKind`, `get_power() -> Power { battery: Option<f64>, charging: bool }`; events `"network"` (NetKind) and `"power"` (Power); `formatDate(d: Date): string`.

- [ ] **Step 1: Write the failing tests.**
  - Rust: `net_kind(false, _) == NetKind::None`, `net_kind(true, true) == NetKind::Wifi`, `net_kind(true, false) == NetKind::Ethernet`.
  - `clock.test.ts`: `formatDate(new Date(2026, 11, 20)) === 'SUN 20 DEC'`; `formatDate(new Date(2027, 0, 4)) === 'MON 4 JAN'`.
  - `Status.test.ts`: with `get_network → 'wifi'` and `get_power → {battery: 80, charging: false}` it shows `BAT` with `80%`, the date, and an element labelled `Wi-Fi connected`; `get_power → {battery: null}` → no `BAT`; a `network` event `'none'` → label `No network`; a `power` event `{battery: 81}` → `81%`.
- [ ] **Step 2: Run** `cargo test network` and `npm test -- Status clock` → FAIL.
- [ ] **Step 3: Implement.** `get_network` reads `NetworkInformation::GetInternetConnectionProfile()`: none or `GetNetworkConnectivityLevel()` below `InternetAccess` → not connected; `IsWlanConnectionProfile()` → Wi-Fi. Register `NetworkInformation::NetworkStatusChanged` once in setup and emit `"network"` from it. `Status.svelte` from the table; three inline stroke glyphs (Wi-Fi arcs, Ethernet plug, crossed Wi-Fi) with `aria-label`s `Wi-Fi connected`, `Ethernet`, `No network`. The date refreshes with `everyMinute`.
- [ ] **Step 4: Run** `cargo test`, `cargo clippy`, `npm test`, `npm run check`, the hex `grep` → pass.
- [ ] **Step 5: Verify by hand:** airplane mode on → the right side shows "No network" within a second, off → Wi-Fi again; unplugging the charger leaves the percentage right; the date matches Windows.
- [ ] **Step 6: Commit.** `git add -A && git commit -m "Show Wi-Fi, battery and date on the right"`

---

**Done when:** all tests pass, every hand check passes, idle memory and CPU are measured again into `docs/perf.md` (the icon cache must not add more than a few MB), and the bar matches artboard 4 in Night and in Paper. Next: write the Milestone 3 (Tray) plan, which adds the arrow and the Background apps menu to the right side.

# stip·ple Milestone 1: Foundation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A real top app bar on the main screen that replaces the Windows taskbar, with the Dot opening the Sheet (four tabs), live Clock and Calendar Tiles, the seven Inks, and auto-start.

**Architecture:** One Tauri 2 app with two windows: `bar` (a full-width strip registered as a Windows app bar on the primary monitor) and `sheet` (a borderless popup shown under the Dot and hidden when it loses focus). Pure logic (geometry, calendar, dots, clock) lives in small tested modules; Win32 calls sit behind thin wrappers so the logic around them can be tested with mocks.

**Tech Stack:** Tauri 2, Rust (stable), `windows` crate, Svelte 5 + TypeScript + Vite, Vitest + @testing-library/svelte, `tauri-plugin-autostart`.

**Spec:** `docs/superpowers/specs/2026-12-20-stip-ple-design.md` (read it first). Roadmap: `docs/superpowers/plans/2026-12-20-stip-ple-roadmap.md`. Look: `docs/design/boards/02-final-mix-night-and-paper.png`, layout reference `docs/design/reference/final-mix.dc.html`, colours `docs/design/inks.json`.

## Global Constraints

- Windows 11 only (developed on 26H2, build 26300.9711). The bar shows on the **primary monitor only**, never on a second monitor.
- Budget: about 80 MB of RAM and near-zero CPU when idle. Nothing polls or redraws while nothing changes.
- Display name `stip·ple`; identifiers, folders, crate and package names `stip-ple` (Rust crate `stip_ple`).
- Fonts are bundled locally, never loaded from the internet: Doto (variable, `font-variation-settings: 'ROND' 100` so dots are round), Space Mono, Inter. No Nothing fonts, logos or name anywhere.
- Ink colours come only from `docs/design/inks.json` (copied to `src/lib/inks.json`); Night is the default.
- Time is 24-hour (`10:42`); the calendar week starts on Monday.
- Milestone 1 makes no network calls.
- **Commits are made by Aditya.** Never add `Co-Authored-By`, "Generated with Claude" or any AI attribution to commits, pull requests, code comments, the README or any file. Commit steps below are for Aditya to run (or for Claude to run only when he asks, with plain messages and no trailers).

## Review Focus

1. **The bar crashes, panics or is closed from Task Manager** → the Windows taskbar must come back. Covered by the guard and panic hook tests in Task 6, plus the `--restore-taskbar` flag.
2. **Explorer restarts** (Windows shows the taskbar again and drops app bars) → the bar re-registers and re-hides the taskbar. Test in Task 6.
3. **Display scaling of 125% or 150%** → the bar is 44 DIP tall at any scale and the Sheet stays centred under the Dot. Tests in Task 5.
4. **A second monitor is plugged in, unplugged, or made primary** → the bar moves to whichever monitor is primary and never appears on the other. Test in Task 5.
5. **Midnight and month changes** → the clock and calendar roll over without a restart. Tests in Task 3.

---

### Task 1: Scaffold the project

**Files:**
- Create: the Tauri app in the repository root (`src/`, `src-tauri/`, `package.json`, `vite.config.ts`), `src/test/setup.ts`, `src/lib/smoke.test.ts`
- Modify: `.gitignore` (already present; keep it)

**Interfaces:**
- Produces: `npm test` runs Vitest; `cargo test` (in `src-tauri`) runs Rust tests; `npm run tauri dev` starts the app.

- [ ] **Step 1: Generate the app in the repo root.** Run `npm create tauri-app@latest .` and choose: project name `stip-ple`, identifier `dev.adityabhatia.stip-ple`, frontend language TypeScript, package manager npm, UI template Svelte, flavour TypeScript. Keep the existing `docs/`, `README.md`, `CLAUDE.md`, `.gitignore`.
- [ ] **Step 2: Add test tooling.** `npm i -D vitest jsdom @testing-library/svelte @testing-library/jest-dom`; in `vite.config.ts` add `test: { environment: 'jsdom', setupFiles: ['src/test/setup.ts'] }`; `setup.ts` imports `@testing-library/jest-dom/vitest`; add `"test": "vitest run"` to `package.json`.
- [ ] **Step 3: Write `src/lib/smoke.test.ts`** with `test('runs', () => expect(1 + 1).toBe(2))`.
- [ ] **Step 4: Verify.** Run `npm test` → 1 passed. Run `cd src-tauri && cargo test` → ok. Run `npm run tauri dev` → the template window opens.
- [ ] **Step 5: Commit.** `git add -A && git commit -m "Scaffold Tauri 2 + Svelte app"`

### Task 2: Inks and fonts

**Files:**
- Create: `src/lib/inks.json` (copy of `docs/design/inks.json`), `src/lib/inks.ts`, `src/lib/inks.test.ts`, `src/styles/fonts.css`, `src/assets/fonts/*`

**Interfaces:**
- Produces: `type InkName = 'night'|'paper'|'lime'|'ember'|'cobalt'|'bloom'|'sage'`; `type Ink = Record<'panel'|'border'|'card'|'chip'|'text'|'sub'|'quiet'|'off'|'art'|'accent'|'onAccent', string>`; `const INKS: Record<InkName, Ink>`; `const DEFAULT_INK: InkName = 'night'`; `applyInk(name: InkName, el: HTMLElement): void` sets one CSS variable per key (`--ink-panel`, `--ink-accent`, …, `--ink-on-accent`). Every later component uses these variables, never raw hex.

- [ ] **Step 1: Write the failing tests** in `inks.test.ts`:
  - `INKS` has exactly the 7 names above, each with the 11 keys (ignore `page`).
  - `INKS.night.accent === '#FF3B30'`, `INKS.cobalt.accent === '#5CF2FF'`, `DEFAULT_INK === 'night'`.
  - `applyInk('lime', div)` → `div.style.getPropertyValue('--ink-accent') === '#C6FF3D'` and `--ink-on-accent` is `#141414`.
  - `applyInk('nope' as InkName, div)` falls back to Night (`--ink-accent` is `#FF3B30`).
- [ ] **Step 2: Run** `npm test -- inks` → FAIL (module not found).
- [ ] **Step 3: Implement `inks.ts`** reading `inks.json` (drop `_note` and `page`).
- [ ] **Step 4: Bundle fonts.** Put Doto (variable, must include the `ROND` axis; take the variable TTF from the google/fonts repository `ofl/doto` if the npm `@fontsource-variable/doto` package lacks `ROND`), Space Mono 400/700 and Inter variable in `src/assets/fonts/` with their OFL licence files; declare them in `fonts.css` with `@font-face` and set `font-variation-settings: 'ROND' 100` on a `.dots` class.
- [ ] **Step 5: Run** `npm test -- inks` → PASS.
- [ ] **Step 6: Commit.** `git commit -am "Add Inks and bundled fonts"` (add new files first).

### Task 3: Time, calendar and dot helpers

**Files:**
- Create: `src/lib/clock.ts`, `src/lib/calendar.ts`, `src/lib/dots.ts` and a `.test.ts` beside each

**Interfaces:**
- Produces:
  - `formatTime(d: Date): string` → `'HH:MM'`, 24-hour, zero-padded.
  - `msUntilNextMinute(d: Date): number` → milliseconds until the next `:00` second (1 to 60000).
  - `monthGrid(year: number, month0: number): (number | null)[]` → Monday-first cells, `null` before day 1 and after the last day, length a multiple of 7.
  - `type Dot = 'on' | 'off' | 'hot'`; `dotRow(total: number, lit: number, hotLast = false): Dot[]` (lit clamped to 0..total; when `hotLast` and lit > 0, the last lit dot is `'hot'`); `dotsForPercent(pct: number, total: number): number` → `Math.round(clamp(pct,0,100) / 100 * total)`.

- [ ] **Step 1: Write the failing tests:**
  - `formatTime(new Date(2026, 11, 20, 9, 5))` → `'09:05'`; `formatTime(new Date(2026, 11, 20, 23, 59))` → `'23:59'`.
  - `msUntilNextMinute(new Date(2026, 11, 20, 10, 42, 30, 250))` → `29750`; at exactly `:00.000` → `60000`.
  - `monthGrid(2026, 11)` (December 2026 starts on a Tuesday) → `[null, 1, 2, …]`, length 35, last non-null is 31.
  - `monthGrid(2026, 1)` (February 2026 starts on a Sunday) → six leading `null`s, then 1..28.
  - Rollover: `monthGrid` for the month of `new Date(2026, 11, 31, 23, 59, 59)` plus one second is January 2027 (`monthGrid(2027, 0)[4] === 1`, Jan 1 2027 is a Friday).
  - `dotRow(10, 4)` → 4 `'on'` then 6 `'off'`; `dotRow(10, 4, true)[3] === 'hot'`; `dotRow(5, 9)` → 5 `'on'`; `dotRow(5, -2)` → 5 `'off'`; `dotsForPercent(41, 10) === 4`; `dotsForPercent(150, 10) === 10`.
- [ ] **Step 2: Run** `npm test -- clock calendar dots` → FAIL.
- [ ] **Step 3: Implement the three modules.**
- [ ] **Step 4: Run** the same command → PASS.
- [ ] **Step 5: Commit.** `git add src/lib && git commit -m "Add clock, calendar and dot helpers"`

### Task 4: The Dot, the Sheet and the first Tiles (UI only)

**Files:**
- Create: `src/bar/Bar.svelte`, `src/bar/Dot.svelte`, `src/bar/main.ts`, `index.html` (bar entry); `src/sheet/Sheet.svelte`, `src/sheet/main.ts`, `sheet.html` (sheet entry); `src/tiles/ClockTile.svelte`, `src/tiles/CalendarTile.svelte`, `src/tiles/PlaceholderTile.svelte`; `src/lib/ipc.ts`; tests `src/bar/Dot.test.ts`, `src/sheet/Sheet.test.ts`
- Modify: `vite.config.ts` (two inputs: `index.html`, `sheet.html`)

**Interfaces:**
- Consumes: `INKS`, `applyInk` (Task 2); `formatTime`, `msUntilNextMinute`, `monthGrid`, `dotRow` (Task 3).
- Produces: `ipc.ts` exports `toggleSheet(): Promise<void>` → `invoke('toggle_sheet')` and `hideSheet(): Promise<void>` → `invoke('hide_sheet')` (Rust side in Task 5). Tab ids: `'home' | 'phone' | 'notes' | 'claude'`.

Look: copy the layout, spacing and sizes from `docs/design/reference/final-mix.dc.html`, but every colour as an `--ink-*` variable. Home shows Clock and Calendar Tiles live; Weather, Now playing, System and Toggles are `PlaceholderTile`s with their final size and title. Phone, Notes and Claude tabs show placeholders. The Ask Claude bar is drawn but disabled.

- [ ] **Step 1: Write the failing tests** (mock `@tauri-apps/api/core` with `vi.mock`):
  - `Dot.test.ts`: clicking the Dot calls `invoke('toggle_sheet')` once; `mouseenter` adds the class `hovering` and calls nothing; the Dot shows `formatTime(now)`.
  - `Sheet.test.ts`: opens on the Home tab (`aria-selected="true"` on Home); clicking Notes selects Notes and hides Home's Tiles; pressing Escape calls `invoke('hide_sheet')`; the Calendar Tile for 20 Dec 2026 (fake timers) marks `20` with `aria-current="date"`; advancing fake time from `23:59:30` past midnight updates the Clock Tile to `00:00` without remounting.
- [ ] **Step 2: Run** `npm test -- Dot Sheet` → FAIL.
- [ ] **Step 3: Implement the components.** Clock and calendar schedule their next update with `setTimeout(…, msUntilNextMinute(now))`, never a per-second interval (the seconds dot row in the Clock Tile updates only while the Sheet is visible). The hover effect is CSS only (a 150 ms stretch of the Dot).
- [ ] **Step 4: Run** `npm test` → all PASS.
- [ ] **Step 5: Commit.** `git add -A && git commit -m "Add Dot, Sheet and Clock/Calendar Tiles"`

### Task 5: Bar window as a Windows app bar, and the Sheet window

**Files:**
- Create: `src-tauri/src/geometry.rs`, `src-tauri/src/appbar.rs`, `src-tauri/src/sheet.rs`
- Modify: `src-tauri/src/lib.rs`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` (add `windows` with features `Win32_Foundation`, `Win32_UI_Shell`, `Win32_UI_WindowsAndMessaging`, `Win32_Graphics_Gdi`)
- Test: unit tests inside `geometry.rs`

**Interfaces:**
- Consumes: frontend calls `toggle_sheet` and `hide_sheet` (Task 4).
- Produces:
  - `geometry.rs`: `#[derive(Clone, Copy, Debug, PartialEq)] pub struct Rect { pub left: i32, pub top: i32, pub right: i32, pub bottom: i32 }`; `pub struct Monitor { pub rect: Rect, pub primary: bool, pub scale: f64 }`; `pub const BAR_HEIGHT_DIP: f64 = 44.0`; `pub const SHEET_WIDTH_DIP: f64 = 1040.0`; `pub const SHEET_HEIGHT_DIP: f64 = 640.0`; `pub const SHEET_GAP_DIP: f64 = 8.0`; `pub fn primary(monitors: &[Monitor]) -> Option<&Monitor>`; `pub fn bar_rect(m: &Monitor) -> Rect`; `pub fn sheet_rect(bar: &Rect, scale: f64) -> Rect`.
  - `appbar.rs`: `pub fn register(hwnd: HWND, rect: Rect) -> windows::core::Result<Rect>` (ABM_NEW, then ABM_QUERYPOS / ABM_SETPOS on edge ABE_TOP; returns the rect Windows granted) and `pub fn unregister(hwnd: HWND)` (ABM_REMOVE).
  - Tauri commands `toggle_sheet` and `hide_sheet` in `sheet.rs`.

- [ ] **Step 1: Write the failing tests** in `geometry.rs`:
  - `bar_rect` on a 1920×1080 monitor at scale 1.0 at (0,0) → `Rect { left: 0, top: 0, right: 1920, bottom: 44 }`; at scale 1.5 → bottom `66`; a monitor at `left: -2560` keeps its own left and right.
  - `primary` picks the monitor with `primary: true` from two; returns `None` for an empty list.
  - `sheet_rect` for the 1920-wide bar at scale 1.0 → width 1040, centred (`left: 440`), `top: 52`; at scale 1.25 on a 2560-wide bar → width 1300, `left: 630`, `top` = bar bottom + 10.
- [ ] **Step 2: Run** `cargo test geometry` → FAIL.
- [ ] **Step 3: Implement `geometry.rs`** (round DIP × scale to the nearest pixel).
- [ ] **Step 4: Run** `cargo test geometry` → PASS.
- [ ] **Step 5: Wire the windows.** In `tauri.conf.json` define `bar` (`index.html`, decorations false, transparent, alwaysOnTop, skipTaskbar, resizable false) and `sheet` (`sheet.html`, same flags, `visible: false`). In `lib.rs` setup: read monitors, take `primary`, place `bar` at `bar_rect`, call `appbar::register`; on `sheet` focus lost call `hide`. Re-run placement on Tauri's scale-factor-changed and when the monitor list changes (Review Focus 3 and 4). Call `appbar::unregister` on exit.
- [ ] **Step 6: Verify by hand:** `npm run tauri dev` → the bar spans the top of the main screen; maximise a window, its title bar starts below the bar; click the Dot → the Sheet appears centred below it; click the desktop → it hides; press Esc in the Sheet → it hides. Change display scale to 125% → bar and Sheet resize correctly. With a second monitor connected, the bar appears only on the primary one.
- [ ] **Step 7: Commit.** `git add -A && git commit -m "Register bar as a top app bar and add the Sheet window"`

### Task 6: Hide the Windows taskbar, always safely

**Files:**
- Create: `src-tauri/src/taskbar.rs`
- Modify: `src-tauri/src/lib.rs`, `src-tauri/src/main.rs`

**Interfaces:**
- Produces:
  - `pub trait TaskbarApi { fn set_visible(&self, visible: bool); }`
  - `pub struct Win32Taskbar;` implements it for the **primary** taskbar only (`FindWindowW("Shell_TrayWnd")`, `ShowWindow` hide/show); a second monitor's taskbar is left alone.
  - `pub struct TaskbarGuard<T: TaskbarApi> { api: T }` with `pub fn new(api: T) -> Self` (hides) and `Drop` (shows).
  - `pub fn on_taskbar_created<T: TaskbarApi>(api: &T)` (hides again; called when Explorer broadcasts the `TaskbarCreated` message, after `appbar::register` is re-run).
  - `pub fn install_panic_restore()` (panic hook that shows the taskbar before the default hook runs).
  - `pub fn wants_restore(args: &[String]) -> bool` (true when `--restore-taskbar` is present).

- [ ] **Step 1: Write the failing tests** with a mock `TaskbarApi` that records calls in a `RefCell<Vec<bool>>`:
  - `TaskbarGuard::new(mock)` records `[false]`; dropping it records `[false, true]`.
  - A panic inside `std::panic::catch_unwind` while a guard is alive still records `true` last.
  - `on_taskbar_created(&mock)` records `[false]`.
  - `wants_restore(&["stip-ple".into(), "--restore-taskbar".into()])` is true; with no flag, false.
- [ ] **Step 2: Run** `cargo test taskbar` → FAIL.
- [ ] **Step 3: Implement `taskbar.rs`.** In `main.rs`, if `wants_restore` then show the taskbar and exit without starting the app. In `lib.rs`, create the guard after the bar registers, call `install_panic_restore()` first, and listen for `RegisterWindowMessageW("TaskbarCreated")` on the bar window (subclass its window procedure) to call `appbar::register` then `on_taskbar_created`.
- [ ] **Step 4: Run** `cargo test taskbar` → PASS.
- [ ] **Step 5: Verify by hand:** start the app → the taskbar disappears. Quit normally → it returns. Restart Explorer from Task Manager while the app runs → the taskbar flashes back, then hides again and the bar keeps its space. End the app from Task Manager → run `stip-ple --restore-taskbar` (or restart Explorer) → the taskbar returns.
- [ ] **Step 6: Commit.** `git add -A && git commit -m "Hide the Windows taskbar with guaranteed restore"`

### Task 7: Auto-start and the idle budget

**Files:**
- Modify: `src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`, `src-tauri/capabilities/default.json`, `package.json`
- Create: `docs/perf.md`

**Interfaces:**
- Consumes: everything above.
- Produces: the app enables auto-start on its first launch; `docs/perf.md` records the measured idle memory.

- [ ] **Step 1: Add `tauri-plugin-autostart`** (Rust and npm sides, permission in the capability file); on setup, if autostart is not enabled, enable it once.
- [ ] **Step 2: Build a release:** `npm run tauri build`.
- [ ] **Step 3: Verify auto-start:** run the installed app once, sign out and back in → the bar is there.
- [ ] **Step 4: Measure idle memory:** with the Sheet closed for 60 seconds, run in PowerShell `Get-Process stip-ple, msedgewebview2 | Where-Object { $_.MainWindowTitle -ne '' -or $_.ProcessName -eq 'stip-ple' } | Measure-Object WorkingSet64 -Sum` (or sum the WebView2 processes that belong to stip-ple in Task Manager's "Details" view). Record the number and the date in `docs/perf.md`. Target: about 80 MB. CPU in Task Manager should read 0% while idle.
- [ ] **Step 5: Commit.** `git add -A && git commit -m "Auto-start and record idle memory"`

---

**Done when:** all tests pass, the manual checks in Tasks 5 to 7 pass, and Aditya has used the bar for a day without the taskbar going missing. Next: write the Milestone 2 plan from the roadmap.

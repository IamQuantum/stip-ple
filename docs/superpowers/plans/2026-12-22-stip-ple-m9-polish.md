# Milestone 9: Polish and Release Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** stip·ple 1.0: a settings page, a pill that shows what Aditya wants, Mood, sounds, the startup animation, its own icon, and a README and installer fit to publish.

**Architecture:** Every choice is a row in `kv`, read as one `Settings` value and sent to both windows by one `settings` event. The pill, the tabs, Mood and sounds only follow that value.

**Tech Stack:** Rust, Svelte 5, Vitest. No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-20-stip-ple-design.md` (Settings, Identity, Mood, Other identity pieces, Goals).

## Global Constraints

- Colours only from `inks.json` through `--ink-*`; Mood replaces only the accent and the colour on it.
- Nothing polls. The one exception: with weather in the pill turned on, one request every 30 minutes.
- Sounds and Mood are off at first. With nothing changed in settings, the app looks as it does now.
- No Nothing or Claude logo or font anywhere, the README and GIF included.
- The GIF and pictures use sample content: no real notes, messages, network names or files.

## Facts found (2026-12-22)

- Memory of the installed build, in use for a while: 162 MB private, 0.03 s of CPU in 30 s. The target was 80 MB; Milestone 1 alone took 119 MB. WebView2 is most of it.
- The Windows taskbar has no process of its own: it is part of `explorer.exe` (326 MB here with the desktop and open folders), which keeps running under stip·ple. So stip·ple is **added** memory, and "lighter than the taskbar" can't be shown. The README says so plainly.
- Covers from YouTube allow reading their pixels (`Access-Control-Allow-Origin: *`); other players' covers arrive as data. So the page can find the colour itself.
- The app icon is still Tauri's own.
- The README says MIT, but there is no `LICENSE` file.
- Nothing in the app quits it; only Alt+F4 on the bar does.

## Review Focus

1. All pill parts off, or a tab turned off while it is open: the time always stays; the Sheet goes to Home. Task 1 `Home and the time can't be turned off`.
2. A search shortcut another program already has: the old one stays and the page says so. Task 1 `a_taken_shortcut_keeps_the_old_one`.
3. A grey, black or very dark cover: the Ink's own accent. Task 3 `a colourless cover changes nothing`.
4. A cover colour that can't be seen on the Ink: lightened or darkened to 3:1. Task 3 `the accent can be seen in every Ink`.
5. Starting while another app is full screen, or a slow start: the animation never delays the bar or a click on it. Task 5 `the bar works during the animation`.

---

### Task 1: Settings page

**Files:** Create `src-tauri/src/settings.rs`, `src/sheet/Settings.svelte` and its test; modify `lib.rs`, `ipc.ts`, `Sheet.svelte`.

**Interfaces — produces:** `Settings { pill: { song, phone, weather, battery }, tabs: { phone, notes, claude }, mood, sounds, lyrics, shortcut: "alt-space" | "ctrl-space" | "off" }`; commands `settings()`, `settings_set(settings) -> Result<Settings, String>`, `autostart()`, `autostart_set(on)`, `quit()`; event `settings`. Defaults: song and phone dots on, weather and battery off, all tabs on, the rest off, `alt-space`.

- [x] **Step 1: Failing tests.** Rust: `missing_or_damaged_settings_are_the_defaults`, `a_new_setting_keeps_the_others`, `a_taken_shortcut_keeps_the_old_one`. Page: a gear beside the Ink's name opens Settings in place of the tiles, Esc or Back leaves; each switch saves at once; `Home and the time can't be turned off`; a tab turned off disappears; Quit asks `Quit stip·ple? The Windows taskbar comes back.` before it quits.
- [x] **Step 2–4:** fail, implement, all green. **Step 5:** Snapshot.

### Task 2: The pill's parts

**Files:** Modify `src/bar/Dot.svelte` and its test, `weather.rs`.

- [x] Failing tests: each part shows only when on; weather is `22°` after the time; battery is `80%`, and `Status.svelte` then leaves its own out; the pill's width follows; no weather request while its part is off, one each 30 minutes while on, none while the bar is hidden. Implement, green, snapshot.

### Task 3: Mood

**Files:** Create `src/lib/mood.ts` and its test; modify `inks.ts`.

**Interfaces — produces:** `coverAccent(pixels: Uint8ClampedArray, ink: Ink): { accent, onAccent } | null`: the strongest saturated hue of a 24×24 copy of the cover.

- [x] Failing tests: a red cover gives a red accent; `a colourless cover changes nothing`; `the accent can be seen in every Ink` (3:1 on `card`, `onAccent` 4.5:1 on it, for twelve hues and seven Inks); turned off, stopped or a song without a cover: the Ink's own accent. Implement, green, snapshot.

### Task 4: Sounds

**Files:** Create `src-tauri/src/sound.rs`; modify the places that send Pulses and toggles.

- [x] Failing tests: `a_click_is_a_short_quiet_wave` (made in code, under 40 ms, peak under a fifth of full), `silent_unless_turned_on`, `not_for_every_volume_step` (one click per Pulse, not per change). Played with Windows' `PlaySoundW` from memory. Implement, green, snapshot.

### Task 5: Startup animation and icon

**Files:** Create `src/bar/Startup.svelte` and its test, `docs/design/icon.svg`; replace `src-tauri/icons/*` with `npx tauri icon`.

- [x] Icon: 3×3 round dots in Night's text colour on its panel colour, the middle one in the accent.
- [x] Failing tests: dots fill the bar from the centre outwards and are gone within 900 ms, the red middle dot last; `the bar works during the animation`; it plays once per start. CSS only, no timer left. Implement, green, snapshot.

### Task 6: Memory, README, release

- [x] Try WebView2's low memory target while the Sheet is hidden (`MemoryUsageTargetLevel`). Keep it only if it saves 10 MB or more and opening stays under 160 ms. Record both numbers in `docs/perf.md`.
- [x] `LICENSE` (MIT, Aditya Bhatia, 2026). README: what it does now, a GIF, all seven Inks, install steps, what needs setting up (KDE Connect, Google, Claude Code), what goes to the internet, the measured memory next to Explorer's with the plain note above, and known limits.
- [x] Version 1.0.0; run every live test; one full hand check of the installed build; the installer.
- [ ] Only after Aditya's yes: a GitHub release `v1.0.0` with the installer. The installer is not signed, so Windows SmartScreen warns once; the README says how to go on.

## Left out

The accent as a free choice (the Inks and Mood cover it), light or dark following Windows, automatic updates, and code signing.

## Changes made while building

- Settings are flat (`pillSong`, `tabPhone`, …) and lyrics keep their own button, so they are not in `Settings`.
- `settings_set` answers with nothing or the reason it refused; the new values arrive with the `settings` event.
- Two quick changes lost the first one (found by hand). Saves now wait for each other.
- Mood keeps only the hue of the cover and starts from a bright version of it: averages looked dull.
- The low memory target saved nothing and was left out.
- The README pictures come from the real pages with a made-up backend.
- After Aditya's hand check: a second copy could start and play over the first, so only one may run now; the click was too short and quiet to hear (now 70 ms, up to 0.6 of full); the bar shows only after the red dot is gone.
- Asked for by Aditya after trying it: a volume, three sounds and a choice of when they play; the Home tab leaves the music view; a tray icon's menu opens over the flyout, which stays; an app known by its GUID (Discord) keeps its icon after it restarts.

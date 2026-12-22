# Milestone 9a: Themes, Weather and Lyrics Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** All seven Inks can be chosen from the Sheet, the Weather tile shows real weather, and one line of lyrics can show under the song.

**Architecture:** The choices (Ink, place, lyrics on or off) are rows in the `kv` table. Rust reads and writes them and tells both windows through an `ink` event; the pages set the `--ink-*` variables with the existing `applyInk`. Weather and lyrics are fetched by Rust with the existing `http::get`, only while the Sheet is open.

**Tech Stack:** Rust, Svelte 5, Vitest. No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-20-stip-ple-design.md` (Inks, Weather card, "An optional single lyrics line under the song, off by default", Internet calls).

**Order:** themes first, because Aditya asked for them. This takes the Inks out of Milestone 9; the settings page, Mood, sounds, startup animation and README stay there.

## Global Constraints

- Colours only from `inks.json` through `--ink-*`. Night is the default.
- Nothing polls. No internet call while the Sheet is closed.
- Weather sends only the typed place name, then its coordinates, to Open-Meteo. Windows' location is not used. Lyrics send the song's title, artist and length to LRCLIB, and only while lyrics are on.
- Places and songs never appear in logs or errors.
- Text is at least 4.5:1 against what is behind it, in every Ink.

## Facts found (2026-12-22)

- No colour is written directly in any component, so an Ink changes everything at once.
- Contrast, measured: normal text is fine in every Ink. The accent as **text** is not: Sage 2.2, Ember 3.3, Paper 4.3. Error messages use it (Claude, Clipboard, Note, Phone and To-do tiles). As a dot or an icon it is fine.
- Open-Meteo, no account:
  `https://geocoding-api.open-meteo.com/v1/search?name=<place>&count=5` → `results[]{name, admin1, country, latitude, longitude}`; `results` is missing when nothing matches.
  `https://api.open-meteo.com/v1/forecast?latitude=&longitude=&current=temperature_2m,weather_code&daily=temperature_2m_max,temperature_2m_min&forecast_days=1&timezone=auto` → `current.temperature_2m`, `current.weather_code`, `daily.temperature_2m_max[0]`, `daily.temperature_2m_min[0]`.
- LRCLIB, no account: `https://lrclib.net/api/get?artist_name=&track_name=&duration=<seconds>` → `syncedLyrics` with lines like `[00:06.04]Hello, it's me`, or null; 404 when unknown.

## Review Focus

1. The chosen Ink at startup: the bar must not flash Night first. Task 1 `the first paint has the chosen Ink`.
2. An Ink name in the file that no longer exists: Night. Task 1 `an unknown Ink is Night`.
3. No internet, or an old answer: the last weather stays with its time, never an empty tile. Task 2 `keeps the last weather`.
4. A place name with spaces, accents or `&`: Task 2 `place_names_are_escaped`.
5. A song with no timed lyrics, or one that changes while its lyrics are on the way: no line, and never the last song's. Task 3 `late lyrics are dropped`.

---

### Task 1: The seven Inks

**Files:** Modify `src-tauri/src/store.rs`, `src-tauri/src/lib.rs`, `src/lib/ipc.ts`, `src/lib/inks.ts`, `src/bar/main.ts`, `src/sheet/main.ts`, `src/sheet/Sheet.svelte`, and the `.problem`/message styles of the five tiles above; create `src/sheet/InkPicker.svelte` and its test.

**Interfaces — produces:**
- Rust: `store::setting(key: &str) -> String` and `store::set_setting(key: &str, value: &str)` (these replace `session` and `set_session`, whose key becomes an argument); commands `ink() -> String`, `ink_set(name)` (saves, emits `ink`).
- `inks.ts`: `startInk(): Promise<void>` asks for the Ink, applies it, then follows `ink` events; a failure or unknown name gives Night. Both `main.ts` files mount after it.

- [x] **Step 1: Failing tests.** Rust: `settings_are_kept_apart`. `inks.test.ts`: `the first paint has the chosen Ink` (variables are Paper's when `startInk` resolves), `an unknown Ink is Night`, `follows a change made in the other window`, `text can be read in every Ink` (`text`, `sub`, `quiet` on `panel`, `card`, `chip`: at least 4.5; `quiet` on Night's and Lime's `chip` measures 4.5). `InkPicker.test.ts`: the label `NIGHT INK` is a button; it opens seven radio buttons named `Night` to `Sage`; choosing `Lime` calls `ink_set` and marks it; Esc closes the row and not the Sheet.
- [x] **Step 2:** run, see them fail. **Step 3: Implement.** The row opens in the Sheet's head beside the tabs: seven 24 px circles, half `panel`, half `accent`, a ring on the chosen one. Error messages become `--ink-text` with an accent dot before them.
- [x] **Step 4:** `npm test`, `npm run check`, `cargo test --offline`. **Step 5:** a photo of the bar, all four tabs, Seek and the tray flyout in each Ink; fix what can't be read. Snapshot.

### Task 2: Weather

**Files:** Create `src-tauri/src/weather.rs`, `src/tiles/WeatherTile.svelte` and its test; modify `lib.rs`, `ipc.ts`, `Sheet.svelte`; delete `PlaceholderTile.svelte`, which nothing uses after this.

**Interfaces — produces:** `Weather { place, now: i32, high: i32, low: i32, sky: &'static str, at: String }`; `Place { name, region, lat, lon }`; commands `weather() -> Result<Option<Weather>, String>` (None: no place chosen), `weather_places(name) -> Result<Vec<Place>, String>`, `weather_set(place: Place)`. An answer is kept for 30 minutes.

- [x] **Step 1: Failing tests.** Rust, on saved answers: `reads_an_answer`; `every_code_has_a_word` (0 `Clear`, 1–2 `Partly cloudy`, 3 `Cloudy`, 45–48 `Fog`, 51–57 `Drizzle`, 61–67 and 80–82 `Rain`, 71–77 and 85–86 `Snow`, 95–99 `Storm`, others empty); `place_names_are_escaped`; `no_match_is_an_empty_list`; `minus_nothing_is_zero` (-0.4 shows 0). Page: no place shows a field `Your city`, Enter lists matches with region, a click saves; weather shows the temperature in Doto, the word, high and low; `keeps the last weather` with its time when a refresh fails; the place name is a button that changes it.
- [x] **Step 2–4:** fail, implement, all green; one ignored live test for London. **Step 5:** Snapshot.

### Task 3: One line of lyrics

**Files:** Create `src-tauri/src/lyrics.rs`, `src/lib/lyrics.ts` with its test; modify `NowPlayingTile.svelte` and its test, `lib.rs`, `ipc.ts`.

**Interfaces — produces:** commands `lyrics(title, artist, duration) -> Result<Vec<(f64, String)>, String>` (empty: none; the last song's answer is kept), `lyrics_on() -> bool`, `lyrics_set(on)`; `lineAt(lines, position): string`.

- [x] **Step 1: Failing tests.** Rust: `reads_timed_lines` (`[01:02.50]x` is 62.5; lines without a time and empty answers give nothing). Page: `lineAt` before the first line is empty; a `LYRICS` toggle in the Now playing tile, off at first and nothing asked for; on, the line changes with the song and stops while paused; `late lyrics are dropped`.
- [x] **Step 2–4:** fail, implement (one timer set for the next line, only while the Sheet is visible and the song plays), all green. **Step 5:** Snapshot.

### Task 4: Hand check and docs

- [x] Installed build: each Ink, kept after a restart; weather for a real city, then with a wrong one; lyrics in time with a song (muted).
- [x] `docs/perf.md`, `docs/known-limits.md` (sources, what is sent, lyrics missing for many songs), roadmap rows 6 and 9, installer.

## Left out

Weather in the pill (later, with a setting for what the pill shows: Milestone 9), forecasts, a Fahrenheit switch, a full lyrics page, and following Windows' light or dark mode.

## Changes made while building

- `api.open-meteo.com` refuses Windows' usual client on this laptop, so `weather.rs` uses WinHTTP, with the certificate and its revocation still checked, and three short tries.
- Aditya chose a drawer of tiny panels (one per Ink) instead of the circles. It slides open under the tabs and stays open while comparing; a new Ink fades in. The Sheet's window is 720 high to fit it.
- Ember is deeper: red-orange accent #D93600 on warm peach.
- The city has a pencil beside it, and Keep or Esc leaves it as it was.
- The Notes tab was not photographed in each Ink, because it shows private text; the contrast test covers its colours.

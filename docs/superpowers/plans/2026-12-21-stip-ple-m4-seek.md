# stip·ple Milestone 4: Seek Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Alt + Space opens a floating search bar from anywhere that finds and opens apps, Windows Settings pages and the user's own files, entirely offline.

**Architecture:** Windows' own hotkey registration wakes the bar. The search shows in the Sheet's window as a third panel mode. Opening it makes Rust read the app list and the user's folders into memory; each keystroke is answered from memory, and closing it frees the list. Nothing is indexed or watched in the background.

**Tech Stack:** Rust `windows` 0.62 (Shell items, `RegisterHotKey`), Tauri 2, Svelte 5, Vitest. No new crates.

**Spec:** `docs/superpowers/specs/2026-12-20-stip-ple-design.md` ("Search (Alt + Space)", "Opening and closing" 3, Privacy).

## Global Constraints

- "It runs entirely on the laptop, never through Claude, with no web results." No network calls, and no query is logged or stored.
- About 80 MB of RAM and near-zero CPU when idle; nothing polls. No new window: a WebView costs about 24 MB.
- Colours only from `inks.json` through `--ink-*`; Doto, Space Mono and Inter only.
- Windows 11, primary monitor only. No AI attribution anywhere. Aditya makes the commits.
- Hand checks never toggle Wi-Fi or the VPN, and never open an app that changes something by starting.
- Branch `stip-ple-seek`, cut from `stip-ple-music` (or from `main` once that is merged).

## Decisions, with the evidence (measured on this PC, 2026-12-21)

| Decision | Why |
| --- | --- |
| **Read the user's folders directly instead of asking Windows Search (changes the spec)** | Windows Search took 4 to 8 s per query, and 14,148 of its first 20,000 rows were from Desktop, with most others from tool folders such as `.gradle` and `.android`. Reading Desktop, Documents, Downloads, Pictures, Music, Videos and OneDrive directly found about 24,000 files and folders in 0.15 s (warm) |
| Skip folders starting with `.`, and `node_modules`, `target`, `__pycache__`, `venv`, `dist`, `build` | Desktop has 143,211 entries with them and 22,569 without |
| `RegisterHotKey` for Alt + Space, not the keyboard hook | A test registration succeeded, so no other program holds it. If another program has it later, the search field on Home still opens Seek |
| Apps come from the shell's `AppsFolder` | One list with desktop and Store apps: 177 entries in 0.34 s |

**Limits to accept:** only the seven folders above are searched, not `D:` or the rest of `C:`; only names are searched, not what is inside files. The first search after a restart can be slower than the figures above, because the disk cache is empty.

## Review Focus

1. **Typing before the list is ready:** the search field works at once, and results appear when reading finishes. Pinned by `results_wait_for_the_list` (Task 3).
2. **Fast typing:** an old answer never replaces a newer one. Pinned by `a slow old answer does not replace a newer one` (Task 3).
3. **A file deleted since the list was read:** opening it says so instead of doing nothing. Pinned by `opening_a_missing_file_reports_it` (Task 2).
4. **Linked folders that point back at themselves:** links are not followed. Pinned by `links_are_not_followed` (Task 2).
5. **A program file among the results:** opening uses the same action as a double-click in File Explorer, so Windows' own warnings still show. Hand check (Task 4).

---

### Task 1: Matching and ranking

**Files:** Create `src-tauri/src/seek.rs`. Modify `lib.rs`.

**Interfaces:**
- Produces: `#[derive(Serialize, Clone)] pub struct Hit { pub kind: Kind, pub name: String, pub detail: String, pub target: String }`; `enum Kind { App, Setting, File, Folder }` (kebab-case); `pub fn score(query: &str, name: &str) -> Option<u32>`; `pub fn best(query: &str, items: &[Hit], max: usize) -> Vec<Hit>`; `SETTINGS: &[(&str, &str, &str)]` (name, extra search words, `ms-settings:` address), about 50 pages.

Ranking, best first: whole name, start of the name, start of a word, all query words somewhere in the name. Ties: apps, settings, folders, files; then the shorter name. Case is ignored. At most 5 results per kind and 12 in all.

- [ ] **Step 1: Write the failing tests:** `start_of_name_beats_middle`, `word_starts_match` ("code" finds "Visual Studio Code"), `all_words_must_match`, `case_is_ignored`, `apps_come_before_files_on_a_tie`, `five_of_a_kind_at_most`, `settings_are_found_by_other_words` ("wifi" finds "Network & internet"), `empty_query_finds_nothing`.
- [ ] **Step 2:** Run `cargo test seek`. Expected: FAIL.
- [ ] **Step 3:** Implement. No fuzzy matching.
- [ ] **Step 4:** Run `cargo test seek`. Expected: PASS.
- [ ] **Step 5: Commit** `Rank search results`.

### Task 2: Apps, files and opening them

**Files:** Modify `seek.rs`, `icons.rs`, `lib.rs`.

**Interfaces:**
- Consumes: `Hit`, `best`.
- Produces: `fn apps() -> Vec<Hit>` (target `shell:AppsFolder\<id>`); `fn walk(roots: &[PathBuf]) -> Vec<Hit>` (detail: the parent folder, `~` for the home folder); commands `seek(query) -> Vec<Hit>`, `seek_open(target) -> Result<(), String>`, `seek_icon(target) -> Option<String>` (PNG data URL, 32 px, asked only for rows on screen); `pub fn load()` and `pub fn unload()` for the in-memory list.

`seek_open` accepts only a target that is in the current list, so the page cannot start anything else. Folder locations come from Windows' known folders, which also covers a moved Documents folder; a folder inside another root is read once.

- [ ] **Step 1: Write the failing tests:** `walk_skips_tool_folders`, `links_are_not_followed`, `nested_roots_are_read_once`, `unknown_targets_are_refused`, `opening_a_missing_file_reports_it`; live and ignored: `live_apps_include_settings_and_store_apps`, `live_list_loads_within_two_seconds`.
- [ ] **Step 2:** Run `cargo test seek`. Expected: FAIL.
- [ ] **Step 3:** Implement on a worker thread; the UI thread never waits for a disk.
- [ ] **Step 4:** Run `cargo test seek`, then the live tests with `-- --ignored`. Expected: PASS.
- [ ] **Step 5: Commit** `Find and open apps, settings and files`.

### Task 3: The search bar

**Files:** Create `src/seek/Seek.svelte`, `src/seek/Seek.test.ts`. Modify `Panel.svelte`, `Panel.test.ts`, `ipc.ts`, `sheet.rs`, `tray_window.rs`, `geometry.rs`.

**Interfaces:**
- Consumes: `seek`, `seek_open`, `seek_icon`.
- Produces: `PanelMode` gains `'seek'`; in `sheet.rs`, the `TRAY_MODE` flag becomes `enum Mode { Sheet, Tray, Seek }`; `geometry::seek_rect(monitor, scale) -> Rect` (720 wide, centred, a quarter down the screen).

UI (not on the boards; follows the Ask bar's style): a 64 px field with the red `✳`, 20 px Inter text and the placeholder `Search apps, settings and files`. Results sit below in one card, grouped under Space Mono labels `APPS`, `SETTINGS`, `FOLDERS`, `FILES`: icon, name, detail. The chosen row uses `--ink-chip`. Up and Down choose, Enter opens and closes Seek, Esc or a click outside closes it. The field is empty on every opening.

- [ ] **Step 1: Write the failing tests:** `the field has focus and is empty on opening`, `arrows choose and Enter opens`, `a slow old answer does not replace a newer one`, `no matches says Nothing found`, `a failed open shows why and stays open`, `Esc closes`; Rust: `results_wait_for_the_list`, `seek_rect_is_centred`.
- [ ] **Step 2:** Run `npm test -- Seek Panel` and `cargo test`. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `npm test`, `npm run check`, `cargo test`, `cargo clippy --all-targets`. Expected: all pass, no hex colours.
- [ ] **Step 5: Commit** `Add the search bar`.

### Task 4: Alt + Space from anywhere

**Files:** Modify `lib.rs`, `sheet.rs`, `Sheet.svelte` (the `ALT + SPACE · SEEK` label becomes a button), `docs/perf.md`, `docs/known-limits.md`, the spec (Search paragraph) and the roadmap.

**Interfaces:** Consumes the `Seek` mode. The bar's window procedure handles `WM_HOTKEY`; the hotkey is registered with `MOD_ALT | MOD_NOREPEAT` and released on exit.

Alt + Space again closes Seek. Closing gives the keyboard back to the last app (`focus_last_app`), except after opening something. It does nothing while the bar is hidden for a fullscreen game or video.

- [ ] **Step 1: Write the failing test:** `the Seek button opens Seek` (Sheet).
- [ ] **Step 2:** Run it. Expected: FAIL. Implement, run again. Expected: PASS.
- [ ] **Step 3: Hand check:** Alt + Space from the terminal, the browser and File Explorer, with the Sheet open and closed; open an app, a Settings page, a folder and a file; Windows' window menu never appears; typing goes back to the last app after Esc.
- [ ] **Step 4: Measure** the release build: idle within 5 MB of 123 MB after Seek has been used and closed; time from the key press to a ready field. Record both in `docs/perf.md`.
- [ ] **Step 5:** Update the spec, roadmap and known limits to match the decisions above. Run all checks. Expected: pass.
- [ ] **Step 6: Commit** `Open Seek with Alt + Space`.

**Left out on purpose:** searching inside files, other drives, recent or most-used results, a calculator, and changing the shortcut (that belongs to the Settings page in Milestone 9).

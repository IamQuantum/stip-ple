# stip·ple Milestone 5: Notes Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The Notes tab works: a to-do list, one quick note, the recent clipboard, and buttons for a screenshot and a screen recording.

**Architecture:** To-dos and the note live in one SQLite file that is opened for each call and closed again, so nothing stays in memory. The clipboard card shows Windows' own clipboard history, read when the tab opens. The capture buttons start Windows' Snipping Tool.

**Tech Stack:** Rust `windows` 0.62 (`Clipboard` history), `rusqlite` 0.44 with `bundled` (new crate, MIT), Tauri 2, Svelte 5, Vitest.

**Spec:** `docs/superpowers/specs/2026-12-20-stip-ple-design.md` (Modules table, Notes rows; Privacy; "Decisions made"). Layout: `docs/design/reference/final-mix.dc.html`, lines 122 to 146.

## Global Constraints

- "Notes, to-dos and clipboard history stay on the laptop. No analytics." No network calls; note, to-do and clipboard text never appears in a log or an error message.
- "Everything Aditya types into the bar … stays in one local file": `%APPDATA%\stip-ple\stip-ple.db`.
- About 80 MB of RAM and near-zero CPU when idle; nothing polls and nothing listens in the background.
- Colours only from `inks.json` through `--ink-*`; Doto, Space Mono and Inter only.
- Windows 11, primary monitor only. No AI attribution anywhere. Aditya makes the commits.
- Branch `stip-ple-notes`, cut from `stip-ple-seek` (or from `main` once that is merged).

## Decisions, with the evidence (measured on this PC, 2026-12-21)

| Decision | Why |
| --- | --- |
| **Show Windows' clipboard history instead of keeping our own copy (changes the spec)** | It is already on (`IsHistoryEnabled` is true) and an ordinary program can read it in 0.1 s. A second copy would put everything ever copied into a file on disk. Windows already leaves out what password managers mark as private. The cost: Windows keeps 25 items and forgets unpinned ones on restart |
| **Capture through Snipping Tool instead of our own recorder** | `ms-screenclip://capture/image?rectangle` and `ms-screenclip://capture/video` both opened it from an ordinary program (0.4 s and 0.1 s). It already does regions, sound, saving and copying |
| `rusqlite` with `bundled` | SQLite is what the spec names, and Milestone 9's settings go into the same file. A test program with it is 1.9 MB in all. Linking the copy inside Windows is not supported by the crate |
| Open the file for each call | A to-do click is rare, and an open connection would only cost memory |

## Review Focus

1. **Closing the Sheet or opening Seek right after typing:** the last words of the note are saved. Pinned by `what was typed last is saved when the note closes` (Task 2).
2. **Space while writing or on a tick box:** it types a space or ticks the box, and does not pause the music. Pinned by `Space in a note or on a tick box leaves the music alone` (Task 2).
3. **A damaged or locked file:** the tile says so, and the file is never replaced or emptied. Pinned by `a_damaged_file_is_left_alone` (Task 1) and `a failed save says so and keeps the text` (Task 2).
4. **Clipboard history switched off:** the card says so and offers the Windows page that turns it on. Pinned by `history off offers the Windows setting` (Task 3).
5. **A clipboard item that vanished before the click:** the list reloads and nothing else happens. Pinned by `a vanished item reloads the list` (Task 3).

---

### Task 1: The file

**Files:** Create `src-tauri/src/store.rs` (tests inside). Modify `src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`.

**Interfaces:**
- Produces, all as Tauri commands returning `Result<_, String>`:
  - `todos() -> Vec<Todo>`, `todo_add(text: String) -> Vec<Todo>`, `todo_set(id: i64, done: bool) -> Vec<Todo>`, `todo_remove(id: i64) -> Vec<Todo>`
  - `note() -> String`, `note_save(text: String) -> ()`
  - `struct Todo { id: i64, text: String, done: bool }`
- Inside: `fn open(path: &Path) -> rusqlite::Result<Connection>`; each command calls a plain function that takes `&Connection`, so tests use a temporary file.

Tables: `todos(id INTEGER PRIMARY KEY, text TEXT NOT NULL, done INTEGER NOT NULL DEFAULT 0)` and `kv(key TEXT PRIMARY KEY, value TEXT NOT NULL)`; the note is the row `note`. `open` creates both if missing and sets `busy_timeout` to 2 s. To-dos come back open ones first, then done ones, each in the order they were added. Every error reaches the page as `Can't open your notes`.

- [ ] **Step 1: Write the failing tests:** `todos_survive_reopening`, `open_todos_come_first`, `empty_todos_are_ignored` (`"  "` adds nothing; `" a "` is stored as `a`), `the_note_is_replaced_not_added` (save twice, one row), `text_is_never_run_as_sql` (add `'); DROP TABLE todos;--`, read it back unchanged), `a_damaged_file_is_left_alone` (a file of 4,096 `x` bytes: `open` or the first read fails, the bytes are unchanged).
- [ ] **Step 2:** Run `cargo test store`. Expected: FAIL.
- [ ] **Step 3:** Implement with bound parameters only.
- [ ] **Step 4:** Run `cargo test` and `cargo clippy --all-targets`. Expected: all pass, no warnings.
- [ ] **Step 5: Commit** `Keep to-dos and a note in one local file`.

### Task 2: To-do and Quick note

**Files:** Create `src/tiles/TodoTile.svelte`, `src/tiles/TodoTile.test.ts`, `src/tiles/NoteTile.svelte`, `src/tiles/NoteTile.test.ts`. Modify `src/sheet/Sheet.svelte`, `src/sheet/Sheet.test.ts`, `src/lib/ipc.ts`.

**Interfaces:** Consumes the Task 1 commands as `todos`, `todoAdd`, `todoSet`, `todoRemove`, `note`, `noteSave` in `ipc.ts`.

To-do (two columns wide): label `TO-DO · 2 LEFT`, or `TO-DO` when nothing is open; an 18 px tick box in `--ink-accent`; done items struck through in `--ink-quiet`; a remove button (`Remove <text>`) that shows on hover and on keyboard focus; the field `+ Add a task` adds on Enter, empties and keeps the focus (200 characters at most). The list scrolls inside the tile.

Quick note (one column): a textarea that fills the tile. It saves 500 ms after the last key, and at once when the tile is removed or the page is hidden. Nothing is written if the text did not change.

`Sheet.svelte`: a textarea and a tick box keep all their keys, even when empty.

- [ ] **Step 1: Write the failing tests:** `lists to-dos and counts the open ones`, `Enter adds a task and empties the field`, `ticking and removing send the id`, `a failed load says so`; `shows the saved note`, `saves once after typing stops`, `what was typed last is saved when the note closes`, `a failed save says so and keeps the text`; in `Sheet.test.ts`, `Space in a note or on a tick box leaves the music alone`.
- [ ] **Step 2:** Run `npm test -- Todo Note Sheet`. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `npm test` and `npm run check`. Expected: all pass, no errors.
- [ ] **Step 5: Commit** `Add the to-do list and quick note`.

### Task 3: Clipboard

**Files:** Create `src-tauri/src/clipboard.rs`, `src/tiles/ClipboardTile.svelte`, `src/tiles/ClipboardTile.test.ts`. Modify `Cargo.toml` (feature `ApplicationModel_DataTransfer`), `lib.rs`, `ipc.ts`, `Sheet.svelte`.

**Interfaces:**
- Produces: `clips() -> Option<Vec<Clip>>` (`None`: history is off), `clip_copy(id: String) -> bool` (`false`: the item is gone), `struct Clip { id: String, text: Option<String> }` (`None`: a picture).
- `fn preview(text: &str) -> String`: the first 200 characters on one line, runs of white space as one space.

Both commands run on a worker thread, as `seek.rs` does. Up to 25 rows in Windows' order, newest first, scrolling inside the tile; a picture shows as `Picture`. A click copies the item and shows `Copied` for 1.5 s. The list is read when the tile appears and whenever the page becomes visible. With history off: `Clipboard history is off` and the button `Turn it on`, which opens `ms-settings:clipboard`.

- [ ] **Step 1: Write the failing tests:** Rust `previews_are_short_and_on_one_line` (including 300 emoji: cut between characters, no panic) and the ignored `live_history_can_be_read` (prints only the count); Svelte `shows recent items`, `a click copies and says so`, `a vanished item reloads the list`, `history off offers the Windows setting`.
- [ ] **Step 2:** Run both test suites. Expected: FAIL.
- [ ] **Step 3:** Implement with `Clipboard::GetHistoryItemsAsync` and `SetHistoryItemAsContent`.
- [ ] **Step 4:** Run all checks and `cargo test live_history -- --ignored`. Expected: pass.
- [ ] **Step 5: Commit** `Show the clipboard history`.

### Task 4: Capture, hand check and documents

**Files:** Modify `src-tauri/src/clipboard.rs` (it owns the card's commands), `ClipboardTile.svelte` and its test, `lib.rs`, `ipc.ts`, `docs/perf.md`, `docs/known-limits.md`, the spec (Clipboard and Capture rows, "Decisions made") and the roadmap.

**Interfaces:** Produces `capture(video: bool) -> Result<(), String>`. It closes the Sheet first, so the Sheet is not in the picture, then opens `ms-screenclip://capture/image?rectangle&user-agent=stip-ple` or `ms-screenclip://capture/video?user-agent=stip-ple`.

Two 44 px buttons at the bottom of the clipboard card, as on the board: `Screenshot` (corner brackets) and `Record screen` (a 12 px `--ink-accent` dot).

- [ ] **Step 1: Write the failing test:** `the buttons start a screenshot and a recording`.
- [ ] **Step 2:** Run it. Expected: FAIL. Implement, run again. Expected: PASS.
- [ ] **Step 3: Hand check** (the installed copy has to be closed for it: ask first): add, tick and remove a task; write a note, close with Esc at once, reopen; restart the app and find both again; copy an old clipboard item and paste it; start a screenshot and a recording, and cancel both; Space in the note while a muted song plays.
- [ ] **Step 4: Measure** the release build: idle memory within 5 MB of a build without this milestone, after using the Notes tab once. Record it in `docs/perf.md`.
- [ ] **Step 5:** Update the documents to match the decisions above. Run all checks. Expected: pass.
- [ ] **Step 6: Commit** `Start screenshots and recordings from Notes`.

**Left out on purpose:** due dates and reminders, several notes, formatting, searching notes from Seek, picture thumbnails, pinning or deleting clipboard items (Windows + V does both), and our own recorder.

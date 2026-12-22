# Milestone 8: Claude Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The Ask bar and the Claude tab hold a conversation with Claude, which can act on the laptop and asks Aditya before anything that isn't harmless.

**Architecture:** stip·ple starts Aditya's own installed `claude.exe`, unmodified and already signed in, as a hidden child process that speaks JSON lines on stdin and stdout. Rust keeps the process, turns its lines into a small `ChatState` and emits it to the page; the page shows it and sends back messages, answers and Stop. The process runs only while a conversation is in use.

**Tech Stack:** Rust (`std::process`, `serde_json`, a Windows job object), Svelte 5, Vitest. No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-20-stip-ple-design.md` (Ask Claude bar, Claude tile, Decisions: Claude's permission rules).

## Global Constraints

- Runs through Aditya's existing subscription, never a paid API key. Never offer a sign-in, and never read, store or pass on Claude's credentials: signing in happens in Claude Code's own window.
- Actions that need confirmation: deleting or moving files, installing or uninstalling software, sending messages, changing system settings, and any command outside a short allow list. Claude Code's `default` mode asks for all of these; stip·ple adds no rule of its own that allows more.
- "Allow" is for that one action. There is no "always allow".
- Messages, answers and commands never appear in logs or errors. stip·ple stores only the conversation's id.
- No process while no conversation is in use; nothing polls. No console window ever shows.
- No Claude or Anthropic logo, and neither name in the name of the app or a feature beyond plainly saying what it runs.
- Colours only from `inks.json` through `--ink-*`. Fonts: Inter for text, Space Mono for labels and commands.

## Facts found on this PC (2026-12-22, Claude Code 2.1.354)

- **Terms** (code.claude.com/docs/en/legal-and-compliance): a user may sign in to "the unmodified Claude Code binary with their own Claude subscription". A third party may not "offer Claude.ai login into their own applications", route requests through subscription credentials for its users, or handle their credentials. This design stays inside that. The terms can change; `docs/known-limits.md` says so.
- The program is `%USERPROFILE%\.local\bin\claude.exe`, also on PATH. `claude auth status` prints JSON with `loggedIn`.
- Start command, tested:
  `claude -p --input-format stream-json --output-format stream-json --verbose --include-partial-messages --permission-prompt-tool stdio --permission-mode default --setting-sources "" --strict-mcp-config --tools Bash,PowerShell,Read,Edit,Write,Glob,Grep,WebSearch,WebFetch [--resume <id>]`
- `--setting-sources ""` keeps Aditya's own allow rules, hooks and plugins out, so nothing is allowed that stip·ple didn't ask about.
- `--permission-prompt-tool stdio` is what Anthropic's Agent SDK uses. It is not in the command-line docs, so an update could change it. If a line isn't understood, nothing is allowed.
- Ready in 0.2 to 1.0 s, first words after 2 to 3 s, about 155 MB while it runs.

| Direction | Line |
|---|---|
| → message | `{"type":"user","message":{"role":"user","content":"…"}}` |
| ← start | `{"type":"system","subtype":"init","session_id":"…","apiKeySource":"none",…}` (again for each message) |
| ← text | `{"type":"stream_event","event":{"delta":{"text":"…"}}}` |
| ← asks | `{"type":"control_request","request_id":"R","request":{"subtype":"can_use_tool","tool_name":"Write","input":{…},"description":"hello.txt"}}` |
| → yes | `{"type":"control_response","response":{"subtype":"success","request_id":"R","response":{"behavior":"allow","updatedInput":<the same input>}}}` |
| → no | the same with `{"behavior":"deny","message":"The person said no."}` |
| → stop | `{"type":"control_request","request_id":"S","request":{"subtype":"interrupt"}}` |
| ← done | `{"type":"result","subtype":"success"\|"error_during_execution","is_error":…,"result":"…"}`; the process then takes the next message |

## Review Focus

1. The Sheet closes while Claude is asking: the question waits, the Dot pulses `CLAUDE ASKS`, and opening the Claude tab shows it. Task 2 `a_question_waits`, Task 4 Dot test.
2. The process dies in the middle of an answer or a question (update, crash, task manager): the chat says so, no question stays on screen, and the next message starts it again with the same conversation. Task 2 `a_lost_process_ends_the_turn`.
3. A command longer than the card, or one with line breaks or invisible characters: the whole text can be read before Allow is pressed. Task 3 `long commands can be read in full`.
4. Not installed, not signed in, or out of usage: a plain sentence, with what to do. Task 1 `finds_the_program`, Task 2 `failures_have_words`.
5. An API key in the environment would bill money: `CLAUDE*` and `ANTHROPIC*` variables are not passed on, and an `apiKeySource` other than `none` ends the chat with a reason. Task 1 `environment_is_clean`, Task 2 `an_api_key_is_refused`.

---

### Task 1: Start and stop the program

**Files:** Create `src-tauri/src/claude.rs`; modify `src-tauri/src/lib.rs` (`mod claude;`), `src-tauri/Cargo.toml` (windows feature `Win32_System_JobObjects`).

**Interfaces — produces:**
- `fn find(path: &str, home: &str, exists: impl Fn(&Path) -> bool) -> Option<PathBuf>`: `home\.local\bin\claude.exe` first, then each PATH folder; only `claude.exe`, never a `.cmd`.
- `fn keep_var(name: &str) -> bool`: false for names starting `CLAUDE` or `ANTHROPIC`, any case.
- `fn args(resume: Option<&str>) -> Vec<String>`: the start command above.
- `struct Process` with `start(resume: Option<&str>, on_line: impl Fn(String) + Send + 'static, on_exit: impl FnOnce() + Send + 'static) -> Result<Process, String>`, `send(&self, line: &serde_json::Value) -> bool`, `stop(self)`. Works in `%APPDATA%\stip-ple\claude` (created, empty), with `CREATE_NO_WINDOW`, inside a job object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, so nothing outlives stip·ple.

- [x] **Step 1: Failing tests:** `finds_the_program` (home first; PATH next; `claude.cmd` alone gives None), `environment_is_clean` (`ANTHROPIC_API_KEY`, `claude_x` false; `PATH` true), `resumes_a_conversation` (`args(Some("abc"))` ends `--resume abc`; `args(None)` has no `--resume`; both contain `--setting-sources` followed by `""` and `--permission-mode` followed by `default`), and ignored `live_answers_and_leaves_nothing_behind` (one message `Reply with only: ok`, a `result` line arrives, after `stop` the process is gone).
- [x] **Step 2:** `cargo test --offline claude::`. Expected: does not compile.
- [x] **Step 3: Implement.** One reader thread per process; stderr is discarded.
- [x] **Step 4:** the same command, then `cargo test --offline -- --ignored live_answers`. Expected: all pass.
- [x] **Step 5:** Snapshot.

### Task 2: The conversation

**Files:** Create `src-tauri/src/chat.rs`; modify `src-tauri/src/claude.rs` (commands), `src-tauri/src/store.rs` (`read`/`write` for any key of `kv`, used by the note too), `src-tauri/src/lib.rs`.

**Interfaces:**
- Consumes: Task 1 `Process`.
- Produces, sent to the page as the `chat` event:

```rust
pub struct ChatState { pub turns: Vec<Turn>, pub busy: bool, pub ask: Option<Ask>, pub problem: Option<String> }
pub struct Turn { pub mine: bool, pub text: String }
pub struct Ask { pub id: String, pub tool: String, pub title: String, pub detail: String }
impl ChatState { pub fn sent(&mut self, text: &str); pub fn line(&mut self, v: &Value) -> Heard; pub fn lost(&mut self); pub fn answered(&mut self, id: &str) -> Option<Value /* its input */>; }
pub enum Heard { Nothing, Changed, Session(String), Asks, Refuse(Value /* line to send back */), Done }
```

- Commands: `chat() -> ChatState`, `chat_send(text)`, `chat_answer(id, allow)`, `chat_stop()`, `chat_new()`, `chat_sign_in()` (opens a normal terminal running `claude`, where its own sign-in appears).
- Titles: `Run a command` (Bash, PowerShell; detail = `command`), `Write a file` / `Change a file` (Write, Edit; detail = path, then the new content or old and new text), `Read a file` (Read, Glob, Grep; detail = path), `Open a web page` (WebFetch; url), `Search the web` (WebSearch; query), otherwise `Use <tool>` with the input as JSON.

- [x] **Step 1: Failing tests** (feed the exact lines from the table):
  - `text_grows_into_one_turn`; `an_answer_after_a_tool_starts_a_new_paragraph`.
  - `a_question_waits`: `ask` is set with title and full detail, `busy` stays true; `answered("other") == None` and leaves it; `answered(id)` returns the untouched input and clears it.
  - `a_second_question_queues`: two requests are shown one after the other.
  - `unknown_requests_are_refused`: any other `control_request` gives `Refuse` with an error response, never an allow.
  - `a_lost_process_ends_the_turn`: `busy` false, `ask` None, `problem == "Claude Code stopped. Send again to go on."`
  - `an_api_key_is_refused`: `apiKeySource: "ANTHROPIC_API_KEY"` gives `problem == "Claude Code is using a paid API key, not your subscription."` and the process is stopped.
  - `failures_have_words`: not installed `Claude Code isn't installed`, not signed in `Sign in to Claude Code first`, a `result` with `is_error` shows its own `result` text (the usage-limit message comes that way); after Stop there is no problem text.
  - `keeps_the_last_100_turns`.
- [x] **Step 2:** run, expect no compile. **Step 3: Implement.** `chat_send` starts the process if there is none (resuming the id stored under `kv` key `claude-session`), adds the message and sends it. Text events are emitted at most every 50 ms. The process is stopped 5 minutes after the last `result` by one timer that a new message cancels; never while a question waits. `chat_new` stops it and forgets the id. Append `--append-system-prompt "You answer in a small panel on the person's desktop. Be brief. Plain text, no Markdown."` to `args`.
- [x] **Step 4:** `cargo test --offline`, clippy clean. Ignored live test `live_question_is_refused`: ask for a file, answer no, no file exists. Expected: pass. **Step 5:** Snapshot.

### Task 3: The Claude tab

**Files:** Create `src/tiles/ClaudeTile.svelte` and its test; modify `src/lib/ipc.ts` (`ChatState`, `chat`, `onChat`, `chatSend`, `chatAnswer`, `chatStop`, `chatNew`, `chatSignIn`), `src/sheet/Sheet.svelte`, `src/sheet/Sheet.test.ts`.

- Layout as in `final-mix.dc.html` (`isClaude`): one tile over all four columns, 300 px high, its own scroll, newest at the bottom; own messages in a filled bubble on the right, answers on the left after the red `✳`. `NEW CHAT` in the corner. While busy, `Thinking…` and `Stop`.
- A question is a card at the bottom: title, the detail in Space Mono (scrolls, line breaks kept, control and direction-changing characters shown as `\u{…}`), `Allow` and `Don't allow`. Neither has the keyboard focus, and Enter or Space can't press them by accident.
- The Ask bar becomes a working field on every tab: Enter sends and switches to the Claude tab; empty does nothing; disabled while busy.

- [x] **Step 1: Failing tests:** `sending from Home opens the Claude tab`; `an empty message is not sent`; `shows both sides`; `Allow and Don't allow answer that question once`; `long commands can be read in full` (a 5,000-character command with line breaks and U+202E is all in the page, the last shown as `\u{202e}`); `a question does not take the focus`; `Stop and New chat`; `a problem shows, with Sign in when that is the fix`; `Space in the Ask bar types` (extends the Space rule).
- [x] **Step 2–4:** see them fail, implement, `npm test` and `npm run check` clean. Text is set as text, never as HTML. **Step 5:** Snapshot.

### Task 4: When the Sheet is closed

**Files:** Modify `src/bar/Dot.svelte`, `src/bar/Pulse.svelte`, `src/lib/pulse.ts`, `src-tauri/src/claude.rs`, tests.

- `chat-alert` event `{ kind: 'asks' | 'done' }`, sent only while the Sheet is hidden. The Dot pulses `CLAUDE ASKS` or `CLAUDE IS DONE`; a waiting question also keeps a red dot like the phone's until answered.
- [x] Failing Dot tests for both, implement, all tests green, snapshot.

### Task 5: Hand check, numbers and docs

- [x] On the installed build: a question and answer; "make a file on the Desktop called stip-ple-test.txt", first refused (no file), then allowed (file there, then deleted by hand); a command shows in full before it runs; Stop; close the Sheet during a question; New chat; 5 minutes unused, the process is gone; quitting stip·ple in the middle of an answer leaves no `claude.exe` of ours.
- [x] `docs/perf.md`: idle (no process) and during a conversation. `docs/known-limits.md`, Claude section: uses the subscription's limits; about 155 MB more while in use; conversations are also kept by Claude Code in its own folder; the terms and the permission protocol can change; plain text only.
- [x] Roadmap row 8, `npm run tauri build`.

## Left out

Voice, pictures and files in the chat, a list of old conversations, choosing the model, "always allow", and MCP servers.

## Changes made while building

- Programs Claude opens are not closed with it (`JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK`).
- A stored chat that Claude Code no longer has is dropped, and the message goes to a new one.
- `asks` is a list, so a second question waits its turn. Stop takes the questions away at once.
- The Allow buttons work 600 ms after a question appears, so a double click can't answer the next one unread.
- The Ask bar can be typed in while Claude answers; Enter does nothing until it is done.
- The tile is 440 px high, so a question and the chat both fit. The Sheet opens on the Claude tab when a question waits.
- After a failure the next message starts Claude Code afresh, so signing in takes effect.

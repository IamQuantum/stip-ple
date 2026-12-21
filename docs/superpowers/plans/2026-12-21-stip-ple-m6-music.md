# stip·ple Milestone 6: Music Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Search YouTube Music from the Sheet, play and queue songs without gaps, see the song in the Dot, control any other player, and open your own playlists after an optional Google sign-in.

**Architecture:** Rust searches YouTube Music anonymously, asks `yt-dlp.exe` for each song's Opus link, and plays it with Windows' own `MediaPlayer` and `MediaPlaybackList`, always keeping the next song loaded. Other players are read through Windows media sessions. Google sign-in is separate from playback: it only reads playlists through the official YouTube Data API, so an expired sign-in never stops the music.

**Tech Stack:** Rust `windows` 0.62 (Media.Playback, Media.Control, Web.Http, Security.Cryptography, Win32 Credentials), yt-dlp (official Windows executable), Tauri 2, Svelte 5, Vitest. No new crates.

**Spec:** `docs/superpowers/specs/2026-12-20-stip-ple-design.md` (Home → Now playing row, Island moments, Constraints). Built ahead of Milestones 4 and 5 at Aditya's request on 2026-12-21.

## Global Constraints

- About 80 MB of RAM and near-zero CPU when idle, "plus the audio engine while music plays". Nothing polls while nothing changes; the progress row ticks only while the Sheet is visible and a song plays.
- Colours only from `inks.json` through `--ink-*` variables (cover art keeps its own colours). Doto, Space Mono and Inter only.
- Windows 11, primary monitor only. No AI attribution anywhere. Aditya makes the commits.
- Hand checks play muted, and never toggle Wi-Fi or the VPN.
- Tokens, song links and Google credentials never appear in logs, events, or the repository.
- Branch `stip-ple-music`, cut from `origin/main` 1b7109b.

## Decisions, with the evidence (tested on this PC, 2026-12-21)

| Decision | Why |
| --- | --- |
| Windows' `MediaPlayer` instead of libmpv (changes the spec) | Opus links started in 0.75 s, seeking worked, the longest stall across a song change was 11 ms, and the whole test process used 33 MB. It also registers with Windows' media controls by itself. Nothing extra to ship |
| yt-dlp format `251` (Opus) with `--no-js-runtimes` | The default route returned links that failed with HTTP 403; this route worked for all three songs. Format `140` (m4a) must not be passed as a plain link: Windows jumps straight to its end |
| yt-dlp is downloaded on first play to `%LOCALAPPDATA%\stip-ple\bin\` (24 MB), not bundled | It must update more often than the bar does. The download is checked against the release's `SHA2-256SUMS` |
| Sign-in uses Google's official browser flow, not copied cookies | Google blocks sign-in inside embedded app windows, and yt-dlp warns that using account cookies can get the account banned |
| Weather and lyrics move to a later plan | Separate features; neither is needed to play music |

**Known risks to accept:** playing through yt-dlp isn't an official YouTube feature and goes against YouTube's terms. It can break when YouTube changes, until yt-dlp updates. YouTube resolves take 3–6 s, so the first song of a queue starts after a short wait; later ones are ready in advance.

**What sign-in needs from Aditya, once (about 10 minutes, free):** create a Google Cloud project, enable "YouTube Data API v3", create a "Desktop app" client, set the app to **In production** (in "Testing", Google ends sign-ins after 7 days), and save the downloaded JSON as `%APPDATA%\stip-ple\google.json`. Google shows an "unverified app" warning on first sign-in, because the app is his own. Tasks 1–5 don't need any of this.

## Review Focus

1. **A link expires while paused** (they last some hours): pressing play resumes at the same position after a fresh resolve. Pinned by `failed_song_retries_once_then_skips` (Task 3).
2. **A song that can't play** (removed, region-locked, age-restricted): it is skipped with a message and the queue continues; three failures in a row stop playback instead of racing through the queue. Pinned by `three_failures_in_a_row_stop` (Task 3).
3. **Rapid Next clicks while links resolve:** only the last chosen song plays; late results are dropped. Pinned by `stale_resolve_is_ignored` (Task 3).
4. **No internet, or YouTube changes its search answer:** the view shows "Can't reach YouTube Music" and nothing crashes. Pinned by `unexpected_json_gives_no_songs` (Task 1) and a view test (Task 5).
5. **Google sign-in revoked or expired:** the library shows "Sign in again" while the current song keeps playing. Pinned by `invalid_grant_signs_out` (Task 6).

---

### Task 1: Search YouTube Music

**Files:** Create `src-tauri/src/http.rs`, `src-tauri/src/ytmusic.rs`, `src-tauri/tests/fixtures/ytmusic-search.json` (a real answer trimmed to three songs). Modify `src-tauri/src/lib.rs`, `src-tauri/Cargo.toml` (features `Web_Http`, `Web_Http_Headers`, `Storage_Streams`).

**Interfaces:**
- Produces:
  - `http::get(url: &str, bearer: Option<&str>) -> Result<Vec<u8>, String>`, `http::post(url: &str, content_type: &str, body: &str) -> Result<(u16, String), String>`; 15 s timeout; errors name the host only, never the full URL.
  - `#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)] pub struct Song { pub id: String, pub title: String, pub artist: String, pub seconds: u32, pub art: Option<String> }`
  - `ytmusic::parse_songs(json: &serde_json::Value) -> Vec<Song>` and `#[tauri::command] async fn search_songs(query: String) -> Result<Vec<Song>, String>`.

Request: POST `https://music.youtube.com/youtubei/v1/search?prettyPrint=false` with client `WEB_REMIX`, `clientVersion` `1.<today as YYYYMMDD>.01.00`, `params` `EgWKAQIIAWoKEAkQBRAKEAMQBA==` (songs only). Each song is a `musicResponsiveListItemRenderer`: id in `playlistItemData.videoId`, title in the first flex column, the second column reads `Artist • Album • 5:38`, art is the last thumbnail.

- [ ] **Step 1: Write the failing tests:** `parses_songs` (first is id `khnokW3Mw24`, title `Instant Crush (feat. Julian Casablancas)`, artist `Daft Punk & Julian Casablancas`, 338 seconds, art starting `https://`), `unexpected_json_gives_no_songs` (`{}` and a list item without a videoId give an empty list), `durations_with_hours` (`1:02:03` → 3723).
- [ ] **Step 2:** Run `cargo test ytmusic`. Expected: FAIL.
- [ ] **Step 3:** Implement `http.rs` with `Windows.Web.Http.HttpClient`, then `parse_songs` and `search_songs`.
- [ ] **Step 4:** Run `cargo test ytmusic`; expected: pass. An `#[ignore]`d `live_search` returns at least one song.
- [ ] **Step 5: Commit** `Search YouTube Music`.

### Task 2: Get song links with yt-dlp

**Files:** Create `src-tauri/src/ytdlp.rs`. Modify `lib.rs`, `Cargo.toml` (features `Security_Cryptography`, `Security_Cryptography_Core`).

**Interfaces:**
- Consumes: `http::get`.
- Produces: `ytdlp::ensure() -> Result<PathBuf, String>`, `ytdlp::resolve(id: &str) -> Result<String, String>` (blocking; callers use a worker thread), `ytdlp::valid_id(id: &str) -> bool`, `ytdlp::checksum_for(sums: &str, file: &str) -> Option<String>`.

Rules:
- `ensure` downloads `yt-dlp.exe` and `SHA2-256SUMS` from `https://github.com/yt-dlp/yt-dlp/releases/latest/download/`, checks the hash, writes to a temporary name, then renames. A wrong hash deletes the temporary file and fails.
- `resolve` accepts only ids of 11 characters from `[A-Za-z0-9_-]` and runs `--ignore-config --no-js-runtimes --no-playlist --socket-timeout 15 -q --no-warnings -f 251 -g -- https://music.youtube.com/watch?v=<id>` with `CREATE_NO_WINDOW` and a 30 s limit that kills it.
- When a resolve fails, `yt-dlp -U` runs at most once every 24 h (time kept in a `last-update` file beside it), then the resolve is tried once more.

- [ ] **Step 1: Write the failing tests:** `ids_are_checked` (accepts `khnokW3Mw24`; refuses `--exec=calc`, an empty string, and 12 characters), `finds_the_checksum` (matches `yt-dlp.exe` exactly, not `yt-dlp.exe.sig`), `a_wrong_hash_is_refused` (nothing is left on disk).
- [ ] **Step 2:** Run `cargo test ytdlp`. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `cargo test ytdlp`; expected: pass. An `#[ignore]`d `live_resolve` returns an `https://` link for `khnokW3Mw24`.
- [ ] **Step 5: Commit** `Get song links with yt-dlp`.

### Task 3: The player and its queue

**Files:** Create `src-tauri/src/queue.rs` (pure), `src-tauri/src/player.rs`. Modify `lib.rs`, `Cargo.toml` (features `Media`, `Media_Core`, `Media_Playback`).

**Interfaces:**
- Consumes: `Song`, `ytdlp::resolve`.
- Produces:
  - `queue::Queue` with `play_now(Song)` (inserts after the current song and jumps to it), `replace(Vec<Song>, usize)`, `add(Song)`, `remove(usize)`, `jump(usize)`, `next() -> bool`, `previous()`, `current() -> Option<&Song>`, `upcoming() -> Option<&Song>`, `ticket() -> u64` (changes whenever the current song does), `failed() -> OnFail` (`Retry`, `Skip`, `Stop`), `played()` (clears the failure count).
  - `#[derive(Serialize, Clone)] pub struct PlayerState { pub songs: Vec<Song>, pub index: usize, pub status: Status, pub position: f64, pub message: Option<String> }`, `Status`: `idle | loading | playing | paused`.
  - Event `player` with `PlayerState`, on changes only. Commands `player_state`, `play_song(song)`, `play_list(songs, index)`, `queue_song(song)`, `queue_remove(index)`, `queue_jump(index)`, `player_toggle`, `player_next`, `player_previous`, `player_seek(seconds)`.

Rules: one worker thread owns `Queue` and `MediaPlayer` and takes commands over a channel. The playback list holds only the current and next song; `CurrentItemChanged` advances the queue and loads the following one. The player is created on first play and closed when the queue ends. Previous restarts the song after 3 s, otherwise goes back. Title, artist and art are set on each item so Windows' own media controls show them; Next and Previous from media keys go through the same commands.

- [ ] **Step 1: Write the failing tests** for `Queue`: `play_now_goes_after_the_current_song`, `next_at_the_end_stops`, `removing_before_the_current_keeps_it_playing`, `removing_the_current_moves_to_the_next`, `stale_resolve_is_ignored` (a ticket taken before `jump` no longer matches), `failed_song_retries_once_then_skips`, `three_failures_in_a_row_stop`.
- [ ] **Step 2:** Run `cargo test queue`. Expected: FAIL.
- [ ] **Step 3:** Implement `queue.rs`, then `player.rs`.
- [ ] **Step 4:** Run `cargo test`; expected: all pass, clippy clean. An `#[ignore]`d, muted `live_gapless` plays the last 5 s of one song into the next with no stall over 100 ms.
- [ ] **Step 5: Commit** `Play and queue songs without gaps`.

### Task 4: Now playing in the Dot and on Home

**Files:** Create `src-tauri/src/now_playing.rs`, `src/tiles/NowPlayingTile.svelte`, `src/tiles/NowPlayingTile.test.ts`. Modify `lib.rs`, `Cargo.toml` (feature `Media_Control`), `src/lib/ipc.ts`, `src/lib/pulse.ts`, `src/bar/Dot.svelte`, `src/bar/Pulse.svelte` and their tests, `src/sheet/Sheet.svelte`.

**Interfaces:**
- Consumes: `PlayerState` and the player commands.
- Produces: `#[derive(Serialize, Clone, PartialEq)] pub struct NowPlaying { pub own: bool, pub title: String, pub artist: String, pub art: Option<String>, pub playing: bool, pub position: f64, pub duration: f64 }`; event `now-playing` (`NowPlaying | null`); commands `now_playing`, `media_toggle`, `media_next`, `media_previous`. Our own player wins while its queue is not empty; otherwise the session Windows calls current. A new `Pulse` kind: `{ kind: 'song'; title: string; artist: string }`.

UI, from the Final mix board: label `NOW PLAYING`, title in Doto 900 30 px capitals on one line with ellipsis, artist in Inter 13 px, a 30-dot progress row, three 44 px round buttons (Previous, Play/Pause, Next), art on the left. The Dot shows the time, then a red (`--ink-accent`) dot and the title (at most 180 px) while something plays; a song change shows the Pulse with title and artist.

- [ ] **Step 1: Write the failing tests:** `shows the song and its controls`; `progress follows the position` (90 of 180 s lights 15 of 30 dots); `nothing playing shows Search for a song`; `pause stops the progress timer`; Dot: `shows the playing song beside the time`; `a new song pulses, the same song does not`; Rust: `our_player_wins_over_others`.
- [ ] **Step 2:** Run `npm test -- NowPlaying Dot` and `cargo test now_playing`. Expected: FAIL.
- [ ] **Step 3:** Implement. Session changes come from Windows' events, with no polling.
- [ ] **Step 4:** Run `npm test`, `npm run check`, `cargo test`, `cargo clippy`. Expected: all pass, no hex colours.
- [ ] **Step 5: Commit** `Show the song in the Dot and on Home`.

### Task 5: Search and queue view

**Files:** Create `src/music/Music.svelte`, `src/music/Music.test.ts`. Modify `Sheet.svelte`, `NowPlayingTile.svelte`, `ipc.ts`.

**Interfaces:** Consumes `search_songs`, the `player` event and the queue commands. `NowPlayingTile` gains an `onopen` callback; `Sheet` shows `Music` in place of the Home tiles until Back or Esc.

UI (not on the boards; follows the tile style): one full-width card. Top: Back, a search field that has focus on opening, and the current song's controls. Left: results (art, title, artist, length), where a click plays and `+` adds to the queue. Right: `UP NEXT` with the current song marked by a red dot, click to jump, `×` to remove. Search runs 300 ms after typing stops. Esc goes back first, and closes the Sheet the second time.

- [ ] **Step 1: Write the failing tests:** `typing searches once after a pause`, `a slow old answer does not replace a newer one`, `click plays, plus queues`, `queue rows jump and remove`, `a failed search says Can't reach YouTube Music`, `no results says No songs found`, `Esc goes back before it closes`.
- [ ] **Step 2:** Run `npm test -- Music`. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run all checks as in Task 4. Expected: pass.
- [ ] **Step 5: Hand check, muted:** search, play, queue two songs, skip, seek, let one song run into the next, use the media keys, close the Sheet and see the title in the Dot. Record release-build memory idle and while playing in `docs/perf.md`; idle stays within 5 MB of 122 MB.
- [ ] **Step 6: Commit** `Search and queue songs from the Sheet`.

### Task 6: Your playlists, with Google sign-in

**Files:** Create `src-tauri/src/google.rs`, `docs/google-sign-in.md` (the one-time setup, step by step). Modify `lib.rs`, `Cargo.toml` (feature `Win32_Security_Credentials`), `Music.svelte`, `Music.test.ts`, `ipc.ts`.

**Interfaces:**
- Consumes: `http::{get, post}`, `Song`, `play_list`.
- Produces: `#[derive(Serialize)] enum Account { NotSetUp, SignedOut, SignedIn }`; commands `account`, `google_sign_in`, `google_sign_out`, `playlists() -> Result<Vec<Playlist>, String>` (`Playlist { id, title, count, art }`, liked videos first as "Liked"), `playlist_songs(id) -> Result<Vec<Song>, String>`; pure `auth_url(...)`, `parse_redirect(request_line, state)`, `parse_playlist_items(json)`.

Rules: the system browser opens Google's page; the answer comes to a one-time listener on `127.0.0.1` with a random port, closed after one answer or 3 minutes. PKCE (S256) and a random `state` are required. Scope: `https://www.googleapis.com/auth/youtube.readonly` only. The refresh token goes in Windows Credential Manager as `stip-ple/google`; the access token stays in memory. `invalid_grant` deletes the stored token and reports `SignedOut`. Signing out also revokes it at Google. Lists read every page (50 at a time); deleted and private videos are dropped; ` - Topic` is removed from artist names.

- [ ] **Step 1: Write the failing tests:** `auth_url_asks_read_only_with_pkce`, `redirect_with_wrong_state_is_refused`, `redirect_with_error_is_reported`, `invalid_grant_signs_out`, `playlist_items_drop_deleted_videos`, `topic_is_removed_from_artists`; UI: `signed out shows Sign in`, `not set up links to the guide`, `an expired sign-in says Sign in again and leaves the queue alone`, `a playlist plays from the clicked song`.
- [ ] **Step 2:** Run `cargo test google` and `npm test -- Music`. Expected: FAIL.
- [ ] **Step 3:** Implement. Check first, against the live API, that the liked list also contains songs liked in YouTube Music; if it doesn't, record that in `docs/known-limits.md`.
- [ ] **Step 4:** Run all checks. Expected: pass.
- [ ] **Step 5: Hand check with Aditya:** he signs in himself in his browser; his playlists and liked list appear; restarting the bar keeps him signed in.
- [ ] **Step 6: Commit** `Open your YouTube playlists`.

### Task 7: Bring the documents up to date

**Files:** Modify the spec, the roadmap, `CLAUDE.md` (stack line), `docs/known-limits.md`.

- [ ] **Step 1:** Spec: Windows' player replaces libmpv; the internet calls now also include YouTube Music (search and audio), YouTube Data API (only after sign-in) and GitHub (yt-dlp downloads). Roadmap: music is built before Milestones 4 and 5; weather and lyrics are still to come. `CLAUDE.md`: `libmpv + yt-dlp` becomes `Windows MediaPlayer + yt-dlp`. Known limits: YouTube's terms and breakage risk, the first-song wait, age-restricted songs.
- [ ] **Step 2: Commit** `Update the design for the music player`.

**Left out on purpose:** automatic radio when the queue ends, saving the queue across restarts, editing playlists or liking songs, and downloads. Each can be added later without changing this design.

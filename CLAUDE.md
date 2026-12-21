# stip·ple: notes for Claude Code

stip·ple is a Nothing OS-inspired top bar that replaces the Windows 11 taskbar on Aditya's main screen: a centre pill (the Dot) opens a tabbed panel (the Sheet) with Home, Phone, Notes and Claude tabs, plus tray icons, window dots, offline search (Seek), a built-in YouTube Music player and seven colour themes (Inks).

## Read first

1. `docs/superpowers/specs/2026-12-20-stip-ple-design.md`: the approved design (what and why).
2. `docs/superpowers/plans/2026-12-20-stip-ple-roadmap.md`: the nine milestones.
3. The current milestone's plan in `docs/superpowers/plans/` (Milestone 1: `2026-12-20-stip-ple-m1-foundation.md`).
4. Look and colours: `docs/design/boards/*.png`, `docs/design/reference/final-mix.dc.html`, `docs/design/inks.json`.

## Rules that always apply

- **Never add AI attribution anywhere.** No `Co-Authored-By` lines, no "Generated with Claude Code", no Claude credits in commits, pull requests, code comments, the README or any file. Aditya is the only author.
- **Aditya makes the commits.** Don't run `git commit` or `git push` unless he asks in that session; when he does, use a plain one-line message with no trailers.
- Follow the plan task by task, test first. Don't start the next milestone without a written plan for it.
- Ask before deleting files, installing system-wide software, or changing Windows settings outside the app.
- Stay inside the budget: about 80 MB of RAM and near-zero CPU when idle; nothing polls while nothing changes.
- Primary monitor only. Windows 11 only.
- Display name `stip·ple`; code, folders and packages `stip-ple`.
- Open fonts only (Doto with `'ROND' 100`, Space Mono, Inter), bundled locally. Never use Nothing's fonts, logos or name in the app.
- Colours only from `inks.json` through `--ink-*` CSS variables.

## Stack

Tauri 2 · Rust core (`windows` crate) · Svelte 5 + TypeScript + Vite · Vitest · SQLite (from Milestone 5) · Windows MediaPlayer + yt-dlp (Milestone 6) · KDE Connect (Milestone 7) · Claude Code CLI (Milestone 8).

## Commands (after Milestone 1, Task 1)

- `npm run tauri dev`: run the app
- `npm test`: frontend tests
- `cd src-tauri && cargo test`: Rust tests
- `npm run tauri build`: release build and installer
- `stip-ple --restore-taskbar`: bring the Windows taskbar back if the bar was killed

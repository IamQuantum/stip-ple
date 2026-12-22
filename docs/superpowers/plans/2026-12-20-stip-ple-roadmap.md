# stip·ple Roadmap

The design (`docs/superpowers/specs/2026-12-20-stip-ple-design.md`) covers several independent subsystems, so it is built as nine milestones. Each milestone gets its own detailed plan, written with the writing-plans skill just before it starts, and each one ends with software that runs and is useful on its own.

Only Milestone 1 has a detailed plan so far: `2026-12-20-stip-ple-m1-foundation.md`.

| # | Milestone | What works at the end | Main risk |
|---|---|---|---|
| 1 | Foundation | The bar sits at the top of the main screen as a real app bar, the Windows taskbar is hidden (and always comes back), the Dot opens the Sheet with its four tabs, the clock and calendar Tiles are live, the Inks are in place, and it starts with Windows | Taskbar not restored after a crash |
| 2 | System | System meters, toggles (Wi-Fi, Bluetooth, Do not disturb, Night light), volume and brightness sliders, Pulses that replace the Windows volume/brightness pop-ups, the charging Pulse, window dots, hiding while an app is fullscreen | Replacing the Windows pop-ups cleanly |
| 3 | Tray | Every app's tray icon shows on the right of the bar, with left/right click and menus working (VPN must work) | The hardest Windows work in the project; study YASB's MIT-licensed method first |
| 4 | Seek | Alt + Space opens the floating search: apps, Settings pages, files by name in the user's own folders; offline only | Taking over Alt + Space reliably |
| 5 | Notes | To-do and quick note in one local SQLite file; Windows' clipboard history; screenshot and recording through Snipping Tool | Clipboard history privacy (never leaves the laptop) |
| 6 | Music | Now playing for any player (Windows media controls), the built-in YouTube Music player (search, queue, gapless, own playlists). Built before Milestones 4 and 5. Weather and optional lyrics came with the Inks, in their own plan (9a) | yt-dlp breaking when YouTube changes; keep it updatable |
| 7 | Phone | Phone battery, WhatsApp/Instagram/Gmail/call notifications with dots and Pulses, ring phone, send file, share clipboard, via KDE Connect | KDE Connect's interface on Windows |
| 8 | Claude | The Claude tab and the Ask bar run Claude Code with Aditya's subscription; risky actions ask first | Permission rules; check the subscription terms first |
| 9 | Polish and release | Settings page, choosing what the pill shows (weather and other parts), Mood (the seven Inks can be chosen since 9a), sounds, the dot-by-dot startup animation, installer, README with demo GIF and the memory comparison table | Staying under the memory budget with everything on |

Order: 1 and 2 make the bar usable every day; 3 is next because the taskbar can't stay hidden without the tray; the rest are independent and can be reordered.

To start a milestone in Claude Code: "Write the implementation plan for Milestone N of the roadmap, using the writing-plans skill."

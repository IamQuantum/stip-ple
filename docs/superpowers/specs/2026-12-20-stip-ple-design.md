# stip·ple: design

Dec 20, 2026 · @Aditya Bhatia

## Intent

stip·ple, a single top bar styled after Nothing OS, replaces the Windows 11 taskbar on Aditya’s main screen. A click on its centre pill opens a tabbed panel for music, system controls, notes, his phone and Claude.

Why: Aditya loves the look of his Nothing Phone (3) and wants his laptop to match it. He wants one light, fast place for the things he checks all day. He also wants an open-source project of his own to show, built and committed by him.

The agreed look is the “Final mix” board ([screenshot](../../design/boards/02-final-mix-night-and-paper.png), [layout reference](../../design/reference/final-mix.dc.html)): a dark theme, round dot-matrix type, a large dot clock and separate rounded cards.

## Goals, non-goals and anti-goals

**Goals (version 1)**

- Replace the Windows taskbar: clock, a dot per open window, and full system tray icons (VPN and other apps open and close from them).
- A centre pill that opens a tabbed panel on click: Home, Phone, Notes, Claude.
- Alt + Space opens a floating offline search bar from anywhere.
- A built-in YouTube Music player: search, play, queue and gapless playback, with no browser running.
- Claude can take actions, including on the desktop, with confirmation for risky ones.
- Phone battery, notifications and calls from the Nothing Phone (3).
- Replace the Windows volume and brightness pop-ups.
- Dark and light themes, an accent colour, and auto-start with Windows.
- Lighter than the taskbar it replaces: about 80 MB of RAM and near-zero CPU when idle.

**Non-goals (not in version 1)**

- Picking up playback on the laptop where the phone left off (version 2).
- Home server status (the server is not built yet).
- Pinned apps, a focus timer, countdowns, virtual desktop indicators.
- Showing the bar on a second monitor, in any version.
- Calendar events: the calendar only shows the month and today.
- Restyling the rest of Windows (wallpaper, system theme).

**Anti-goals (a failure even if it works)**

- It feels heavier than the stock taskbar, or drains the battery noticeably.
- Search sends anything online or through Claude.
- Claude deletes, installs or sends anything without asking first.
- A tray icon Aditya relies on can’t be reached.
- Claude appears as a co-author or collaborator anywhere in the repository.

## Look and behaviour

The bar is a thin, full-width strip across the top of the main screen, with three zones. It reserves its own height, like the taskbar, so maximised windows start below it.

| Zone | What sits there |
| --- | --- |
| Left | One-colour app icon per open window; the focused one shows its app name. Click an icon to switch to that window. |
| Centre | The pill: dot-font time, current song with a red dot, notification dots, weather, battery. |
| Right | Wi-Fi, battery and date, and an arrow that opens the Background apps flyout with every tray icon. The Wi-Fi icon opens the Wi-Fi list on Home. Volume and brightness show only in Pulses. |

**Opening and closing**

1. Clicking the pill opens the panel below it. Hovering only plays a small animation and opens nothing.
2. Clicking anywhere outside the panel, or pressing Esc, closes it.
3. Alt + Space opens a separate floating search bar, whether or not the panel is open. It takes over Windows’ own Alt + Space window menu.

**Island moments**: the pill stretches for about two seconds, then shrinks back, when:

- the song changes (title and artist);
- volume or brightness changes (a dot slider, replacing the Windows pop-up);
- a phone notification or call arrives (app name and a red dot);
- the charger connects (a ring of dots fills to the battery level, like the Glyph charging meter).

**Other rules**

- The bar hides while a game or video is fullscreen.
- It shows on the main screen only.
- An optional single lyrics line under the song, off by default.
- Seven themes, called Inks, listed under Identity; Night is the default.
- Type is Doto, an open dot-matrix font with round dots, for numbers and titles; Space Mono for labels; Inter for body text.

## Identity

stip·ple uses one set of names for its parts in the app, the README and the code, and ships seven themes called Inks, from strict black and white to bright colour.

| Name | What it is |
| --- | --- |
| the Dot | The centre pill |
| the Sheet | The panel that drops down from the Dot |
| Tiles | The cards inside the Sheet |
| Pulses | The island moments: the Dot stretching for a song, volume, notification or charger |
| Seek | The Alt + Space search bar |
| Inks | Themes |

**Inks** (background, text, accent)

| Ink | Background | Text | Accent | Feel |
| --- | --- | --- | --- | --- |
| Night (default) | #000000 | #F2F2F2 | #FF3B30 bright red | Black, white, one glowing red dot |
| Paper | #F5F5F0 | #111111 | #F01E14 signal red | The light version of Night |
| Lime | #0B0B0B | #F2F2F2 | #C6FF3D neon lime | Black with a loud green |
| Ember | #FFE9DB | #24120A | #D93600 glowing red-orange | Warm peach and hot coals |
| Cobalt | #0E1A3A | #EAF0FF | #5CF2FF electric cyan | Deep blue night |
| Bloom | #1A0F14 | #FBE9F0 | #FF3D9A hot pink | Pink on dark plum |
| Sage | #EEF1EA | #16201A | #12C45A vivid green | Soft green and paper |

Every accent is the brightest, most saturated colour on screen, like Lime’s neon on black, and the album-art dots take a tint of it.

A “Mood” switch, off by default, lets any Ink take its accent from the current song’s cover art.

**Other identity pieces**

- App icon: a 3×3 grid of round dots in the Ink’s text colour, with one dot in its accent.
- Startup: the bar fills in dot by dot from the centre outwards in under a second, ending on the red middle dot of the logo.
- Sounds: soft clicks for Pulses and toggles, off by default.
- README: the wordmark in Doto, a demo GIF, a line on why stip·ple exists, and a table comparing its memory use with the stock taskbar.

## Modules

Each card is its own rounded tile. The Ask Claude bar sits at the bottom of the panel on every tab.

| Tab | Card | What it shows or does | Where the data comes from |
| --- | --- | --- | --- |
| Home | Clock | Large dot clock, day name, a row of dots for the seconds | System clock |
| Home | Weather | Temperature, condition, high and low | Open-Meteo (free, no account) |
| Home | Calendar | Month view with today marked; no events | System clock |
| Home | Now playing | Song, artist, art, dot progress bar, previous / pause / next; search YouTube Music and queue songs | The bar’s own player, or Windows media controls for Tide and other players |
| Home | System | CPU, RAM, battery and network as dot meters | Windows performance counters |
| Home | Toggles | Wi-Fi, Bluetooth, Do not disturb, Night light; volume and brightness sliders. Wi-Fi and Bluetooth name what is connected and open a list of networks in reach or paired devices | Windows settings APIs |
| Phone | Phone | Battery level and connection state | KDE Connect |
| Phone | Notifications | Latest WhatsApp, Instagram, Gmail and call notifications, each with a dot | KDE Connect |
| Phone | Actions | Ring my phone, send a file, share clipboard | KDE Connect |
| Notes | To-do | Tick off tasks, add a task | Saved locally |
| Notes | Quick note | One free-text note | Saved locally |
| Notes | Clipboard | Recent copied items; click to copy again | Windows’ own clipboard history (nothing extra is stored) |
| Notes | Capture | Screenshot and screen recording | Windows’ Snipping Tool |
| Claude | Chat | Conversation with Claude, which can also take actions | Claude Code, signed in with Aditya’s subscription |

**Search (Alt + Space)**: apps, Settings pages and files. It runs entirely on the laptop, never through Claude, with no web results. File search matches names in the user’s own folders (Desktop, Documents, Downloads, Pictures, Music, Videos, OneDrive). It reads those folders each time it opens, because Windows Search took 4 to 8 seconds with indexing off.

**Settings (for the bar only)**: what the pill shows (song, phone dots, weather, battery), which tabs show, Mood, sounds, start with Windows, the search shortcut (Alt + Space, Ctrl + Space or none) and Quit. The Ink and lyrics have their own controls in the Sheet.

The Final mix board still shows a “Next up” events card on Home; it becomes the month calendar card.

## Constraints

- **Laptop**: ASUS ROG Strix G16 (G614PM), Windows 11 Home, version 26H2 (build 26300.9711), 16 GB RAM. A second monitor is used rarely; the bar never shows on it.
- **Resources**: about 80 MB of RAM and near-zero CPU when idle, plus the audio engine while music plays. System meters update only while the panel is open, at most every 2 seconds. Nothing redraws when nothing changes.
- **Privacy**: search stays offline. Notes, to-dos and clipboard history stay on the laptop. No analytics.
- **Claude**: runs through Aditya’s existing Claude subscription, not a paid API key. Check the current terms for using Claude Code this way before building on it.
- **Phone**: needs KDE Connect on the phone and the laptop, on the same Wi-Fi network.
- **Fonts and branding**: open fonts only (Doto, Space Mono, Inter). Inspired by Nothing, but never Nothing’s own fonts, logos or name.
- **Repository**: open source on GitHub. Aditya makes every commit. No Claude co-author lines, collaborator entries or credits.

## Approaches

Aditya picked approach A, a standalone Tauri app, because the look is the point of the project and he wants it to be his own work.

| Approach | Strengths | Weaknesses |
| --- | --- | --- |
| **A. Own app with Tauri (Rust + web UI), chosen** | Matches the design exactly; lightest (about 40 to 80 MB); fully his own project | Most work; tray hosting is the hardest part |
| B. A widget on Zebar (open-source Tauri bar framework) | Less low-level Windows code; still styled with HTML and CSS | Tray support unconfirmed; phone, Claude and pop-up replacement still custom; a theme on someone else’s app |
| C. A theme for YASB (Python and Qt bar) | Fastest; tray, window list, notifications already exist | Qt styling can’t carry the dot type, tabbed panel or island animations; heavier; also a theme |

Approach A borrows the tray-hosting method from YASB’s open-source code, after checking that its licence allows it.

## How it is built

The app is one Tauri program: a Rust core does all the Windows work, and a web page drawn in WebView2 shows the bar and panel. The UI never touches Windows directly; it sends commands to the core and receives live events back.

![Architecture: one Rust core does the Windows work; the UI only draws](../../design/architecture.png)

The core’s modules each own one job and sleep when idle. Lines down show which outside service each column relies on.

**Decisions made**

- Tauri 2, Rust core, Svelte UI, WebView2 (already part of Windows 11).
- The bar registers as a Windows app bar, so windows don’t sit under it, and the stock taskbar is hidden.
- Now playing and the pop-up replacement use Windows’ own media and audio APIs, so the bar controls Tide or any other player. The built-in player finds songs with ytmusicapi-style search, gets Opus streams with yt-dlp and plays them with Windows’ own MediaPlayer, fetching each song whole and the next two ahead, so there is no gap and a weak connection does not cut songs off. With a one-time setup it also shows the owner’s YouTube playlists through Google’s official sign-in (read-only).
- Phone features go through KDE Connect; the bar never talks to the phone itself.
- Claude runs as the Claude Code command-line tool, signed in with Aditya’s subscription. The bar shows its replies and asks Aditya before risky actions.
- Everything Aditya types into the bar (notes, to-dos, settings) stays in one local file, `%APPDATA%\stip-ple\stip-ple.db`. The clipboard card reads Windows’ own clipboard history, so no second copy of copied text is kept.
- Internet calls, besides Claude: YouTube Music (search, covers and audio), GitHub (downloading and updating yt-dlp), Google’s YouTube Data API (only after signing in), weather from Open-Meteo (once a city is chosen) and lyrics from LRCLIB (only while turned on).

## Left to the builder and still open

**Builder’s calls, marked as Claude’s proposals**

- Frontend framework: Svelte, for its small bundle and lack of runtime overhead.
- Local storage: one SQLite file for notes, to-dos and settings.
- Hiding the taskbar: the most robust method that survives Windows updates, with the taskbar restored if the bar crashes or quits.
- Tray hosting: study YASB’s method, confirm its licence, then write a Rust version.
- KDE Connect on Windows: talk to it through its command-line tool, or its message bus if that proves too slow.
- Claude’s permission rules: actions that need confirmation are deleting or moving files, installing or uninstalling software, sending messages, changing system settings and running any command outside a short allow list.
- Packaging: a Windows installer from Tauri’s bundler, with auto-start on.

**Open questions for Aditya**

None. The project is named stip·ple, after stippling, the art technique of drawing with dots. The middle dot is its logo, drawn in the accent red. On GitHub, in code and in file names it is written stip-ple.

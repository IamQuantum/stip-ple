# stip·ple

**Your desktop, in dots.**

stip·ple replaces the Windows 11 taskbar with a single dot-matrix top bar. Click the Dot in the middle and the Sheet drops down: your music, system controls, notes, phone and Claude or ChatGPT, all in one place.

![A short tour of stip·ple](docs/images/stip-ple.gif)

*Everything shown in the pictures is sample content.*

## What it does

- **The Dot**: the time in round dots, the song that is playing and dots for new phone notifications. Weather and battery can join it.
- **The Sheet**: four tabs.
  - **Home**: clock, weather, calendar, now playing with timed lyrics, system meters, volume, brightness and quick toggles with your Wi-Fi networks and Bluetooth devices.
  - **Phone**: your Android phone's battery, WhatsApp, Instagram, Gmail and calls; ring it, send it files, the clipboard or a screenshot. Pictures you share from the phone are ready to paste.
  - **Notes**: to-dos, a quick note, clipboard history, screenshots and screen recording.
  - **Claude or ChatGPT**: ask it to do things on your PC. It asks you before it changes files or runs most commands.
- **The bar**: your open windows on the left; background apps, network, battery and date on the right.
- **Seek**: Alt + Space finds apps, settings and files, without the internet.
- **Pulses**: the Dot stretches for a moment for a new song, the volume, a notification or the charger.
- **Music**: a built-in YouTube Music player with its own volume, an equalizer, one loudness for all songs, similar songs, endless play, repeat, shuffle, a sleep timer and a queue that is still there after a restart. Also controls for any other player.
- **Settings**: choose what the pill shows, which tabs there are, the search shortcut, whether the Windows key opens the Sheet, soft clicks, and **Mood**, where the accent colour follows the song's cover.

## Your own layout

Click the tiles button next to the settings, then drag any tile to move it or its corner to change its size. It works in every tab, and each tab has its own reset.

## Seven Inks

Night (above), Paper, Lime, Ember, Cobalt, Bloom and Sage.

![Paper, Lime, Ember, Cobalt, Bloom and Sage](docs/images/inks.png)

Or make your own: click the Ink's name in the Sheet, then **New theme**. You see it as you make it, and can share it as a short text or a file.

## Install

Windows 11 only, on the main screen only.

1. Download `stip-ple_1.0.0_x64-setup.exe` from [Releases](https://github.com/IamQuantum/stip-ple/releases) and run it.
2. The installer is not signed, so Windows SmartScreen may stop it the first time. If you trust it, choose **More info**, then **Run anyway**. You can also build it yourself, below.

stip·ple starts with Windows; you can turn that off in its settings (the sliders icon in the Sheet). **Quit stip·ple**, also there, brings the Windows taskbar back. If stip·ple is ever ended by force, a small helper brings the taskbar back. Should it still stay hidden, run `stip-ple --restore-taskbar` or restart Windows Explorer.

### Optional parts

| For | You need |
| --- | --- |
| The Phone tab | [KDE Connect](docs/kde-connect-setup.md) on the phone and the PC, on the same Wi-Fi |
| Your own YouTube playlists | [A Google sign-in of your own](docs/google-sign-in.md). Searching and playing work without it |
| The Claude tab | [Claude Code](https://code.claude.com), installed and signed in with your own subscription |
| ChatGPT in its place | [Codex](https://github.com/openai/codex) (`npm install -g @openai/codex`), signed in with your own ChatGPT account |

## What goes on the internet

No analytics, and no account for stip·ple itself. It contacts:

- **YouTube Music and GitHub**, when you use the built-in player (GitHub for yt-dlp, which fetches the songs)
- **Google**, only after you sign in for your playlists
- **Open-Meteo**, once you choose a city
- **GitHub**, once a day, to see whether a newer version is out. You can turn this off in the settings
- **LRCLIB**, only while lyrics are on: the title, artist and length of the song
- **Claude** or **OpenAI**, whichever you chose: only what you ask in its tab and what it reads to answer

Notes, to-dos, settings and the songs you played last stay in one file on your PC. Seek never goes online.

## How heavy is it?

About 160 MB of memory after some use, and close to no processor time when idle (0.03 s in 30 s). Most of the memory is WebView2, the part of Windows that draws the interface.

The Windows taskbar belongs to Explorer, which keeps running underneath, so stip·ple **adds** this memory; it doesn't save any. Measured as private memory over stip·ple and all its WebView2 processes.

## Known limits

- The laptop's brightness keys may still show the Windows pop-up.
- The music player relies on yt-dlp. YouTube's terms do not allow this kind of access, and it can stop working at any time.
- The rest is in [docs/known-limits.md](docs/known-limits.md).

## Build from source

You need Windows 11, Rust (stable), Node.js LTS and the Microsoft C++ Build Tools.

```
npm install
npm run tauri dev      # run it
npm run tauri build    # make the installer
```

Built with Tauri 2, Rust and Svelte 5.

## Fonts and names

Doto, Space Mono and Inter, all under the SIL Open Font License. stip·ple is inspired by Nothing's design language. It is not affiliated with Nothing Technology, Anthropic, Google or KDE.

## Licence

[MIT](LICENSE)

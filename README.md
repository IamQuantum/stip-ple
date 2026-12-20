# stip·ple

**Your desktop, in dots.**

stip·ple replaces the Windows 11 taskbar with a single dot-matrix top bar inspired by Nothing OS. Click the Dot in the middle and the Sheet drops down: your music, system controls, notes, phone and an AI assistant, all in one light place.

> Status: in development. Milestone 1 (Foundation) is next.

![stip·ple in the Night ink](docs/design/boards/02-final-mix-night-and-paper.png)

## What it does

- **The Dot**: time in round dot type, the current song, notification dots, weather and battery, always at the top of your main screen.
- **The Sheet**: four tabs.
  - **Home**: dot clock, weather, calendar, now playing, system meters, quick toggles.
  - **Phone**: your Android phone's battery, notifications and calls, through KDE Connect.
  - **Notes**: to-do list, quick note, clipboard history, screenshots and screen recording.
  - **Claude**: ask Claude to do things on your PC.
- **Taskbar, replaced**: tray icons on the right, a dot per open window on the left.
- **Seek**: Alt + Space opens an offline search for apps, settings and files.
- **Pulses**: the Dot stretches for a moment when the song, volume or brightness changes, a notification arrives or you plug in the charger.
- **A built-in YouTube Music player** with gapless playback, plus controls for any other player.
- **Seven Inks**: Night, Paper, Lime, Ember, Cobalt, Bloom and Sage.

## Why stip·ple

Stippling is the art of drawing with nothing but dots. That's the whole look: dots for numbers, meters, progress and the logo.

## Light on purpose

Target: about 80 MB of memory and near-zero CPU when idle. Measured numbers will be published here, next to the stock taskbar's.

## Build from source

Requirements: Windows 11, Rust (stable), Node.js LTS, and the Tauri prerequisites (Microsoft C++ Build Tools; WebView2 ships with Windows 11).

```
npm install
npm run tauri dev
```

If the Windows taskbar ever stays hidden after stip·ple stops, run `stip-ple --restore-taskbar` or restart Windows Explorer.

## Fonts

Doto, Space Mono and Inter, all under the SIL Open Font License. stip·ple is inspired by Nothing's design language but is not affiliated with Nothing Technology.

## Licence

MIT

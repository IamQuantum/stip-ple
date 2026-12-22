# stip·ple performance

Target (from the design): about 80 MB of RAM and near-zero CPU when idle.

## How it is measured

Release build, Sheet closed, 60 seconds idle, then a 30-second CPU sample. Memory is summed over `stip-ple.exe` and every WebView2 process it started (walked by parent process id). Private bytes are the honest number; working set counts shared WebView2 pages once per process and overstates.

## Results

| Date | Build | Processes | Private | Working set | CPU over 30 s idle |
| --- | --- | --- | --- | --- | --- |
| 2026-12-20 | Milestone 1, Tauri default WebView2 flags | 8 | 217 MB | 419 MB | 0.02 s |
| 2026-12-20 | Milestone 1, `--disable-gpu --renderer-process-limit=1` | 7 | 119 MB | 381 MB | 0.05 s |
| 2026-12-20 | Milestone 2 (meters, window dots, Core Audio, key hook, WMI worker, Toggles) | 7 | 127 MB | 393 MB | 0.13 s |
| 2026-12-20 | Bar redesign (full-width bar, window icons and names, network and power events) | 7 | 123 MB | 395 MB | 0.13 s |
| 2026-12-20 | Milestone 3 (tray host, Background apps flyout in the Sheet window) | 7 | 122 MB | 393 MB | 0.11 s |
| 2026-12-21 | Milestone 6 (music player), nothing played | 7 | 123 MB | 403 MB | 0.08 s |
| 2026-12-21 | Milestone 6, a song playing, Sheet closed | 7 | 163 MB | 496 MB | 0.39 s |
| 2026-12-21 | Milestone 4 (Seek), after using and closing it | 7 | 145 MB | 481 MB | 0.06 s |
| 2026-12-22 | Milestone 7 (Phone), phone connected, after using the Phone tab | 7 | 148 MB | 452 MB | 0.03 s |
| 2026-12-22 | Milestone 8 (Claude), test copy, five minutes after a chat | 7 | 129 MB | 421 MB | not comparable: the test copy polls |
| 2026-12-22 | Milestone 9a (themes, weather, lyrics), installed, after some use | 7 | 162 MB | 490 MB | 0.03 s |

Machine: ASUS ROG Strix G16, Windows 11 26H2 (26300), 2560×1600 at 150%.

CPU meets the target. Milestone 2 added 8 MB private (not broken down yet) and about 0.1 s of CPU per 30 s; the window-dot hooks wake on every focus change, and the machine was in use during the sample. Until 2026-12-22 the closed Sheet's page still counted as visible, so once Home had been shown its System tile went on reading every second; now the page is told when it is hidden, and nothing polls. Memory is over it: about 119 MB private after the flags. The bar and the Sheet are two WebView2 windows, and WebView2's browser, GPU and utility processes cost most of it.

Seek misses its goal of staying within 5 MB of 123 MB: after it has been used, about 10 MB more stays in `stip-ple.exe` (Windows' shell code, loaded to list apps and draw icons) and the rest in WebView2. It levels off and does not grow with more searches. From the key press to a field that takes typing: usually 20 to 100 ms, 160 ms at most in 13 tries.

While a Claude chat is in use, `claude.exe` adds about 160 MB private. It is gone five minutes after the last answer.

## Against the Windows taskbar

The taskbar has no process of its own: it is part of `explorer.exe`, which was at 326 MB private on 2026-12-22 with the desktop and open folders, and keeps running under stip·ple. So stip·ple adds its memory; it does not replace the taskbar's. The 80 MB target was not met: WebView2 alone takes more.

## Tried without success

- WebView2's low memory target (`ICoreWebView2_19.MemoryUsageTargetLevel`) while the Sheet is hidden, 2026-12-22: 137.4 and 138.9 MB without it, 137.3 and 140.1 MB with it. Left out.

## Ideas not tried yet

- Create the Sheet's webview on first open and destroy it some time after it closes.
- Draw the bar natively and keep WebView2 only for the Sheet.

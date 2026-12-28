# Known limits

## Brightness keys still show the Windows pop-up

The volume keys arrive as ordinary key presses, so stip·ple takes them and the Windows volume pop-up never shows. The laptop's brightness keys don't: the ASUS firmware changes the brightness directly, and Windows draws its brightness pop-up itself. stip·ple only learns about the change afterwards (through `GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS`), so both the Dot's Pulse and the Windows brightness pop-up appear.

## Brightness on external monitors

Brightness is read and set through WMI (`root\WMI`), which only covers built-in laptop panels. On an external monitor or a desktop PC the brightness slider is hidden and no brightness Pulse shows.

## Window icons

The left of the bar draws each window's own icon in one colour, using the icon's shape (its transparency) as a stencil. Icons that are a solid tile (more than 60% of their canvas, like Terminal or Claude) use the symbol drawn on the tile instead. A solid shape with nothing drawn on it stays a plain silhouette (KDE Connect's phone shows as a bar). Store (UWP) apps can show the generic window glyph, because their windows belong to `ApplicationFrameHost` rather than to the app. App names come from each program's file description; a program without one shows its file name (for example `kdeconnect-app`).

## Tray

- stip·ple collects tray icons by standing in for the Windows tray and passing everything on to it, so Windows' own tray stays complete when stip·ple quits.
- Apps that started earlier add their icons again when stip·ple asks (it does at startup and once more two seconds later). An app that ignores the request shows up only when it next changes its icon or tooltip.
- Riot Vanguard and Radeon Software did not answer that request on 2026-12-22.
- Balloon notifications from tray apps are not shown.
- Restarting Explorer while stip·ple runs has not been tested yet.

## Music

- Songs come from YouTube Music through yt-dlp. YouTube's terms do not allow this kind of access, and it can stop working whenever YouTube changes something. stip·ple then updates yt-dlp (at most once a day) and tries again. Only downloads signed with the key yt-dlp uses today are accepted: if its developers change the key, stip·ple needs an update too.
- The first song usually takes 5 to 10 seconds to start, sometimes up to 20 (about one link in four from YouTube is bad and has to be replaced), and the very first one longer, because yt-dlp (24 MB) is downloaded then. The next two songs are fetched ahead, so they follow without a gap and Next is instant.
- Each song is fetched whole (3 to 10 MB) into `%LOCALAPPDATA%\stip-ple\songs` and deleted once it is no longer near the current one, so very long mixes take a while to start.
- On a lost connection the player waits and tries again for about four minutes, then stops. It skips only songs YouTube refuses.
- Songs with an age limit, or not available in your country, are skipped with a message.
- YouTube limits a connection that asks for many songs in a short time. The player then stops and says so; it works again later, by itself. There is no way around the limit in stip·ple.
- After a restart the queue is back, paused: up to 500 songs. The place in the song is exact after Quit; if stip·ple was ended by force, it is where the song was last started, paused or moved.
- Endless play adds ten similar songs when fewer than two are left, not while repeating. YouTube Music chooses them from the last song, without an account. Playing a song of your own choice removes the similar ones still to come.
- Shuffle mixes the songs still to come once; it can't be undone, and songs added later aren't mixed.
- The sleep timer ends when stip·ple does.
- The equalizer and even loudness are for songs in the built-in player only. A change is heard after about half a second.
- Most of today's songs are already as loud as they can be. A raised band then mostly changes the balance: short peaks are turned down so that nothing distorts, and the rest gives way a little.
- Even loudness brings songs to about -9 LUFS, at most 12 dB down and 6 dB up. Each song is measured once; one that can't be measured plays as it is.
- Pausing with a media key or from Windows' own controls stops at once, without the short fade.
- The last 50 songs played are kept on the PC until **Clear**.
- The Dot and the Now playing tile show our own song, unless it is paused while another app plays. The buttons are for the song that is shown.
- Closing the Background apps flyout does not give the keyboard back to the last app, because that would close the menu an app has just opened.
- "Liked songs" is YouTube Music's own list (`LM`). Google does not document that its API serves it, so it could stop working one day.

## Seek

- Files are found by name only, not by what is in them, and only in Desktop, Documents, Downloads, Pictures, Music, Videos and OneDrive. Hidden files, folders starting with a dot, and tool folders (`node_modules`, `site-packages`, `target`, `venv`, `dist`, `build`) are left out.
- At most 300,000 files and folders are listed.
- The list is read each time Seek opens, so a file made while it is open shows up the next time.
- Alt + Space no longer opens the window menu (move, size, close) of other apps. If another program already holds the shortcut at startup, Seek opens only from the label on Home; another shortcut can be chosen in the settings.
- Seek does nothing while a fullscreen app hides the bar.

## Notes

- The clipboard card shows Windows' own clipboard history: at most 25 items, and unpinned ones are gone after a restart. Pin items, delete them or see files with Windows + V. If history is off, the card offers the Windows page that turns it on.
- Text a password manager marks as private never reaches the history, so it never shows in the card.
- Screenshot and Record press Windows' own shortcuts (Windows + Shift + S and R); Snipping Tool then saves to `Pictures\Screenshots` and `Videos\Screen Recordings` and copies the picture to the clipboard.
- To-dos and the note are kept in `%APPDATA%\stip-ple\stip-ple.db`. There is one note, and no formatting.

## Phone

- Needs KDE Connect on the phone and the laptop, paired, on the same Wi-Fi. With more than one paired phone, only the first is used.
- Only WhatsApp, Instagram, Gmail and calls are shown, the four newest. The time is when stip·ple saw a notification arrive, so ones that were already on the phone have none.
- A ringing call only pulses. KDE Connect does not say when a call is answered, so only a missed call gets a row, and it stays until the phone disconnects or newer ones push it out.
- The three newest things from the phone, files and copied texts, are listed until stip·ple ends. They are kept in memory only. Text counts as from the phone when KDE Connect's service put it on the clipboard; text marked as private is not listed. KDE Connect decides where they are saved.
- "Sending to phone" means KDE Connect took the file; it doesn't say whether it arrived. Pictures made for the phone stay in `%LOCALAPPDATA%\stip-ple\to-phone` for an hour, and are removed when the next one is sent.
- "Screenshot to phone" waits a minute for Windows' area picker, and needs the picker to copy its picture, which is its default.
- Notifications the phone marks as silent get a row but no Pulse or dot.
- After sign-in, or when KDE Connect closes, stip·ple looks for it every 30 seconds for five minutes; after that only when the Phone tab opens.
- Which programs run on the laptop is not checked: any program of the same user can talk on KDE Connect's bus, and so could send a made-up alert.

## Wi-Fi and Bluetooth lists

- Saved networks connect from the list. A new network opens Windows' own panel for its password, so stip·ple never sees it.
- Bluetooth devices are connected and added in Windows' own panel; the list only shows paired ones and which are connected.
- Windows lets programs list networks only while location access is on for desktop apps; the list says so when it is off. Windows may show its location icon while the list is open.
- With more than one Wi-Fi adapter, only the first is used.

## Claude

- It runs the Claude Code installed on the laptop with the subscription signed in there, so it shares that subscription's limits. It never uses an API key: one in the environment is not passed on, and a chat that would use one ends with a message.
- Anthropic's terms (read on 2026-12-22) allow signing in to the unmodified Claude Code with one's own subscription, but don't mention an app like this one. They can change.
- The way questions reach stip·ple is the one Anthropic's Agent SDK uses; it is not in the command-line docs, so an update of Claude Code can break it. What stip·ple doesn't understand is refused.
- Claude Code itself decides what needs asking: changing files, most commands and opening web pages do; reading its own empty folder and commands it knows only read do not.
- An allowed command that is still running when stip·ple quits can finish, and programs Claude opened stay open.
- While a chat is in use it takes about 160 MB more; it ends five minutes after the last answer. The next message goes on with the same chat.
- After a restart the Claude tab starts empty, although Claude still remembers. Claude Code keeps its own copy of every chat in `%USERPROFILE%\.claude\projects`.
- Plain text only, and the last 100 messages.

## ChatGPT

- It runs the Codex installed on the PC and shares the limits of the ChatGPT account signed in there. Free accounts work too (tried on 2026-12-22), with limits OpenAI doesn't state. A paid API key is never used.
- It needs a sign-in of its own from the ChatGPT tab, even if Codex is signed in elsewhere: it has its own settings folder, `%APPDATA%\stip-ple\codex`, where Codex also keeps the sign-in and the chats.
- It can't search the web or look at pictures, because Codex does those without asking.
- Commands are shown exactly as Codex runs them, so with PowerShell's full path in front.
- The way it is talked to is called experimental by OpenAI (tried with Codex 0.179.0), so an update can break it. What stip·ple doesn't understand is refused.

## Themes and tiles

- While Mood is on, the accent of an own theme follows the song too; not while it is being made.
- Each tile has a smallest size, so that it stays usable. Now playing, for one, is always at least half as wide as the Sheet.
- Tiles move up as far as they can, so a gap can only stay below them. A layout taller than the screen scrolls.
- The first-run setup shows only on a new install. **Set up again** in the settings brings it back.

## Weather and lyrics

- Weather comes from Open-Meteo for the typed city, in Celsius. Only the typed name and the chosen city's coordinates are sent; Windows' location is not used. It is asked for when the Sheet opens, at most every 30 minutes. After a failure the last weather stays, with its time, until stip·ple restarts.
- Weather uses WinHTTP instead of the client the rest of the app uses. That one refused `api.open-meteo.com` with a secure-connection error on this laptop although the certificate is valid and not revoked; why is not known.
- Lyrics are off until turned on. While on, the title, artist and length of each song seen in the open Sheet go to LRCLIB. Songs without timed lyrics there show an empty line, and a version of another length can be off by a moment.

## Settings, Mood and sounds

- With weather in the pill, Open-Meteo is asked about every 30 minutes, and every 5 minutes while there is no answer. Without it, only while the Sheet is open.
- Mood takes the strongest colour of the cover and makes it lighter or darker until it can be seen on the Ink. A cover almost without colour leaves the Ink's own accent.
- Sounds have their own volume, below the system volume, and not while a fullscreen app hides the bar.
- Turning off the Claude tab stops an answer that is on its way.
- The search shortcut is one of three choices; there is no free one.
- **Windows key opens stip·ple** is off at first. Start then opens with Ctrl + Esc. It also opens with the Windows key while a fullscreen app hides the bar, or while the window in front runs as administrator, because Windows keeps those keys from other programs.
- Only one stip·ple runs at a time: starting it again does nothing.

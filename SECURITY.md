# Security

## Reporting a problem

Please don't open a public issue. Use **Security → Report a vulnerability** on this repository instead. Only the latest release gets fixes.

## What stip·ple trusts, and what it doesn't

- **You, and programs running as you.** stip·ple runs with your rights and never asks for administrator rights. It can't protect its data from another program that runs as you.
- **Its own pages only.** The windows load no remote pages or scripts. A content security policy allows bundled code, and pictures from Google's and YouTube's image servers.
- **What comes from the internet, the phone, the clipboard and Claude is shown as text**, never as HTML.
- **yt-dlp** is downloaded on first use and updated from its GitHub releases. A download is used only if its checksum list carries the signature of yt-dlp's developers; their key is built into stip·ple.
- **Google sign-in** happens in your browser, with read-only access to YouTube. The lasting token is in Windows Credential Manager.

## Claude is not in a sandbox

The Claude tab runs your own Claude Code with your rights. It starts in an empty folder of its own, without your Claude Code settings, and asks before it changes files, opens most web pages or runs commands that aren't plainly read-only. The card shows the full command or change. What you allow can do anything you can do, so read it first: a web page or a file Claude has read can try to talk it into something.

## Known gaps

- The installer is not signed. GitHub shows its SHA-256 next to the download.
- Notes, to-dos and settings are in an unencrypted database in `%APPDATA%\stip-ple`.
- Files your phone shares are saved by KDE Connect. stip·ple never opens one by itself, and offers to open only pictures, text and PDF.

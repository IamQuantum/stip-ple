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
- Balloon notifications from tray apps are not shown.
- Restarting Explorer while stip·ple runs has not been tested yet.

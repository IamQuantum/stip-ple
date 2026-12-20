# Known limits

## Brightness keys still show the Windows pop-up

The volume keys arrive as ordinary key presses, so stip·ple takes them and the Windows volume pop-up never shows. The laptop's brightness keys don't: the ASUS firmware changes the brightness directly, and Windows draws its brightness pop-up itself. stip·ple only learns about the change afterwards (through `GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS`), so both the Dot's Pulse and the Windows brightness pop-up appear.

## Brightness on external monitors

Brightness is read and set through WMI (`root\WMI`), which only covers built-in laptop panels. On an external monitor or a desktop PC the brightness slider is hidden and no brightness Pulse shows.

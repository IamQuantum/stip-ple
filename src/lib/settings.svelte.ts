import { getSettings, onSettings, playClick, type Settings } from './ipc';

/** What the person chose, the same in both windows. Starts as the defaults. */
export const prefs: Settings = $state({
  pillSong: true,
  pillPhone: true,
  pillWeather: false,
  pillBattery: false,
  tabPhone: true,
  tabNotes: true,
  tabClaude: true,
  mood: false,
  sounds: false,
  soundStyle: 'soft',
  soundVolume: 80,
  soundPulses: true,
  soundToggles: true,
  shortcut: 'alt-space',
  updates: true,
  phonePictures: true,
});

/** Reads the choices and follows changes. Mount after it, or parts that are off show for a moment. */
export async function startSettings(): Promise<void> {
  onSettings((s) => Object.assign(prefs, s));
  Object.assign(prefs, await getSettings().catch(() => null));
}

/** A click, if sounds are on, and on for this. */
export const click = (what?: 'soundPulses' | 'soundToggles') => void (prefs.sounds && (!what || prefs[what]) && playClick());

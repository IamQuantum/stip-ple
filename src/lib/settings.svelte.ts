import { getSettings, onSettings, playClick, setSettings, type Settings } from './ipc';

/** What the person chose, the same in both windows. Starts as the defaults. */
export const prefs: Settings = $state({
  pillSong: true,
  pillPhone: true,
  pillWeather: false,
  pillBattery: false,
  tabPhone: true,
  tabNotes: true,
  tabClaude: true,
  agent: 'claude',
  mood: false,
  sounds: false,
  soundStyle: 'soft',
  soundVolume: 80,
  soundPulses: true,
  soundToggles: true,
  shortcut: 'alt-space',
  winKey: false,
  updates: true,
  phonePictures: true,
  setup: false,
  tiles: {},
  inks: [],
});

export const agentName = () => (prefs.agent === 'chatgpt' ? 'ChatGPT' : 'Claude');

/** Reads the choices and follows changes. Mount after it, or parts that are off show for a moment. */
export async function startSettings(): Promise<void> {
  onSettings((s) => Object.assign(prefs, s));
  Object.assign(prefs, await getSettings().catch(() => null));
}

// one after the other: each save carries every choice, so it must know the one before
let last: Promise<unknown> = Promise.resolve();
/** Keeps a change. Rejects with the reason when it is refused. */
export function save(change: () => Partial<Settings>): Promise<void> {
  const done = last.then(async () => {
    const c = change();
    await setSettings({ ...prefs, ...c });
    Object.assign(prefs, c);
  });
  last = done.catch(() => {});
  return done;
}

/** A click, if sounds are on, and on for this. */
export const click = (what?: 'soundPulses' | 'soundToggles') => void (prefs.sounds && (!what || prefs[what]) && playClick());

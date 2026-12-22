import { setCover } from './inks';
import { nowPlaying, onNowPlaying, type NowPlaying } from './ipc';
import { prefs } from './settings.svelte';

const SIDE = 24;

async function read(art: string): Promise<Uint8ClampedArray> {
  const img = new Image();
  img.crossOrigin = 'anonymous'; // or its pixels may not be read
  img.src = art;
  await img.decode();
  const canvas = new OffscreenCanvas(SIDE, SIDE).getContext('2d')!;
  canvas.drawImage(img, 0, 0, SIDE, SIDE);
  return canvas.getImageData(0, 0, SIDE, SIDE).data;
}

/** While Mood is on, the accent follows the cover of the song. A paused song keeps it. */
export function startMood(pixels = read): () => void {
  let art = $state<string | null>(null);
  const follow = (now: NowPlaying | null) => (art = now?.art ?? null);
  return $effect.root(() => {
    $effect(() => {
      if (!prefs.mood) return;
      nowPlaying().then(follow, () => {});
      const off = onNowPlaying(follow);
      return () => {
        art = null;
        off.then((f) => f());
      };
    });
    $effect(() => {
      if (!art) return setCover(null);
      let on = true;
      pixels(art).then(
        (p) => on && setCover(p),
        () => on && setCover(null),
      );
      return () => void (on = false);
    });
  });
}

import { test, expect, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import { applyInk, INKS, startInk } from './inks';
import { contrast, coverAccent } from './mood';
import { startMood } from './mood.svelte';
import { prefs } from './settings.svelte';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
const handlers: Record<string, (e: { payload: unknown }) => void> = {};
vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(async (name: string, cb: (e: { payload: unknown }) => void) => {
    handlers[name] = cb;
    return () => {};
  }),
}));

type C = [number, number, number];
const cover = (...parts: [C, number][]) => new Uint8ClampedArray(parts.flatMap(([c, n]) => Array.from({ length: n }, () => [...c, 255]).flat()));
const parts = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));

test('a red cover gives a red accent, even with more black than red', () => {
  const [r, g, b] = parts(coverAccent(cover([[10, 10, 10], 400], [[200, 30, 30], 176]), INKS.night)!.accent);
  expect(r).toBeGreaterThan(150);
  expect(Math.max(g, b)).toBeLessThan(r / 2);
});

test('a colourless cover changes nothing', () => {
  for (const c of [[0, 0, 0], [128, 128, 128], [255, 255, 255], [30, 12, 12]] as C[]) expect(coverAccent(cover([c, 576]), INKS.night)).toBeNull();
  // one red letter on white is not the cover's colour
  expect(coverAccent(cover([[255, 255, 255], 570], [[255, 0, 0], 6]), INKS.night)).toBeNull();
});

test('a cover with a little soft colour still gives it', () => {
  // as a real one: mostly greys, some dull blue
  const [r, , b] = parts(coverAccent(cover([[90, 90, 95], 546], [[60, 80, 125], 30]), INKS.night)!.accent);
  expect(b).toBeGreaterThan(r);
  expect(b).toBeGreaterThan(200); // and livelier than its average
});

test('the accent can be seen in every Ink', () => {
  const hues: C[] = [[255, 0, 0], [255, 128, 0], [255, 255, 0], [128, 255, 0], [0, 255, 0], [0, 255, 128], [0, 255, 255], [0, 128, 255], [0, 0, 255], [128, 0, 255], [255, 0, 255], [255, 0, 128]];
  for (const [name, ink] of Object.entries(INKS))
    for (const hue of hues)
      for (const share of [0.35, 1]) {
        const got = coverAccent(cover([hue.map((v) => v * share) as C, 576]), ink);
        expect(got, `${name} ${hue}`).not.toBeNull();
        expect(contrast(got!.accent, ink.card)).toBeGreaterThanOrEqual(3);
        expect(contrast(got!.onAccent, got!.accent)).toBeGreaterThanOrEqual(4.5);
      }
});

test('follows the song only while Mood is on, and keeps to the Ink', async () => {
  const accent = () => document.documentElement.style.getPropertyValue('--ink-accent').toUpperCase();
  const settle = () => new Promise((r) => setTimeout(r, 0));
  const blue = cover([[20, 60, 230], 576]);
  let now: unknown = { art: 'blue' };
  vi.mocked(invoke).mockImplementation(async (c) => (c === 'now_playing' ? now : 'night'));
  const read = vi.fn(async (art: string) => {
    if (art !== 'blue') throw 'gone';
    return blue;
  });
  await startInk();
  const stop = startMood(read);
  await settle();
  expect(read).not.toHaveBeenCalled();
  prefs.mood = true;
  await settle();
  const onNight = accent();
  expect(onNight).not.toBe(INKS.night.accent);
  handlers.ink({ payload: 'paper' });
  expect(accent()).toBe(coverAccent(blue, INKS.paper)!.accent.toUpperCase());
  handlers.ink({ payload: 'night' });
  // a cover that can't be read, no cover, nothing playing
  for (const payload of [{ art: 'lost' }, { art: null }, null]) {
    handlers['now-playing']({ payload: { art: 'blue' } });
    await settle();
    expect(accent()).toBe(onNight);
    handlers['now-playing']({ payload });
    await settle();
    expect(accent()).toBe(INKS.night.accent);
  }
  handlers['now-playing']({ payload: { art: 'blue' } });
  await settle();
  prefs.mood = false;
  await settle();
  expect(accent()).toBe(INKS.night.accent);
  stop();
  applyInk('night', document.documentElement);
});

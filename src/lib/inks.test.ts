import { describe, test, expect, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import { prefs } from './settings.svelte';
import { INKS, preview, DEFAULT_INK, applyInk, startInk, type InkName } from './inks';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
let changed: (e: { payload: string }) => void;
vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(async (_: string, cb: typeof changed) => {
    changed = cb;
    return () => {};
  }),
}));
const accent = () => document.documentElement.style.getPropertyValue('--ink-accent');

const NAMES = ['night', 'paper', 'lime', 'ember', 'cobalt', 'bloom', 'sage'];
const KEYS = ['panel', 'border', 'card', 'chip', 'text', 'sub', 'quiet', 'off', 'art', 'accent', 'onAccent'];

describe('inks', () => {
  test('has exactly the seven Inks, each with the 11 keys', () => {
    expect(Object.keys(INKS).sort()).toEqual([...NAMES].sort());
    for (const name of NAMES) expect(Object.keys(INKS[name as InkName]).sort()).toEqual([...KEYS].sort());
  });

  test('known colours and default', () => {
    expect(INKS.night.accent).toBe('#FF3B30');
    expect(INKS.cobalt.accent).toBe('#5CF2FF');
    expect(DEFAULT_INK).toBe('night');
  });

  test('applyInk sets one CSS variable per key', () => {
    const div = document.createElement('div');
    applyInk('lime', div);
    expect(div.style.getPropertyValue('--ink-accent')).toBe('#C6FF3D');
    expect(div.style.getPropertyValue('--ink-on-accent')).toBe('#141414');
  });

  test('unknown Ink falls back to Night', () => {
    const div = document.createElement('div');
    applyInk('nope' as InkName, div);
    expect(div.style.getPropertyValue('--ink-accent')).toBe('#FF3B30');
  });

  test('the first paint has the chosen Ink', async () => {
    vi.mocked(invoke).mockResolvedValueOnce('paper');
    await startInk();
    expect(accent()).toBe('#F01E14');
  });

  test('follows a change made in the other window', () => {
    expect(document.documentElement).not.toHaveClass('fading');
    changed({ payload: 'sage' });
    expect(accent()).toBe('#12C45A');
    expect(document.documentElement).toHaveClass('fading');
  });

  test('an unknown Ink is Night, and so is a failure', async () => {
    for (const answer of [Promise.resolve('constructor'), Promise.resolve(''), Promise.reject('no')]) {
      applyInk('lime', document.documentElement);
      vi.mocked(invoke).mockReturnValueOnce(answer);
      await startInk();
      expect(accent()).toBe('#FF3B30');
    }
  });

  test('an own theme is used, and Night when it is gone', async () => {
    prefs.inks = [{ name: 'Dusk', ...INKS.sage, accent: '#123456' }];
    vi.mocked(invoke).mockResolvedValueOnce('my:Dusk');
    await startInk();
    expect(accent()).toBe('#123456');
    prefs.inks = [];
    changed({ payload: 'my:Dusk' });
    expect(accent()).toBe('#FF3B30');
  });

  test('a theme being made shows until it is left', () => {
    changed({ payload: 'lime' });
    preview({ ...INKS.lime, accent: '#010203' });
    expect(accent()).toBe('#010203');
    preview(null);
    expect(accent()).toBe('#C6FF3D');
  });

  test('text can be read in every Ink', () => {
    const light = (hex: string) =>
      [1, 3, 5]
        .map((i) => parseInt(hex.slice(i, i + 2), 16) / 255)
        .map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4))
        .reduce((sum, v, i) => sum + v * [0.2126, 0.7152, 0.0722][i], 0);
    const contrast = (a: string, b: string) => {
      const [hi, lo] = [light(a), light(b)].sort((x, y) => y - x);
      return (hi + 0.05) / (lo + 0.05);
    };
    for (const [name, ink] of Object.entries(INKS))
      for (const text of [ink.text, ink.sub, ink.quiet])
        for (const back of [ink.panel, ink.card, ink.chip]) expect(contrast(text, back), `${name} ${text} on ${back}`).toBeGreaterThanOrEqual(4.45);
  });
});

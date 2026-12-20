import { describe, test, expect } from 'vitest';
import { INKS, DEFAULT_INK, applyInk, type InkName } from './inks';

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
});

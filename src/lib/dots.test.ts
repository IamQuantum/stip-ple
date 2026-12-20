import { test, expect } from 'vitest';
import { dotRow, dotsForPercent } from './dots';

test('dotRow', () => {
  expect(dotRow(10, 4)).toEqual([...Array(4).fill('on'), ...Array(6).fill('off')]);
  expect(dotRow(10, 4, true)[3]).toBe('hot');
  expect(dotRow(5, 9)).toEqual(Array(5).fill('on'));
  expect(dotRow(5, -2)).toEqual(Array(5).fill('off'));
  expect(dotRow(5, 0, true)).toEqual(Array(5).fill('off'));
});

test('dotsForPercent', () => {
  expect(dotsForPercent(41, 10)).toBe(4);
  expect(dotsForPercent(150, 10)).toBe(10);
  expect(dotsForPercent(-5, 10)).toBe(0);
});

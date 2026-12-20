import { test, expect } from 'vitest';
import { monthGrid } from './calendar';

test('December 2026 starts on a Tuesday', () => {
  const g = monthGrid(2026, 11);
  expect(g.slice(0, 3)).toEqual([null, 1, 2]);
  expect(g).toHaveLength(35);
  expect(g.filter((c) => c !== null).at(-1)).toBe(31);
});

test('February 2026 starts on a Sunday', () => {
  const g = monthGrid(2026, 1);
  expect(g.slice(0, 7)).toEqual([null, null, null, null, null, null, 1]);
  expect(g.filter((c) => c !== null)).toEqual(Array.from({ length: 28 }, (_, i) => i + 1));
  expect(g.length % 7).toBe(0);
});

test('rolls over into January 2027', () => {
  const next = new Date(new Date(2026, 11, 31, 23, 59, 59).getTime() + 1000);
  expect(monthGrid(next.getFullYear(), next.getMonth())[4]).toBe(1);
  expect(monthGrid(2027, 0)[4]).toBe(1);
});

import { test, expect } from 'vitest';
import { lineAt } from './lyrics';

test('finds the line and when it ends', () => {
  const l: [number, string][] = [[2, 'a'], [5, 'b']];
  expect(lineAt(l, 0)).toEqual(['', 2]);
  expect(lineAt(l, 2)).toEqual(['a', 5]);
  expect(lineAt(l, 99)).toEqual(['b', undefined]);
  expect(lineAt([], 1)).toEqual(['', undefined]);
});

import { test, expect } from 'vitest';
import { formatDate, formatTime, msUntilNextMinute } from './clock';

test('formatTime is 24-hour and zero-padded', () => {
  expect(formatTime(new Date(2026, 11, 20, 9, 5))).toBe('09:05');
  expect(formatTime(new Date(2026, 11, 20, 23, 59))).toBe('23:59');
});

test('msUntilNextMinute', () => {
  expect(msUntilNextMinute(new Date(2026, 11, 20, 10, 42, 30, 250))).toBe(29750);
  expect(msUntilNextMinute(new Date(2026, 11, 20, 10, 42, 0, 0))).toBe(60000);
});

test('formatDate is weekday, day and month in capitals', () => {
  expect(formatDate(new Date(2026, 11, 20))).toBe('SUN 20 DEC');
  expect(formatDate(new Date(2027, 0, 4))).toBe('MON 4 JAN');
});

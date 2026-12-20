import { test, expect, vi, beforeEach, afterEach } from 'vitest';
import { createPulse, PULSE_MS } from './pulse';

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

test('a Pulse shows for two seconds, then clears', () => {
  const seen: unknown[] = [];
  const p = createPulse((x) => seen.push(x));
  p.show({ kind: 'volume', level: 40 });
  expect(seen).toEqual([{ kind: 'volume', level: 40 }]);
  vi.advanceTimersByTime(PULSE_MS - 1);
  expect(seen).toHaveLength(1);
  vi.advanceTimersByTime(1);
  expect(seen.at(-1)).toBeNull();
  expect(PULSE_MS).toBe(2000);
});

test('a new Pulse replaces the old one and restarts the timer', () => {
  const seen: unknown[] = [];
  const p = createPulse((x) => seen.push(x));
  p.show({ kind: 'volume', level: 40 });
  vi.advanceTimersByTime(1500);
  p.show({ kind: 'volume', level: 42 });
  vi.advanceTimersByTime(1999);
  expect(seen).toEqual([
    { kind: 'volume', level: 40 },
    { kind: 'volume', level: 42 },
  ]);
  vi.advanceTimersByTime(1);
  expect(seen.at(-1)).toBeNull();
});

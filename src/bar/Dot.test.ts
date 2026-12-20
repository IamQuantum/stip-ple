import { test, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import Dot from './Dot.svelte';
import { formatTime } from '../lib/clock';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(() => Promise.resolve()) }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));

const handlers: Record<string, (e: { payload: unknown }) => void> = {};
const emit = (name: string, payload: unknown) => handlers[name]?.({ payload });

beforeEach(() => {
  vi.mocked(invoke).mockClear();
  vi.mocked(listen).mockImplementation(async (name, h) => {
    handlers[name] = h as (e: { payload: unknown }) => void;
    return () => {};
  });
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'Date'] });
  vi.setSystemTime(new Date(2026, 11, 20, 10, 42, 10));
});
afterEach(() => vi.useRealTimers());

test('clicking the Dot toggles the Sheet once', async () => {
  render(Dot);
  await fireEvent.click(screen.getByRole('button'));
  expect(invoke).toHaveBeenCalledTimes(1);
  expect(invoke).toHaveBeenCalledWith('toggle_sheet');
});

test('hover only animates', async () => {
  render(Dot);
  const dot = screen.getByRole('button');
  await fireEvent.mouseEnter(dot);
  expect(dot).toHaveClass('hovering');
  expect(invoke).not.toHaveBeenCalled();
});

test('shows the time', () => {
  render(Dot);
  expect(screen.getByRole('button')).toHaveTextContent(formatTime(new Date()));
});

test('a volume change pulses the Dot with a dot slider', async () => {
  render(Dot);
  await vi.advanceTimersByTimeAsync(0);
  emit('volume', { level: 60, muted: false });
  await vi.advanceTimersByTimeAsync(0);
  const dot = screen.getByRole('button');
  expect(dot).toHaveClass('pulsing');
  const slider = screen.getByLabelText('Volume 60%');
  expect(slider.querySelectorAll('.d')).toHaveLength(16);
  expect(slider.querySelectorAll('.d.on')).toHaveLength(10);
  expect(dot).not.toHaveTextContent(formatTime(new Date()));
  await vi.advanceTimersByTimeAsync(2000);
  expect(dot).not.toHaveClass('pulsing');
  expect(dot).toHaveTextContent(formatTime(new Date()));
});

test('muted shows every dot off', async () => {
  render(Dot);
  await vi.advanceTimersByTimeAsync(0);
  emit('volume', { level: 60, muted: true });
  await vi.advanceTimersByTimeAsync(0);
  const slider = screen.getByLabelText('Volume muted');
  expect(slider.querySelectorAll('.d.on')).toHaveLength(0);
});

test('a brightness change pulses the Dot', async () => {
  render(Dot);
  await vi.advanceTimersByTimeAsync(0);
  emit('brightness', 72);
  await vi.advanceTimersByTimeAsync(0);
  const slider = screen.getByLabelText('Brightness 72%');
  expect(slider.querySelectorAll('.d.on')).toHaveLength(12);
});

test('plugging the charger in pulses a 20-dot ring filled to the battery level', async () => {
  render(Dot);
  await vi.advanceTimersByTimeAsync(0);
  emit('charging', 64);
  await vi.advanceTimersByTimeAsync(600);
  const ring = screen.getByLabelText('Charging 64%');
  expect(ring.querySelectorAll('.d')).toHaveLength(20);
  expect(ring.querySelectorAll('.d.on')).toHaveLength(13);
});

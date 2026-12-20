import { test, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import Dot from './Dot.svelte';
import { formatTime } from '../lib/clock';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(() => Promise.resolve()) }));

beforeEach(() => {
  vi.mocked(invoke).mockClear();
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

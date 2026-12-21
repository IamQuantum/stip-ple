import { test, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import Sheet from './Sheet.svelte';

const answers: Record<string, unknown> = { get_volume: { level: 50, muted: false }, get_toggles: [] };
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async (c: string) => answers[c]) }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn(async () => () => {}) }));

beforeEach(() => {
  vi.mocked(invoke).mockClear();
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'setInterval', 'clearInterval', 'Date'] });
  vi.setSystemTime(new Date(2026, 11, 20, 10, 42, 10));
});
afterEach(() => vi.useRealTimers());

test('opens on Home', () => {
  render(Sheet);
  expect(screen.getByRole('tab', { name: 'Home' })).toHaveAttribute('aria-selected', 'true');
  expect(screen.getByRole('tab', { name: 'Notes' })).toHaveAttribute('aria-selected', 'false');
});

test('clicking Notes selects it and hides the Home Tiles', async () => {
  render(Sheet);
  expect(screen.getByTestId('clock-tile')).toBeInTheDocument();
  await fireEvent.click(screen.getByRole('tab', { name: 'Notes' }));
  expect(screen.getByRole('tab', { name: 'Notes' })).toHaveAttribute('aria-selected', 'true');
  expect(screen.queryByTestId('clock-tile')).not.toBeInTheDocument();
});

test('Escape hides the Sheet', async () => {
  render(Sheet);
  await fireEvent.keyDown(window, { key: 'Escape' });
  expect(invoke).toHaveBeenCalledWith('hide_sheet');
});

test('the Calendar marks today', () => {
  render(Sheet);
  const today = screen.getByText('20', { selector: '[aria-current="date"]' });
  expect(today).toBeInTheDocument();
  expect(document.querySelectorAll('[aria-current="date"]')).toHaveLength(1);
});

test('the Clock rolls over at midnight without remounting', async () => {
  vi.setSystemTime(new Date(2026, 11, 20, 23, 59, 30));
  render(Sheet);
  const tile = screen.getByTestId('clock-tile');
  expect(tile).toHaveTextContent('23:59');
  await vi.advanceTimersByTimeAsync(31_000);
  expect(screen.getByTestId('clock-tile')).toBe(tile);
  expect(tile).toHaveTextContent('00:00');
  expect(tile).toHaveTextContent('MONDAY');
});

test('Esc goes back from the music before it closes the Sheet', async () => {
  render(Sheet);
  await fireEvent.click(screen.getByRole('button', { name: 'Search for a song' }));
  expect(screen.getByRole('searchbox')).toBeInTheDocument();
  await fireEvent.keyDown(window, { key: 'Escape' });
  expect(screen.queryByRole('searchbox')).toBeNull();
  expect(invoke).not.toHaveBeenCalledWith('hide_sheet');
  await fireEvent.keyDown(window, { key: 'Escape' });
  expect(invoke).toHaveBeenCalledWith('hide_sheet');
});

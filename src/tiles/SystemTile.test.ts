import { test, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import SystemTile from './SystemTile.svelte';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

const sample = { cpu: 12, ram: 41, battery: 86, charging: false, net_bps: 2_400_000 };
let visibility: DocumentVisibilityState = 'visible';

beforeEach(() => {
  vi.mocked(invoke).mockReset().mockResolvedValue(sample);
  vi.useFakeTimers();
  visibility = 'visible';
  vi.spyOn(document, 'visibilityState', 'get').mockImplementation(() => visibility);
});
afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

test('shows each meter with its value', async () => {
  render(SystemTile);
  await vi.advanceTimersByTimeAsync(0);
  expect(screen.getByText('CPU').parentElement).toHaveTextContent('12%');
  expect(screen.getByText('RAM').parentElement).toHaveTextContent('41%');
  expect(screen.getByText('BAT').parentElement).toHaveTextContent('86%');
  expect(screen.getByText('NET').parentElement).toHaveTextContent('2.4M');
});

test('reads every 2 seconds while visible, never while hidden', async () => {
  render(SystemTile);
  await vi.advanceTimersByTimeAsync(0);
  expect(invoke).toHaveBeenCalledTimes(1);
  expect(invoke).toHaveBeenCalledWith('read_meters');
  await vi.advanceTimersByTimeAsync(2000);
  expect(invoke).toHaveBeenCalledTimes(2);
  visibility = 'hidden';
  document.dispatchEvent(new Event('visibilitychange'));
  await vi.advanceTimersByTimeAsync(10_000);
  expect(invoke).toHaveBeenCalledTimes(2);
  visibility = 'visible';
  document.dispatchEvent(new Event('visibilitychange'));
  await vi.advanceTimersByTimeAsync(0);
  expect(invoke).toHaveBeenCalledTimes(3);
});

test('no battery hides the BAT row', async () => {
  vi.mocked(invoke).mockResolvedValue({ ...sample, battery: null });
  render(SystemTile);
  await vi.advanceTimersByTimeAsync(0);
  expect(screen.queryByText('BAT')).not.toBeInTheDocument();
});

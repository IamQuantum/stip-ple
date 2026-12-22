import { test, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import Status from './Status.svelte';
import { prefs } from '../lib/settings.svelte';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
const handlers = new Map<string, (e: { payload: unknown }) => void>();
vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(async (name: string, cb: (e: { payload: unknown }) => void) => {
    handlers.set(name, cb);
    return () => handlers.delete(name);
  }),
}));

let power: { battery: number | null; charging: boolean } = { battery: 80, charging: false };

beforeEach(() => {
  power = { battery: 80, charging: false };
  handlers.clear();
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'Date'] });
  vi.setSystemTime(new Date(2026, 11, 20, 10, 42));
  vi.mocked(invoke).mockReset().mockImplementation(async (cmd: string) => {
    if (cmd === 'get_network') return 'wifi';
    if (cmd === 'get_power') return power;
  });
});
afterEach(() => vi.useRealTimers());

const settle = () => vi.advanceTimersByTimeAsync(0);

test('shows network, battery and date', async () => {
  render(Status);
  await settle();
  expect(screen.getByLabelText('Wi-Fi connected')).toBeInTheDocument();
  expect(screen.getByText('BAT').parentElement).toHaveTextContent('80%');
  expect(screen.getByText('SUN 20 DEC')).toBeInTheDocument();
});

test('no battery, no BAT', async () => {
  power = { battery: null, charging: false };
  render(Status);
  await settle();
  expect(screen.queryByText('BAT')).toBeNull();
});

test('network and power changes arrive as events', async () => {
  render(Status);
  await settle();
  handlers.get('network')!({ payload: 'none' });
  handlers.get('power')!({ payload: { battery: 81, charging: true } });
  await settle();
  expect(screen.getByLabelText('No network')).toBeInTheDocument();
  expect(screen.getByText('BAT').parentElement).toHaveTextContent('81%');
});

test('ethernet has its own glyph', async () => {
  render(Status);
  await settle();
  handlers.get('network')!({ payload: 'ethernet' });
  await settle();
  expect(screen.getByLabelText('Ethernet')).toBeInTheDocument();
});

test('the arrow toggles the tray', async () => {
  render(Status);
  await settle();
  await fireEvent.click(screen.getByRole('button', { name: 'Show background apps' }));
  expect(invoke).toHaveBeenCalledWith('toggle_tray');
});

test('the network icon opens the Wi-Fi list', async () => {
  render(Status);
  await settle();
  await fireEvent.click(screen.getByRole('button', { name: 'Wi-Fi connected' }));
  expect(invoke).toHaveBeenCalledWith('toggle_wifi');
});

test('leaves the battery to the pill when it shows there', async () => {
  prefs.pillBattery = true;
  render(Status);
  await settle();
  expect(screen.queryByText('BAT')).toBeNull();
  prefs.pillBattery = false;
});

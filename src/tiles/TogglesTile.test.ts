import { test, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import TogglesTile from './TogglesTile.svelte';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
const handlers = new Map<string, (e: { payload: unknown }) => void>();
vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(async (name: string, cb: (e: { payload: unknown }) => void) => {
    handlers.set(name, cb);
    return () => handlers.delete(name);
  }),
}));

let brightness: number | null = 60;
let visibility: DocumentVisibilityState = 'visible';
let setToggleReply = false;
let names: Record<string, string> = {};
let list: unknown = [];
let connectFails = false;
const net = (name: string, more = {}) => ({ name, connected: false, known: false, secured: true, signal: 3, ...more });

beforeEach(() => {
  vi.useFakeTimers();
  brightness = 60;
  setToggleReply = false;
  names = {};
  connectFails = false;
  list = [net('Home', { connected: true, known: true }), net('Work', { known: true }), net('Cafe')];
  handlers.clear();
  visibility = 'visible';
  vi.spyOn(document, 'visibilityState', 'get').mockImplementation(() => visibility);
  vi.mocked(invoke).mockReset().mockImplementation(async (cmd: string, args?: unknown) => {
    switch (cmd) {
      case 'get_toggles':
        return [['wifi', true], ['bluetooth', true], ['do-not-disturb', false], ['night-light', false]];
      case 'set_toggle':
        return setToggleReply;
      case 'connected_name':
        return names[(args as { kind: string }).kind] ?? null;
      case 'connections':
        if (typeof list === 'string') throw list;
        return list;
      case 'wifi_connect':
        if (connectFails) throw "Couldn't connect to Work";
      case 'get_volume':
        return { level: 40, muted: false };
      case 'get_brightness':
        return brightness;
    }
  });
});
afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

const settle = () => vi.advanceTimersByTimeAsync(0);

test('shows the four toggles with their state', async () => {
  render(TogglesTile);
  await settle();
  expect(screen.getByRole('button', { name: 'Wi-Fi' })).toHaveAttribute('aria-pressed', 'true');
  expect(screen.getByRole('button', { name: 'Bluetooth' })).toHaveAttribute('aria-pressed', 'true');
  expect(screen.getByRole('button', { name: 'Focus' })).toHaveAttribute('aria-pressed', 'false');
  expect(screen.getByRole('button', { name: 'Night' })).toHaveAttribute('aria-pressed', 'false');
});

test('clicking Wi-Fi asks Rust and shows the state it reached', async () => {
  render(TogglesTile);
  await settle();
  setToggleReply = true; // Windows refused: the radio stayed on
  await fireEvent.click(screen.getByRole('button', { name: 'Wi-Fi' }));
  await settle();
  expect(invoke).toHaveBeenCalledWith('set_toggle', { toggle: 'wifi', on: false });
  expect(screen.getByRole('button', { name: 'Wi-Fi' })).toHaveAttribute('aria-pressed', 'true');
});

test('volume and brightness sliders show the levels and follow changes', async () => {
  render(TogglesTile);
  await settle();
  expect(screen.getByRole('slider', { name: 'Volume' })).toHaveAttribute('aria-valuenow', '40');
  expect(screen.getByRole('slider', { name: 'Brightness' })).toHaveAttribute('aria-valuenow', '60');
  handlers.get('volume')!({ payload: { level: 72, muted: false } });
  await settle();
  expect(screen.getByRole('slider', { name: 'Volume' })).toHaveAttribute('aria-valuenow', '72');
});

test('no brightness slider when the screen has no brightness control', async () => {
  brightness = null;
  render(TogglesTile);
  await settle();
  expect(screen.queryByRole('slider', { name: 'Brightness' })).toBeNull();
});

test('dragging the volume slider sets the volume at most once per frame', async () => {
  render(TogglesTile);
  await settle();
  const slider = screen.getByRole('slider', { name: 'Volume' });
  // the slider's label and value sit outside the dots: only the dots are the track
  slider.getBoundingClientRect = () => ({ left: 0, width: 300, top: 0, height: 20, right: 300, bottom: 20, x: 0, y: 0, toJSON() {} });
  slider.querySelector<HTMLElement>('.dots-row')!.getBoundingClientRect = () => ({ left: 0, width: 200, top: 0, height: 20, right: 200, bottom: 20, x: 0, y: 0, toJSON() {} });
  await fireEvent.pointerDown(slider, { clientX: 20, pointerId: 1 });
  await fireEvent.pointerMove(slider, { clientX: 60, pointerId: 1 });
  await fireEvent.pointerMove(slider, { clientX: 100, pointerId: 1 });
  const sets = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === 'set_volume');
  expect(sets()).toHaveLength(0);
  await vi.advanceTimersToNextFrame();
  expect(sets()).toEqual([['set_volume', { level: 50 }]]);
  expect(slider).toHaveAttribute('aria-valuenow', '50');
});

test('toggles are read again each time the Sheet opens', async () => {
  render(TogglesTile);
  await settle();
  const reads = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === 'get_toggles').length;
  expect(reads()).toBe(1);
  visibility = 'hidden';
  document.dispatchEvent(new Event('visibilitychange'));
  visibility = 'visible';
  document.dispatchEvent(new Event('visibilitychange'));
  await settle();
  expect(reads()).toBe(2);
});

const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);
const openList = async (name: string) => {
  render(TogglesTile);
  await settle();
  await fireEvent.click(screen.getByRole('button', { name }));
  await settle();
};

test('the toggles name what is connected', async () => {
  names = { wifi: 'Home', bluetooth: 'Buds +1' };
  render(TogglesTile);
  await settle();
  expect(screen.getByRole('button', { name: 'Wi-Fi, Home' })).toHaveTextContent('Home');
  expect(screen.getByRole('button', { name: 'Bluetooth, Buds +1' })).toBeInTheDocument();
  names = { wifi: 'Cafe' };
  handlers.get('network')!({ payload: 'wifi' });
  await settle();
  expect(screen.getByRole('button', { name: 'Wi-Fi, Cafe' })).toBeInTheDocument();
});

test('the Wi-Fi list shows networks, and looks for new ones once', async () => {
  await openList('Wi-Fi networks');
  expect(screen.getAllByRole('listitem').map((l) => l.textContent?.trim())).toEqual(['Home Connected', 'Work Saved', 'Cafe']);
  expect(calls('wifi_scan')).toHaveLength(1);
  expect(calls('connections')).toHaveLength(2); // at once, and after looking
  await fireEvent.click(screen.getByRole('button', { name: 'Back' }));
  expect(screen.getByRole('slider', { name: 'Volume' })).toBeInTheDocument();
});

test('a saved network connects here, a new one in the panel of Windows', async () => {
  await openList('Wi-Fi networks');
  await fireEvent.click(screen.getByRole('button', { name: /^Home/ }));
  await fireEvent.click(screen.getByRole('button', { name: /^Cafe/ }));
  expect(calls('connection_panel')).toEqual([{ kind: 'wifi' }]);
  connectFails = true;
  await fireEvent.click(screen.getByRole('button', { name: /^Work/ }));
  await settle();
  expect(calls('wifi_connect')).toEqual([{ name: 'Work' }]);
  expect(screen.getByRole('status')).toHaveTextContent("Couldn't connect to Work");
});

test('a Bluetooth device connects in the panel of Windows', async () => {
  list = [net('Buds', { known: true, signal: null })];
  await openList('Bluetooth devices');
  await fireEvent.click(screen.getByRole('button', { name: /^Buds/ }));
  expect(calls('connection_panel')).toEqual([{ kind: 'bluetooth' }]);
  expect(calls('wifi_scan')).toEqual([]);
});

test('says why a list is empty', async () => {
  list = 'location';
  await openList('Wi-Fi networks');
  expect(screen.getByRole('status')).toHaveTextContent('Turn on location in Windows to see networks');
  expect(screen.queryAllByRole('listitem')).toEqual([]);
});

test('closing the Sheet closes the list', async () => {
  await openList('Wi-Fi networks');
  visibility = 'hidden';
  document.dispatchEvent(new Event('visibilitychange'));
  await settle();
  expect(screen.getByRole('slider', { name: 'Volume' })).toBeInTheDocument();
});

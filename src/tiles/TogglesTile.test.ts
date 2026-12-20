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

beforeEach(() => {
  vi.useFakeTimers();
  brightness = 60;
  setToggleReply = false;
  handlers.clear();
  visibility = 'visible';
  vi.spyOn(document, 'visibilityState', 'get').mockImplementation(() => visibility);
  vi.mocked(invoke).mockReset().mockImplementation(async (cmd: string) => {
    switch (cmd) {
      case 'get_toggles':
        return [['wifi', true], ['bluetooth', true], ['do-not-disturb', false], ['night-light', false]];
      case 'set_toggle':
        return setToggleReply;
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

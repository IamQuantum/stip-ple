import { test, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import WindowIcons from './WindowIcons.svelte';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));

const APPS = ['Terminal', 'Visual Studio Code', 'Brave Browser'];
const wins = (n: number, focused = 0) =>
  Array.from({ length: n }, (_, i) => ({ id: 100 + i, title: `Window ${i}`, app: APPS[i % 3], focused: i === focused }));

let list = wins(3, 0);
let icon: string | null = 'data:image/png;base64,AAA';
let emit: (payload: unknown) => void;

beforeEach(() => {
  list = wins(3, 0);
  icon = 'data:image/png;base64,AAA';
  vi.mocked(invoke).mockReset().mockImplementation(async (cmd) => {
    if (cmd === 'list_windows') return list;
    if (cmd === 'window_icon') return icon;
  });
  vi.mocked(listen).mockReset().mockImplementation(async (_name, handler) => {
    emit = (payload) => (handler as (e: { payload: unknown }) => void)({ payload });
    return () => {};
  });
});

const settle = () => new Promise((r) => setTimeout(r, 0));

test('shows one button per window, labelled with its title', async () => {
  render(WindowIcons);
  await settle();
  const buttons = screen.getAllByRole('button');
  expect(buttons.map((b) => b.getAttribute('aria-label'))).toEqual(['Window 0', 'Window 1', 'Window 2']);
  expect(buttons[0]).toHaveAttribute('aria-current', 'true');
});

test('the focused window shows its app name', async () => {
  render(WindowIcons);
  await settle();
  expect(screen.getByText('Terminal')).toBeInTheDocument();
  expect(screen.queryByText('Visual Studio Code')).toBeNull();
  expect(screen.queryByText('Brave Browser')).toBeNull();
});

test("icons are drawn as a mask of the app's own icon", async () => {
  render(WindowIcons);
  await settle();
  await settle();
  const glyph = screen.getAllByRole('button')[1].querySelector('.icon') as HTMLElement;
  expect(glyph.getAttribute('style')).toContain('data:image/png;base64,AAA');
  expect(glyph.getAttribute('style')).toContain('mask-image');
});

test('a window without an icon gets the generic glyph', async () => {
  icon = null;
  render(WindowIcons);
  await settle();
  await settle();
  expect(screen.getAllByRole('button')[1].querySelector('svg')).not.toBeNull();
});

test('more than twelve windows show +N', async () => {
  list = wins(15, 0);
  render(WindowIcons);
  await settle();
  expect(screen.getAllByRole('button')).toHaveLength(12);
  expect(screen.getByText('+3')).toBeInTheDocument();
});

test('clicking focuses the window', async () => {
  render(WindowIcons);
  await settle();
  await fireEvent.click(screen.getAllByRole('button')[2]);
  expect(invoke).toHaveBeenCalledWith('focus_window', { id: 102 });
});

test('closed windows are forgotten, so the cache does not grow forever', async () => {
  render(WindowIcons);
  await settle();
  const asks = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === 'window_icon').length;
  expect(asks()).toBe(3);
  emit(wins(3, 0).slice(0, 2));
  await settle();
  emit(wins(3, 0));
  await settle();
  // window 102 closed and an unrelated window reused its id: its icon is fetched afresh
  expect(asks()).toBe(4);
});

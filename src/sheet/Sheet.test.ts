import { test, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import Sheet from './Sheet.svelte';
import type { ChatState } from '../lib/ipc';

const answers: Record<string, unknown> = {
  get_volume: { level: 50, muted: false },
  get_toggles: [],
  todos: [{ id: 1, text: 'Milk', done: false }],
  note: '',
  clips: [],
  chat: { turns: [], busy: false, asks: [], problem: null, earlier: false },
};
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

const media = () => vi.mocked(invoke).mock.calls.map(([c]) => c).filter((c) => c.startsWith('media_'));

test('Space plays or pauses, Ctrl and the arrows change the song', async () => {
  render(Sheet);
  await fireEvent.keyDown(window, { key: ' ' });
  await fireEvent.keyDown(window, { key: 'ArrowRight', ctrlKey: true });
  await fireEvent.keyDown(window, { key: 'ArrowLeft', ctrlKey: true });
  await fireEvent.keyDown(window, { key: 'ArrowRight' });
  await fireEvent.keyDown(window, { key: ' ', repeat: true }); // held down
  expect(media()).toEqual(['media_toggle', 'media_next', 'media_previous']);
});

test('Space on a clicked button plays or pauses instead of pressing it again', async () => {
  render(Sheet);
  // false: the default action was prevented
  expect(await fireEvent.keyDown(screen.getByRole('tab', { name: 'Notes' }), { key: ' ' })).toBe(false);
  expect(media()).toEqual(['media_toggle']);
});

test('the search field keeps its keys once something is typed', async () => {
  render(Sheet);
  await fireEvent.click(screen.getByRole('button', { name: 'Search for a song' }));
  const field = screen.getByRole('searchbox');
  await fireEvent.keyDown(field, { key: ' ' });
  expect(media()).toEqual(['media_toggle']);
  await fireEvent.input(field, { target: { value: 'tum' } });
  expect(await fireEvent.keyDown(field, { key: ' ' })).toBe(true);
  await fireEvent.keyDown(field, { key: 'ArrowRight', ctrlKey: true });
  expect(media()).toEqual(['media_toggle']);
});

test('the Seek button opens Seek', async () => {
  render(Sheet);
  await fireEvent.click(screen.getByRole('button', { name: 'Search (Alt + Space)' }));
  expect(invoke).toHaveBeenCalledWith('toggle_seek');
});

test('Space in a note or on a tick box leaves the music alone', async () => {
  render(Sheet);
  await fireEvent.click(screen.getByRole('tab', { name: 'Notes' }));
  await vi.advanceTimersByTimeAsync(0);
  expect(await fireEvent.keyDown(screen.getByRole('textbox', { name: 'Quick note' }), { key: ' ' })).toBe(true);
  expect(await fireEvent.keyDown(screen.getByRole('checkbox', { name: 'Milk' }), { key: ' ' })).toBe(true);
  expect(media()).toEqual([]);
});

const quiet = answers.chat as ChatState;
const field = () => screen.getByRole('textbox', { name: 'Ask Claude' });
const say = async (text: string) => {
  await fireEvent.input(field(), { target: { value: text } });
  await fireEvent.submit(field().closest('form')!);
};
const sends = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === 'chat_send');

test('sending from Home opens the Claude tab', async () => {
  render(Sheet);
  await say('hello');
  expect(sends()).toEqual([['chat_send', { text: 'hello' }]]);
  expect(field()).toHaveValue('');
  expect(screen.getByRole('tab', { name: 'Claude' })).toHaveAttribute('aria-selected', 'true');
});

test('an empty message is not sent, nor one while Claude answers', async () => {
  answers.chat = { ...quiet, busy: true };
  render(Sheet);
  await vi.advanceTimersByTimeAsync(0);
  await say('  ');
  await say('next');
  expect(sends()).toEqual([]);
  expect(field()).toHaveValue('next');
  answers.chat = quiet;
});

test('opens on a question that waits', async () => {
  answers.chat = { ...quiet, busy: true, asks: [{ id: 'r1', title: 'Run a command', detail: 'dir' }] };
  render(Sheet);
  await vi.advanceTimersByTimeAsync(0);
  expect(screen.getByRole('tab', { name: 'Claude' })).toHaveAttribute('aria-selected', 'true');
  expect(screen.getByText('dir')).toBeInTheDocument();
  answers.chat = quiet;
});

test('Space in the Ask bar types', async () => {
  render(Sheet);
  await fireEvent.input(field(), { target: { value: 'open' } });
  expect(await fireEvent.keyDown(field(), { key: ' ' })).toBe(true);
  expect(media()).toEqual([]);
});

test('Home leaves the music, like Back', async () => {
  render(Sheet);
  await fireEvent.click(screen.getByRole('button', { name: 'Search for a song' }));
  expect(screen.queryByTestId('clock-tile')).toBeNull();
  await fireEvent.click(screen.getByRole('tab', { name: 'Home' }));
  expect(screen.getByTestId('clock-tile')).toBeInTheDocument();
});

test('a newer version is offered, and opens its page', async () => {
  answers.update = '1.2.0';
  render(Sheet);
  await vi.advanceTimersByTimeAsync(0);
  await fireEvent.click(screen.getByRole('button', { name: '1.2.0 IS OUT' }));
  expect(invoke).toHaveBeenCalledWith('update_open');
  answers.update = null;
});

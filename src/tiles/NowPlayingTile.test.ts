import { test, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import NowPlayingTile from './NowPlayingTile.svelte';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
let emit: (payload: unknown) => void;
vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(async (_n: string, cb: (e: { payload: unknown }) => void) => {
    emit = (payload) => cb({ payload });
    return () => {};
  }),
}));

const song = { own: true, title: 'Kesariya', artist: 'Arijit Singh', art: null, playing: true, position: 90, duration: 180 };
let now: typeof song | null = song;

beforeEach(() => {
  now = song;
  vi.mocked(invoke).mockReset().mockImplementation(async (c: string) => (c === 'now_playing' ? now : undefined));
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'Date'] });
});
afterEach(() => vi.useRealTimers());

const settle = () => vi.advanceTimersByTimeAsync(0);
const lit = () => document.querySelectorAll('.d.on, .d.hot').length;

test('shows the song and its controls', async () => {
  render(NowPlayingTile);
  await settle();
  expect(screen.getByText('Kesariya')).toBeInTheDocument();
  expect(screen.getByText('Arijit Singh')).toBeInTheDocument();
  await fireEvent.click(screen.getByRole('button', { name: 'Previous' }));
  await fireEvent.click(screen.getByRole('button', { name: 'Pause' }));
  await fireEvent.click(screen.getByRole('button', { name: 'Next' }));
  const sent = vi.mocked(invoke).mock.calls.map(([c]) => c).filter((c) => c !== 'now_playing');
  expect(sent).toEqual(['media_previous', 'media_toggle', 'media_next']);
});

test('progress follows the position', async () => {
  render(NowPlayingTile);
  await settle();
  expect(document.querySelectorAll('.d')).toHaveLength(30);
  expect(lit()).toBe(15);
  await vi.advanceTimersByTimeAsync(12_000);
  expect(lit()).toBe(17);
});

test('pause stops the progress timer', async () => {
  render(NowPlayingTile);
  await settle();
  emit({ ...song, playing: false });
  await settle();
  expect(vi.getTimerCount()).toBe(0);
  expect(screen.getByRole('button', { name: 'Play' })).toBeInTheDocument();
});

test('nothing playing shows Search for a song', async () => {
  now = null;
  const onopen = vi.fn();
  render(NowPlayingTile, { onopen });
  await settle();
  await fireEvent.click(screen.getByRole('button', { name: 'Search for a song' }));
  expect(onopen).toHaveBeenCalled();
});

test('the dots seek our own song only', async () => {
  render(NowPlayingTile);
  await settle();
  await fireEvent.keyDown(screen.getByRole('slider', { name: 'Position' }), { key: 'ArrowRight' });
  expect(invoke).toHaveBeenCalledWith('player_seek', { seconds: 95 });
  emit({ ...song, own: false });
  await settle();
  expect(screen.queryByRole('slider')).toBeNull();
});

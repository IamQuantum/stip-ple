import { test, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import Music from './Music.svelte';

type Args = { query?: string; index?: number; song?: unknown };
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
const handlers = new Map<string, (e: { payload: unknown }) => void>();
vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(async (name: string, cb: (e: { payload: unknown }) => void) => {
    handlers.set(name, cb);
    return () => {};
  }),
}));

const song = (title: string) => ({ id: `id-${title}`, title, artist: 'Arijit Singh', seconds: 268, art: null });
const state = (songs: unknown[], index = 0, more = {}) => ({ songs, index, status: 'playing', position: 0, message: null, repeat: 'off', endless: true, volume: 70, shape: { bands: [0, 0, 0, 0, 0, 0, 0], even: true }, sleep: null, ...more });
const tell = async (s: unknown) => {
  handlers.get('player')!({ payload: s });
  await vi.advanceTimersByTimeAsync(0);
};
const press = (name: string | RegExp) => fireEvent.click(screen.getByRole('button', { name }));
let account = 'signed-out';
let playlists: () => Promise<unknown>;
let search: (query: string) => Promise<unknown>;
const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);
const type = (value: string) => fireEvent.input(screen.getByRole('searchbox'), { target: { value } });

beforeEach(() => {
  handlers.clear();
  account = 'signed-out';
  playlists = async () => [{ id: 'LL', title: 'Liked', count: null, art: null }];
  search = async (q) => [song(q)];
  vi.mocked(invoke).mockReset().mockImplementation(async (cmd: string, args?: unknown) => {
    if (cmd === 'search_songs') return search((args as Args).query!);
    if (cmd === 'account') return account;
    if (cmd === 'playlists') return playlists();
    if (cmd === 'playlist_songs') return [song('a'), song('b')];
    if (cmd === 'similar_songs') return [song('like it')];
    if (cmd === 'recent_songs') return [song('heard')];
    if (cmd === 'google_sign_in') account = 'signed-in';
    if (cmd === 'player_state') return state([]);
    return null;
  });
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'Date'] });
});
afterEach(() => vi.useRealTimers());

const open = async () => {
  render(Music, { onback: vi.fn() });
  await vi.advanceTimersByTimeAsync(0);
};

test('the search field has focus', async () => {
  await open();
  expect(screen.getByRole('searchbox')).toHaveFocus();
});

test('typing searches once after a pause', async () => {
  await open();
  await type('kes');
  await vi.advanceTimersByTimeAsync(200);
  await type('kesariya');
  await vi.advanceTimersByTimeAsync(299);
  expect(calls('search_songs')).toEqual([]);
  await vi.advanceTimersByTimeAsync(1);
  expect(calls('search_songs')).toEqual([{ query: 'kesariya' }]);
  expect(screen.getByText('kesariya')).toBeInTheDocument();
  expect(screen.getByText('4:28')).toBeInTheDocument();
});

test('a slow old answer does not replace a newer one', async () => {
  let slow!: (v: unknown) => void;
  search = (q) => (q === 'old' ? new Promise((r) => (slow = r)) : Promise.resolve([song(q)]));
  await open();
  await type('old');
  await vi.advanceTimersByTimeAsync(300);
  await type('new');
  await vi.advanceTimersByTimeAsync(300);
  slow([song('old')]);
  await vi.advanceTimersByTimeAsync(0);
  expect(screen.getByText('new')).toBeInTheDocument();
  expect(screen.queryByText('old')).toBeNull();
});

test('click plays, plus queues', async () => {
  await open();
  await type('kesariya');
  await vi.advanceTimersByTimeAsync(300);
  await fireEvent.click(screen.getByRole('button', { name: 'Play kesariya by Arijit Singh' }));
  await fireEvent.click(screen.getByRole('button', { name: 'Add kesariya to the queue' }));
  expect(calls('play_song')).toEqual([{ song: song('kesariya') }]);
  expect(calls('queue_song')).toEqual([{ song: song('kesariya') }]);
});

test('queue rows jump and remove', async () => {
  await open();
  handlers.get('player')!({ payload: state([song('a'), song('b'), song('c')], 1) });
  await vi.advanceTimersByTimeAsync(0);
  expect(screen.queryByRole('button', { name: 'Jump to a' })).toBeNull(); // already played
  expect(screen.getByRole('button', { name: 'Jump to b' })).toHaveAttribute('aria-current', 'true');
  await fireEvent.click(screen.getByRole('button', { name: 'Jump to c' }));
  await fireEvent.click(screen.getByRole('button', { name: 'Remove c from the queue' }));
  expect(calls('queue_jump')).toEqual([{ index: 2 }]);
  expect(calls('queue_remove')).toEqual([{ index: 2 }]);
});

test("a failed search says Can't reach YouTube Music", async () => {
  search = () => Promise.reject('HTTP 500');
  await open();
  await type('x');
  await vi.advanceTimersByTimeAsync(300);
  expect(screen.getByRole('status')).toHaveTextContent("Can't reach YouTube Music");
});

test('no results says No songs found', async () => {
  search = async () => [];
  await open();
  await type('x');
  await vi.advanceTimersByTimeAsync(300);
  expect(screen.getByRole('status')).toHaveTextContent('No songs found');
});

test('signed out shows Sign in, and signing in shows the playlists', async () => {
  await open();
  await fireEvent.click(screen.getByRole('button', { name: 'Sign in with Google' }));
  await vi.advanceTimersByTimeAsync(0);
  expect(calls('google_sign_in')).toHaveLength(1);
  expect(screen.getByRole('button', { name: 'Open Liked' })).toBeInTheDocument();
});

test('not set up links to the guide', async () => {
  account = 'not-set-up';
  await open();
  await fireEvent.click(screen.getByRole('button', { name: 'Open the guide' }));
  expect(calls('google_guide')).toHaveLength(1);
});

test('an expired sign-in says Sign in again and leaves the queue alone', async () => {
  account = 'signed-in';
  playlists = async () => {
    account = 'signed-out';
    throw 'Signed out';
  };
  await open();
  handlers.get('player')!({ payload: state([song('a')]) });
  await vi.advanceTimersByTimeAsync(0);
  expect(screen.getByRole('status')).toHaveTextContent('Sign in again');
  expect(screen.getByRole('button', { name: 'Sign in with Google' })).toBeInTheDocument();
  expect(screen.getByRole('button', { name: 'Jump to a' })).toBeInTheDocument();
});

test('a playlist plays from the clicked song', async () => {
  account = 'signed-in';
  await open();
  await fireEvent.click(screen.getByRole('button', { name: 'Open Liked' }));
  await vi.advanceTimersByTimeAsync(0);
  expect(calls('playlist_songs')).toEqual([{ id: 'LL' }]);
  await fireEvent.click(screen.getByRole('button', { name: 'Play b by Arijit Singh' }));
  expect(calls('play_list')).toEqual([{ songs: [song('a'), song('b')], index: 1 }]);
  await fireEvent.click(screen.getByRole('button', { name: 'Back' }));
  expect(screen.getByRole('button', { name: 'Open Liked' })).toBeInTheDocument();
});

test('songs like the current one, asked for again only when the song changes', async () => {
  await open();
  await press('Similar');
  expect(screen.getByRole('status')).toHaveTextContent('Play a song');
  expect(calls('similar_songs')).toEqual([]);
  await tell(state([song('a'), song('b')]));
  await tell(state([song('a'), song('b')], 0, { status: 'paused' }));
  expect(calls('similar_songs')).toEqual([{ id: 'id-a' }]);
  await press('Play like it by Arijit Singh');
  expect(calls('play_song')).toEqual([{ song: song('like it') }]);
  await tell(state([song('a'), song('b')], 1));
  expect(calls('similar_songs')).toHaveLength(2);
});

test('songs heard lately, and a way to forget them', async () => {
  await open();
  await press('Recent');
  await vi.advanceTimersByTimeAsync(0);
  expect(screen.getByText('heard')).toBeInTheDocument();
  await press('Clear');
  await vi.advanceTimersByTimeAsync(0);
  expect(calls('recent_clear')).toHaveLength(1);
  expect(screen.queryByText('heard')).toBeNull();
});

test('the buttons of the queue show and change what is on', async () => {
  await open();
  await tell(state([song('a')], 0, { repeat: 'all' }));
  await press(/^Endless play/);
  await press(/^Shuffle/);
  await press('Repeat: all songs');
  expect(calls('player_endless')).toEqual([{ on: false }]);
  expect(calls('queue_shuffle')).toHaveLength(1);
  expect(calls('player_repeat')).toEqual([{ repeat: 'one' }]);
  const volume = screen.getByRole('slider', { name: 'Player volume' });
  expect(volume).toHaveAttribute('aria-valuenow', '70');
  await fireEvent.keyDown(volume, { key: 'ArrowLeft' });
  expect(calls('player_volume')).toEqual([{ volume: 68 }]);
});

test('the sleep timer is chosen and shown', async () => {
  await open();
  await tell(state([song('a')]));
  await press('Sleep timer');
  await press('End of song');
  expect(calls('player_sleep')).toEqual([{ minutes: 0 }]);
  await tell(state([song('a')], 0, { sleep: 0 }));
  expect(screen.getByRole('button', { name: 'Sleep timer' })).toHaveAttribute('aria-pressed', 'true');
  await press('Sleep timer');
  await press('Off');
  expect(calls('player_sleep')).toEqual([{ minutes: 0 }, { minutes: null }]);
});

test('songs move with the arrow keys and the focus goes along, but not onto the current one', async () => {
  await open();
  await tell(state([song('a'), song('b'), song('c')]));
  const grip = (name: string) => screen.getByRole('button', { name: `Move ${name}` });
  expect(screen.queryByRole('button', { name: 'Move a' })).toBeNull();
  await fireEvent.keyDown(grip('b'), { key: 'ArrowUp' });
  expect(calls('queue_move')).toEqual([]);
  await fireEvent.keyDown(grip('b'), { key: 'ArrowDown' });
  expect(calls('queue_move')).toEqual([{ from: 1, to: 2 }]);
  await tell(state([song('a'), song('c'), song('b')]));
  expect(grip('b')).toHaveFocus();
});

test('similar songs get their own heading', async () => {
  await open();
  await tell(state([song('a'), { ...song('b'), auto: true }, { ...song('c'), auto: true }]));
  expect(screen.getAllByText('SIMILAR SONGS')).toHaveLength(1);
});

test('the equalizer: presets, one band by keyboard within its limits, and even loudness', async () => {
  await open();
  await press('Sound');
  expect(screen.getByRole('button', { name: 'Flat' })).toHaveAttribute('aria-pressed', 'true');
  await press('Bass');
  const bass = [10, 10, 2, -4, -2, 2, 4];
  expect(calls('player_shape')).toEqual([{ shape: { bands: bass, even: true } }]);
  const low = screen.getByRole('slider', { name: '60 Hz' });
  expect(low).toHaveAttribute('aria-valuenow', '10');
  for (let i = 0; i < 5; i++) await fireEvent.keyDown(low, { key: 'ArrowUp' });
  expect(low).toHaveAttribute('aria-valuetext', '+12 dB');
  expect(calls('player_shape')).toHaveLength(2);
  await fireEvent.click(screen.getByRole('switch', { name: /^Even loudness/ }));
  expect(calls('player_shape').at(-1)).toEqual({ shape: { bands: [12, 10, 2, -4, -2, 2, 4], even: false } });
  // what the player says wins
  await tell(state([song('a')], 0, { shape: { bands: bass, even: false } }));
  expect(low).toHaveAttribute('aria-valuenow', '10');
});

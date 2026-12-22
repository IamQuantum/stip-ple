import { test, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import Dot from './Dot.svelte';
import { prefs } from '../lib/settings.svelte';
import { formatTime } from '../lib/clock';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(() => Promise.resolve()) }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));

const handlers: Record<string, (e: { payload: unknown }) => void> = {};
const emit = (name: string, payload: unknown) => handlers[name]?.({ payload });
const timeLayer = () => screen.getByText(formatTime(new Date())).closest('.fade') as HTMLElement;
// the Dot asks once for the song that is already playing, and for the phone
const asked = () => vi.mocked(invoke).mock.calls.filter(([c]) => c !== 'now_playing' && c !== 'phone');
const song = (title: string, playing = true) => ({
  own: true, title, artist: 'Arijit Singh', art: null, playing, position: 0, duration: 200,
});

beforeEach(() => {
  vi.mocked(invoke).mockClear();
  vi.mocked(listen).mockImplementation(async (name, h) => {
    handlers[name] = h as (e: { payload: unknown }) => void;
    return () => {};
  });
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'Date'] });
  vi.setSystemTime(new Date(2026, 11, 20, 10, 42, 10));
});
afterEach(() => {
  vi.useRealTimers();
  Object.assign(prefs, { pillSong: true, pillPhone: true, pillWeather: false, pillBattery: false, sounds: false });
});

test('clicking the Dot toggles the Sheet once', async () => {
  render(Dot);
  await fireEvent.click(screen.getByRole('button'));
  expect(asked()).toEqual([['toggle_sheet']]);
});

test('hover only animates', async () => {
  render(Dot);
  const dot = screen.getByRole('button');
  await fireEvent.mouseEnter(dot);
  expect(dot).toHaveClass('hovering');
  expect(asked()).toEqual([]);
});

test('shows the time', () => {
  render(Dot);
  expect(screen.getByRole('button')).toHaveTextContent(formatTime(new Date()));
});

test('a volume change pulses the Dot with a dot slider', async () => {
  render(Dot);
  await vi.advanceTimersByTimeAsync(0);
  emit('volume', { level: 60, muted: false });
  await vi.advanceTimersByTimeAsync(0);
  const dot = screen.getByRole('button');
  expect(dot).toHaveClass('pulsing');
  const slider = screen.getByLabelText('Volume 60%');
  expect(slider.querySelectorAll('.d')).toHaveLength(16);
  expect(slider.querySelectorAll('.d.on')).toHaveLength(10);
  expect(timeLayer()).toHaveAttribute('aria-hidden', 'true');
  await vi.advanceTimersByTimeAsync(2000);
  expect(dot).not.toHaveClass('pulsing');
  expect(timeLayer()).not.toHaveAttribute('aria-hidden');
});

test('muted shows every dot off', async () => {
  render(Dot);
  await vi.advanceTimersByTimeAsync(0);
  emit('volume', { level: 60, muted: true });
  await vi.advanceTimersByTimeAsync(0);
  const slider = screen.getByLabelText('Volume muted');
  expect(slider.querySelectorAll('.d.on')).toHaveLength(0);
});

test('a brightness change pulses the Dot', async () => {
  render(Dot);
  await vi.advanceTimersByTimeAsync(0);
  emit('brightness', 72);
  await vi.advanceTimersByTimeAsync(0);
  const slider = screen.getByLabelText('Brightness 72%');
  expect(slider.querySelectorAll('.d.on')).toHaveLength(12);
});

test('plugging the charger in pulses a 20-dot ring filled to the battery level', async () => {
  render(Dot);
  await vi.advanceTimersByTimeAsync(0);
  emit('charging', 64);
  await vi.advanceTimersByTimeAsync(600);
  const ring = screen.getByLabelText('Charging 64%');
  expect(ring.querySelectorAll('.d')).toHaveLength(20);
  expect(ring.querySelectorAll('.d.on')).toHaveLength(13);
});

test('a volume Pulse shows the exact level', async () => {
  render(Dot);
  await vi.advanceTimersByTimeAsync(0);
  emit('volume', { level: 42, muted: false });
  await vi.advanceTimersByTimeAsync(0);
  expect(screen.getByText('42')).toBeInTheDocument();
  expect(screen.getByText('VOL')).toBeInTheDocument();
});

test('a muted Pulse says MUTE', async () => {
  render(Dot);
  await vi.advanceTimersByTimeAsync(0);
  emit('volume', { level: 42, muted: true });
  await vi.advanceTimersByTimeAsync(0);
  expect(screen.getByText('MUTE')).toBeInTheDocument();
});

test('a charging Pulse shows the battery level', async () => {
  render(Dot);
  await vi.advanceTimersByTimeAsync(0);
  emit('charging', 64);
  await vi.advanceTimersByTimeAsync(0);
  expect(screen.getByText('64')).toBeInTheDocument();
});

test('fast presses keep one Pulse and update the number', async () => {
  render(Dot);
  await vi.advanceTimersByTimeAsync(0);
  emit('volume', { level: 42, muted: false });
  await vi.advanceTimersByTimeAsync(500);
  emit('volume', { level: 44, muted: false });
  await vi.advanceTimersByTimeAsync(0);
  expect(screen.getAllByLabelText(/^Volume/)).toHaveLength(1);
  expect(screen.getByText('44')).toBeInTheDocument();
  await vi.advanceTimersByTimeAsync(2000);
  expect(screen.getByRole('button')).not.toHaveClass('pulsing');
});

test('while pulsing the time is hidden from screen readers', async () => {
  render(Dot);
  await vi.advanceTimersByTimeAsync(0);
  expect(timeLayer()).not.toHaveAttribute('aria-hidden');
  emit('brightness', 30);
  await vi.advanceTimersByTimeAsync(0);
  expect(timeLayer()).toHaveAttribute('aria-hidden', 'true');
  await vi.advanceTimersByTimeAsync(2000);
  expect(timeLayer()).not.toHaveAttribute('aria-hidden');
});

test('shows the playing song beside the time, and only while it plays', async () => {
  render(Dot);
  await vi.advanceTimersByTimeAsync(0);
  emit('now-playing', song('Kesariya'));
  await vi.advanceTimersByTimeAsync(2100);
  expect(timeLayer()).toHaveTextContent('Kesariya');
  emit('now-playing', song('Kesariya', false));
  await vi.advanceTimersByTimeAsync(0);
  expect(timeLayer()).not.toHaveTextContent('Kesariya');
});

test('a new song pulses, the same song does not', async () => {
  render(Dot);
  await vi.advanceTimersByTimeAsync(0);
  const dot = screen.getByRole('button');
  emit('now-playing', song('Kesariya'));
  await vi.advanceTimersByTimeAsync(0);
  expect(dot).toHaveClass('pulsing');
  expect(screen.getByLabelText('Now playing Kesariya by Arijit Singh')).toBeInTheDocument();
  await vi.advanceTimersByTimeAsync(2000);
  emit('now-playing', song('Kesariya', false));
  emit('now-playing', song('Kesariya'));
  await vi.advanceTimersByTimeAsync(0);
  expect(dot).not.toHaveClass('pulsing');
});

const phone = (unread: string[]) => ({ link: 'on', name: 'Phone', battery: null, alerts: [], unread });

test('something new on the phone pulses with the app only', async () => {
  render(Dot);
  await vi.advanceTimersByTimeAsync(0);
  emit('phone-alert', { app: 'WHATSAPP' });
  await vi.advanceTimersByTimeAsync(0);
  expect(screen.getByRole('button')).toHaveClass('pulsing');
  expect(screen.getByLabelText('New from WHATSAPP')).toHaveTextContent('WHATSAPP');
});

test('one dot per app with something new, three at most', async () => {
  render(Dot);
  await vi.advanceTimersByTimeAsync(0);
  expect(document.querySelector('.unread')).toBeNull();
  emit('phone', phone(['GMAIL', 'WHATSAPP', 'CALL', 'INSTAGRAM']));
  await vi.advanceTimersByTimeAsync(0);
  expect(screen.getByLabelText('4 apps with unread notifications').children).toHaveLength(3);
  emit('phone', phone(['GMAIL']));
  await vi.advanceTimersByTimeAsync(0);
  expect(screen.getByLabelText('1 app with unread notifications').children).toHaveLength(1);
  emit('phone', phone([]));
  await vi.advanceTimersByTimeAsync(0);
  expect(document.querySelector('.unread')).toBeNull();
});

test('Claude pulses when it asks or is done, and a waiting question keeps a dot', async () => {
  render(Dot);
  await vi.advanceTimersByTimeAsync(0);
  emit('chat-waiting', true);
  emit('chat-alert', 'asks');
  await vi.advanceTimersByTimeAsync(0);
  expect(screen.getByRole('button')).toHaveClass('pulsing');
  expect(screen.getByText('CLAUDE ASKS')).toBeInTheDocument();
  await vi.advanceTimersByTimeAsync(2000);
  expect(screen.getByRole('button')).not.toHaveClass('pulsing');
  expect(screen.getByLabelText('Claude is asking')).toBeInTheDocument();
  emit('chat-waiting', false);
  emit('chat-alert', 'done');
  await vi.advanceTimersByTimeAsync(0);
  expect(screen.queryByLabelText('Claude is asking')).toBeNull();
  expect(screen.getByText('CLAUDE IS DONE')).toBeInTheDocument();
});

test('the song and the phone dots can be left out, the time stays', async () => {
  Object.assign(prefs, { pillSong: false, pillPhone: false });
  render(Dot);
  await vi.advanceTimersByTimeAsync(0);
  emit('now-playing', song('Kesariya'));
  emit('phone', phone(['GMAIL']));
  await vi.advanceTimersByTimeAsync(2100);
  expect(timeLayer().textContent!.trim()).toBe(formatTime(new Date()));
  expect(document.querySelector('.unread')).toBeNull();
});

test('weather and battery show only when chosen, and weather is asked for on a clock', async () => {
  let answer: unknown = { now: 22, old: false };
  vi.mocked(invoke).mockImplementation(async (c: string) => {
    if (c === 'weather' && answer === 'offline') throw answer;
    return c === 'weather' ? answer : c === 'get_power' ? { battery: 80.4, charging: false } : c === 'phone' ? phone([]) : undefined;
  });
  const asks = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === 'weather').length;
  const wait = (minutes: number) => vi.advanceTimersByTimeAsync(minutes * 60_000);
  render(Dot);
  await wait(60);
  expect(asks()).toBe(0);
  Object.assign(prefs, { pillWeather: true, pillBattery: true });
  await wait(0);
  expect(timeLayer()).toHaveTextContent('22°');
  expect(timeLayer()).toHaveTextContent('80%');
  await wait(30);
  expect(asks()).toBe(1);
  answer = 'offline';
  await wait(1);
  expect(asks()).toBe(2);
  expect(timeLayer()).toHaveTextContent('22°'); // the last one stays
  answer = { now: 21, old: false };
  await wait(5);
  expect(timeLayer()).toHaveTextContent('21°');
  emit('weather-place', null);
  await wait(0);
  expect(asks()).toBe(4);
  prefs.pillWeather = false;
  await wait(120);
  expect(asks()).toBe(4);
  expect(timeLayer()).not.toHaveTextContent('21°');
  vi.mocked(invoke).mockImplementation(() => Promise.resolve());
});

test('clicks once for each Pulse, not for every volume step, and only when turned on', async () => {
  const clicks = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === 'click').length;
  const volume = (level: number) => emit('volume', { level, muted: false });
  render(Dot);
  await vi.advanceTimersByTimeAsync(0);
  volume(10);
  await vi.advanceTimersByTimeAsync(2100);
  expect(clicks()).toBe(0);
  prefs.sounds = true;
  [20, 22, 24].forEach(volume);
  expect(clicks()).toBe(1);
  emit('charging', 80);
  expect(clicks()).toBe(2);
  await vi.advanceTimersByTimeAsync(2100);
  volume(26);
  expect(clicks()).toBe(3);
});

import { test, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { PhoneState } from '../lib/ipc';
import PhoneTab from './PhoneTab.svelte';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));

const ON: PhoneState = {
  link: 'on',
  name: 'Nothing Phone 3',
  battery: { level: 72, charging: false },
  alerts: [
    { id: '1', app: 'CALL', text: 'Missed call · Rahul', time: '10:38' },
    { id: '2', app: 'GMAIL', text: 'AWS: practice test', time: null },
  ],
  unread: ['CALL'],
};
let state: PhoneState;
let answers: Record<string, () => Promise<unknown>>;
let emit: (s: PhoneState) => void;
beforeEach(() => {
  vi.useFakeTimers();
  state = ON;
  answers = {};
  vi.mocked(invoke)
    .mockReset()
    .mockImplementation(async (c: string) => (c === 'phone' ? state : answers[c]?.()));
  vi.mocked(listen).mockImplementation(async (_, h) => {
    emit = (payload) => h({ payload } as never);
    return () => {};
  });
});
afterEach(() => vi.useRealTimers());
const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).length;
const show = async () => {
  render(PhoneTab);
  await vi.advanceTimersByTimeAsync(0);
};

test('shows the battery and the connection', async () => {
  await show();
  expect(screen.getByText('NOTHING PHONE 3')).toBeInTheDocument();
  expect(screen.getByText('72')).toBeInTheDocument();
  expect(screen.getByText('Battery % · connected over Wi-Fi')).toBeInTheDocument();
  emit({ ...ON, battery: { level: 73, charging: true } });
  await vi.advanceTimersByTimeAsync(0);
  expect(screen.getByText('Charging · connected over Wi-Fi')).toBeInTheDocument();
});

test('a phone that is away has no battery and no actions', async () => {
  state = { ...ON, link: 'away', battery: null, alerts: [], unread: [] };
  await show();
  expect(screen.getByText('—')).toBeInTheDocument();
  expect(screen.getByText('Phone not connected')).toBeInTheDocument();
  expect(screen.getByText('No new notifications')).toBeInTheDocument();
  screen.getAllByRole('button').forEach((b) => expect(b).toBeDisabled());
});

test('says when KDE Connect is not running', async () => {
  state = { ...ON, link: 'off', name: '', battery: null, alerts: [], unread: [] };
  await show();
  expect(screen.getByText("KDE Connect isn't running")).toBeInTheDocument();
  expect(screen.getByText('PHONE')).toBeInTheDocument();
});

test('lists notifications and keeps the new ones marked while the tab is open', async () => {
  await show();
  expect(calls('phone_seen')).toBe(1);
  emit({ ...ON, unread: [] }); // the answer to being seen
  await vi.advanceTimersByTimeAsync(0);
  const rows = screen.getAllByRole('listitem');
  expect(rows).toHaveLength(2);
  expect(rows[0]).toHaveTextContent('Missed call · Rahul');
  expect(rows[0]).toHaveTextContent('10:38');
  expect(rows[0].querySelector('.new')).not.toBeNull();
  expect(rows[1].querySelector('.new')).toBeNull();
  expect(calls('phone_seen')).toBe(1);
});

test('an action runs once and shows why it failed', async () => {
  await show();
  let fail = (_: string) => {};
  answers.phone_ring = () => new Promise((_, no) => (fail = no));
  const ring = screen.getByRole('button', { name: 'Ring my phone' });
  await fireEvent.click(ring);
  ring.click(); // unlike a made-up event, a real click stops at a disabled button
  expect(calls('phone_ring')).toBe(1);
  expect(ring).toBeDisabled();
  fail("Couldn't reach your phone");
  await vi.advanceTimersByTimeAsync(0);
  expect(screen.getByRole('status')).toHaveTextContent("Couldn't reach your phone");
  expect(ring).toBeEnabled();
  await vi.advanceTimersByTimeAsync(3100);
  expect(screen.getByRole('status')).toHaveTextContent('');
});

test('the other buttons send a file and the clipboard', async () => {
  await show();
  await fireEvent.click(screen.getByRole('button', { name: 'Send a file' }));
  await vi.advanceTimersByTimeAsync(0);
  await fireEvent.click(screen.getByRole('button', { name: 'Share clipboard' }));
  expect([calls('phone_send_file'), calls('phone_share_clipboard')]).toEqual([1, 1]);
});

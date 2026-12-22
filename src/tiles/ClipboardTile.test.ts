import { test, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import ClipboardTile from './ClipboardTile.svelte';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

let clips: { id: string; text: string | null }[] | null;
let copied = true;
beforeEach(() => {
  vi.useFakeTimers();
  copied = true;
  clips = [
    { id: 'a', text: 'aws ec2 describe-vpcs' },
    { id: 'b', text: null },
  ];
  vi.mocked(invoke).mockReset().mockImplementation(async (cmd: string) => {
    if (cmd === 'clips') return clips;
    if (cmd === 'clip_copy') return copied;
  });
});
afterEach(() => vi.useRealTimers());
const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);

test('shows recent items', async () => {
  render(ClipboardTile);
  await vi.advanceTimersByTimeAsync(0);
  expect(screen.getByRole('button', { name: 'Copy aws ec2 describe-vpcs' })).toBeInTheDocument();
  expect(screen.getByRole('button', { name: 'Copy Picture' })).toBeInTheDocument();
});

test('a click copies and says so', async () => {
  render(ClipboardTile);
  await vi.advanceTimersByTimeAsync(0);
  await fireEvent.click(screen.getByRole('button', { name: 'Copy aws ec2 describe-vpcs' }));
  await vi.advanceTimersByTimeAsync(0);
  expect(calls('clip_copy')).toEqual([{ id: 'a' }]);
  expect(screen.getByRole('status')).toHaveTextContent('Copied');
  await vi.advanceTimersByTimeAsync(1600);
  expect(screen.getByRole('status')).toHaveTextContent('');
});

test('a vanished item reloads the list', async () => {
  render(ClipboardTile);
  await vi.advanceTimersByTimeAsync(0);
  copied = false;
  clips = [{ id: 'c', text: 'newer' }];
  await fireEvent.click(screen.getByRole('button', { name: 'Copy Picture' }));
  await vi.advanceTimersByTimeAsync(0);
  expect(screen.getByRole('button', { name: 'Copy newer' })).toBeInTheDocument();
  expect(screen.queryByRole('button', { name: 'Copy Picture' })).toBeNull();
});

test('history off offers the Windows setting', async () => {
  clips = null;
  render(ClipboardTile);
  await vi.advanceTimersByTimeAsync(0);
  expect(screen.getByText('Clipboard history is off')).toBeInTheDocument();
  await fireEvent.click(screen.getByRole('button', { name: 'Turn it on' }));
  expect(calls('clipboard_settings')).toHaveLength(1);
});

test('the buttons start a screenshot and a recording', async () => {
  render(ClipboardTile);
  await vi.advanceTimersByTimeAsync(0);
  await fireEvent.click(screen.getByRole('button', { name: 'Screenshot' }));
  await fireEvent.click(screen.getByRole('button', { name: 'Record screen' }));
  expect(calls('capture')).toEqual([{ video: false }, { video: true }]);
});

import { test, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import ClaudeTile from './ClaudeTile.svelte';
import type { ChatState } from '../lib/ipc';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async () => {}) }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn(async () => () => {}) }));

const talk = (more: Partial<ChatState> = {}): ChatState => ({ turns: [], busy: false, asks: [], problem: null, earlier: false, ...more });
const ask = (id: string, detail = 'dir') => ({ id, title: 'Run a command', detail });
const button = (name: string) => screen.getByRole('button', { name });
const answers = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === 'chat_answer').map(([, a]) => a);

beforeEach(() => {
  vi.mocked(invoke).mockClear();
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
});
afterEach(() => vi.useRealTimers());

test('shows both sides, as plain text', () => {
  render(ClaudeTile, { talk: talk({ turns: [{ mine: true, text: 'hi' }, { mine: false, text: '<b>Hello</b>' }] }) });
  expect(screen.getByText('hi')).toHaveClass('mine');
  expect(screen.getByText('<b>Hello</b>')).toBeInTheDocument();
});

test('Allow and Don’t allow answer the question on screen once', async () => {
  const { rerender } = render(ClaudeTile, { talk: talk({ busy: true, asks: [ask('r1'), ask('r2', 'del x')] }) });
  expect(button('Allow')).toBeDisabled(); // a click meant for something else
  await vi.advanceTimersByTimeAsync(600);
  await fireEvent.click(button('Allow'));
  await fireEvent.click(button('Allow'));
  expect(answers()).toEqual([{ id: 'r1', allow: true }]);
  await rerender({ talk: talk({ busy: true, asks: [ask('r2', 'del x')] }) });
  expect(screen.getByText('del x')).toBeInTheDocument();
  expect(button('Allow')).toBeDisabled(); // the second half of a double click
  await vi.advanceTimersByTimeAsync(600);
  await fireEvent.click(button("Don't allow"));
  expect(answers()).toHaveLength(2);
  expect(answers()[1]).toEqual({ id: 'r2', allow: false });
});

test('growing text does not lock the buttons again', async () => {
  const { rerender } = render(ClaudeTile, { talk: talk({ busy: true, asks: [ask('r1')] }) });
  await vi.advanceTimersByTimeAsync(600);
  await rerender({ talk: talk({ busy: true, asks: [ask('r1')] }) });
  expect(button('Allow')).toBeEnabled();
});

test('long commands can be read in full', () => {
  const long = `${'echo a\n'.repeat(700)}del\u202E \u00A0x\r`;
  render(ClaudeTile, { talk: talk({ busy: true, asks: [ask('r1', long)] }) });
  const shown = document.querySelector('pre')!.textContent!;
  expect(shown).toBe(`${'echo a\n'.repeat(700)}del\\u{202e} \\u{a0}x\\u{d}`);
  expect(screen.getByText('RUN A COMMAND · 701 LINES')).toBeInTheDocument();
});

test('a question does not take the focus', async () => {
  const { rerender } = render(ClaudeTile, { talk: talk({ busy: true }) });
  await rerender({ talk: talk({ busy: true, asks: [ask('r1')] }) });
  await vi.advanceTimersByTimeAsync(600);
  expect(document.body).toHaveFocus();
});

test('Stop and New chat', async () => {
  const { rerender } = render(ClaudeTile, { talk: talk({ busy: true, turns: [{ mine: true, text: 'hi' }] }) });
  expect(screen.getByText('Thinking…')).toBeInTheDocument();
  await fireEvent.click(button('Stop'));
  expect(invoke).toHaveBeenLastCalledWith('chat_stop');
  await rerender({ talk: talk({ earlier: true }) });
  expect(screen.queryByText('Thinking…')).toBeNull();
  expect(screen.getByText(/goes on with your last chat/)).toBeInTheDocument();
  await fireEvent.click(button('NEW CHAT'));
  expect(invoke).toHaveBeenLastCalledWith('chat_new');
});

test('a problem shows, with Sign in when that is the fix', async () => {
  const { rerender } = render(ClaudeTile, { talk: talk({ problem: 'You are out of usage' }) });
  expect(screen.getByRole('alert')).toHaveTextContent('You are out of usage');
  expect(screen.queryByRole('button', { name: 'Sign in' })).toBeNull();
  await rerender({ talk: talk({ problem: 'Sign in to Claude Code first' }) });
  await fireEvent.click(button('Sign in'));
  expect(invoke).toHaveBeenLastCalledWith('chat_sign_in');
});

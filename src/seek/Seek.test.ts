import { test, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import Seek from './Seek.svelte';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
let ready: () => void;
vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(async (_n: string, cb: () => void) => {
    ready = cb;
    return () => {};
  }),
}));

const hit = (kind: string, name: string) => ({ kind, name, detail: '~\\Desktop', target: `t:${name}` });
let answer: (q: string) => Promise<unknown>;
let openAnswer: () => Promise<unknown>;
const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);
const settle = () => new Promise((r) => setTimeout(r, 0));
const field = () => screen.getByRole('combobox');
const type = async (value: string) => {
  await fireEvent.input(field(), { target: { value } });
  await settle();
};
const chosen = () => screen.getByRole('option', { selected: true });

beforeEach(() => {
  answer = async () => [hit('app', 'Brave'), hit('file', 'brave.txt')];
  openAnswer = async () => undefined;
  vi.mocked(invoke).mockReset().mockImplementation(async (cmd: string, args?: unknown) => {
    if (cmd === 'seek') return answer((args as { query: string }).query);
    if (cmd === 'seek_open') return openAnswer();
    return null;
  });
});

test('the field has focus and is empty on opening', () => {
  render(Seek);
  expect(field()).toHaveFocus();
  expect(field()).toHaveValue('');
});

test('arrows choose and Enter opens', async () => {
  render(Seek);
  await type('brave');
  expect(screen.getByText('APPS')).toBeInTheDocument();
  expect(screen.getByText('FILES')).toBeInTheDocument();
  expect(chosen()).toHaveTextContent('Brave');
  await fireEvent.keyDown(field(), { key: 'ArrowDown' });
  expect(chosen()).toHaveTextContent('brave.txt');
  await fireEvent.keyDown(field(), { key: 'ArrowDown' }); // stays on the last one
  await fireEvent.keyDown(field(), { key: 'Enter' });
  expect(calls('seek_open')).toEqual([{ target: 't:brave.txt' }]);
});

test('a click opens', async () => {
  render(Seek);
  await type('brave');
  await fireEvent.click(screen.getByRole('option', { name: /brave\.txt/ }));
  expect(calls('seek_open')).toEqual([{ target: 't:brave.txt' }]);
});

test('a slow old answer does not replace a newer one', async () => {
  let slow!: (v: unknown) => void;
  answer = (q) => (q === 'old' ? new Promise((r) => (slow = r)) : Promise.resolve([hit('app', 'New')]));
  render(Seek);
  await type('old');
  await type('new');
  slow([hit('app', 'Old')]);
  await settle();
  expect(screen.getByText('New')).toBeInTheDocument();
  expect(screen.queryByText('Old')).toBeNull();
});

test('results appear when the list is ready', async () => {
  let list: unknown[] = [];
  answer = async () => list;
  render(Seek);
  await type('brave');
  expect(screen.queryByRole('option')).toBeNull();
  list = [hit('app', 'Brave')];
  ready();
  await settle();
  expect(chosen()).toHaveTextContent('Brave');
});

test('no matches says Nothing found', async () => {
  answer = async () => [];
  render(Seek);
  await type('zzz');
  expect(screen.getByRole('status')).toHaveTextContent('Nothing found');
});

test('a failed open shows why and stays open', async () => {
  openAnswer = () => Promise.reject('It is no longer there');
  render(Seek);
  await type('brave');
  await fireEvent.keyDown(field(), { key: 'Enter' });
  await settle();
  expect(screen.getByRole('status')).toHaveTextContent('It is no longer there');
  expect(calls('hide_sheet')).toEqual([]);
});

test('Esc closes', async () => {
  render(Seek);
  await fireEvent.keyDown(field(), { key: 'Escape' });
  expect(calls('hide_sheet')).toHaveLength(1);
});

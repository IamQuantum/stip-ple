import { test, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import NoteTile from './NoteTile.svelte';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

let saveFails = false;
beforeEach(() => {
  saveFails = false;
  vi.useFakeTimers();
  vi.mocked(invoke)
    .mockReset()
    .mockImplementation(async (cmd: string) => {
      if (cmd === 'note') return 'Check the format';
      if (cmd === 'note_save' && saveFails) throw "Can't open your notes";
    });
});
afterEach(() => vi.useRealTimers());
const saves = () =>
  vi
    .mocked(invoke)
    .mock.calls.filter(([c]) => c === 'note_save')
    .map(([, a]) => a);
const box = () => screen.getByRole('textbox', { name: 'Quick note' });

test('shows the saved note', async () => {
  render(NoteTile);
  await vi.advanceTimersByTimeAsync(0);
  expect(box()).toHaveValue('Check the format');
});

test('saves once after typing stops', async () => {
  render(NoteTile);
  await vi.advanceTimersByTimeAsync(0);
  for (const v of ['a', 'ab', 'abc']) {
    await fireEvent.input(box(), { target: { value: v } });
    await vi.advanceTimersByTimeAsync(200);
  }
  expect(saves()).toEqual([]);
  await vi.advanceTimersByTimeAsync(500);
  expect(saves()).toEqual([{ text: 'abc' }]);
  await vi.advanceTimersByTimeAsync(2000);
  expect(saves()).toHaveLength(1);
});

test('what was typed last is saved when the note closes', async () => {
  const { unmount } = render(NoteTile);
  await vi.advanceTimersByTimeAsync(0);
  await fireEvent.input(box(), { target: { value: 'last words' } });
  unmount();
  expect(saves()).toEqual([{ text: 'last words' }]);
});

test('a failed save says so and keeps the text', async () => {
  saveFails = true;
  render(NoteTile);
  await vi.advanceTimersByTimeAsync(0);
  await fireEvent.input(box(), { target: { value: 'keep me' } });
  await vi.advanceTimersByTimeAsync(600);
  expect(screen.getByRole('status')).toHaveTextContent("Can't save the note");
  expect(box()).toHaveValue('keep me');
});

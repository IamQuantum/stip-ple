import { test, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import WindowDots from './WindowDots.svelte';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));

let emit: (payload: unknown) => void;
const wins = (n: number, focused = 0) =>
  Array.from({ length: n }, (_, i) => ({ id: 100 + i, title: `Window ${i}`, focused: i === focused }));

beforeEach(() => {
  vi.mocked(invoke).mockReset().mockImplementation(async (cmd) => (cmd === 'list_windows' ? wins(3, 1) : undefined));
  vi.mocked(listen).mockReset().mockImplementation(async (_name, handler) => {
    emit = (payload) => (handler as (e: { payload: unknown }) => void)({ payload });
    return () => {};
  });
});

const settle = () => new Promise((r) => setTimeout(r, 0));

test('one dot per window, the focused one lit', async () => {
  render(WindowDots);
  await settle();
  const dots = screen.getAllByRole('button');
  expect(dots).toHaveLength(3);
  expect(dots[1]).toHaveAttribute('aria-current', 'true');
  expect(dots[1]).toHaveClass('lit');
  expect(dots[0]).toHaveAccessibleName('Window 0');
});

test('clicking a dot focuses its window', async () => {
  render(WindowDots);
  await settle();
  await fireEvent.click(screen.getByRole('button', { name: 'Window 2' }));
  expect(invoke).toHaveBeenCalledWith('focus_window', { id: 102 });
});

test('updates from the windows event', async () => {
  render(WindowDots);
  await settle();
  emit(wins(5, 4));
  await settle();
  expect(screen.getAllByRole('button')).toHaveLength(5);
  expect(screen.getByRole('button', { name: 'Window 4' })).toHaveClass('lit');
});

test('thirty windows show twelve dots and a count', async () => {
  render(WindowDots);
  await settle();
  emit(wins(30));
  await settle();
  expect(screen.getAllByRole('button')).toHaveLength(12);
  expect(screen.getByText('+18')).toBeInTheDocument();
});

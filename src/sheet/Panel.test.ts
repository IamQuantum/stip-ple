import { test, expect, vi, beforeEach } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import Panel from './Panel.svelte';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
const answers: Record<string, unknown> = { tray_icons: [], get_toggles: [], get_volume: { level: 50, muted: false } };
const handlers = new Map<string, (e: { payload: unknown }) => void>();
vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(async (name: string, cb: (e: { payload: unknown }) => void) => {
    handlers.set(name, cb);
    return () => handlers.delete(name);
  }),
}));

beforeEach(() => {
  handlers.clear();
  vi.mocked(invoke).mockReset().mockImplementation(async (cmd: string) => answers[cmd] ?? null);
});

const settle = () => new Promise((r) => setTimeout(r, 0));

test('shows the Sheet, and the Background apps flyout when asked', async () => {
  render(Panel);
  await settle();
  expect(screen.getByRole('tablist')).toBeInTheDocument();
  handlers.get('panel-mode')!({ payload: 'tray' });
  await settle();
  expect(screen.queryByRole('tablist')).toBeNull();
  expect(screen.getByText('No background apps')).toBeInTheDocument();
  handlers.get('panel-mode')!({ payload: 'sheet' });
  await settle();
  expect(screen.getByRole('tablist')).toBeInTheDocument();
});

test('shows Seek when asked', async () => {
  render(Panel);
  await settle();
  handlers.get('panel-mode')!({ payload: 'seek' });
  await settle();
  expect(screen.getByRole('combobox')).toHaveFocus();
});

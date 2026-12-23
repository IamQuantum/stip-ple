import { test, expect, vi, beforeEach } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import Panel from './Panel.svelte';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
const answers: Record<string, unknown> = { tray_icons: [], get_toggles: [], connections: [], todos: [], get_volume: { level: 50, muted: false } };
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

test('says it is ready only once the new view is drawn', async () => {
  await new Promise((r) => setTimeout(r, 60)); // frames the earlier tests asked for
  vi.mocked(invoke).mockClear();
  const shown: boolean[] = [];
  vi.mocked(invoke).mockImplementation(async (cmd: string) => {
    if (cmd === 'panel_ready') shown.push(!!screen.queryByRole('combobox'));
    return answers[cmd] ?? null;
  });
  render(Panel);
  await settle();
  handlers.get('panel-mode')!({ payload: 'seek' });
  await vi.waitFor(() => expect(invoke).toHaveBeenCalledWith('panel_ready', { mode: 'seek' }));
  expect(shown).toEqual([true]);
});

test('the network icon in the bar opens the Wi-Fi list from any tab, and closes it again', async () => {
  render(Panel);
  await settle();
  screen.getByRole('tab', { name: 'Notes' }).click();
  await settle();
  handlers.get('wifi-list')!({ payload: true });
  await settle();
  expect(screen.getByRole('tab', { name: 'Home' })).toHaveAttribute('aria-selected', 'true');
  expect(screen.getByText('WI-FI')).toBeInTheDocument();
  expect(invoke).not.toHaveBeenCalledWith('hide_sheet');
  handlers.get('wifi-list')!({ payload: true });
  await settle();
  expect(invoke).toHaveBeenCalledWith('hide_sheet');
});

test('the Windows key opens on Home, from a tab or the settings, but keeps a theme being made', async () => {
  const home = () => screen.getByRole('tab', { name: 'Home' }).getAttribute('aria-selected');
  const press = async () => (handlers.get('go-home')!({ payload: null }), await settle());
  render(Panel);
  await settle();
  screen.getByRole('tab', { name: 'Notes' }).click();
  await settle();
  await press();
  expect(home()).toBe('true');
  screen.getByRole('button', { name: 'Settings' }).click();
  await settle();
  expect(home()).toBe('false');
  await press();
  expect(home()).toBe('true');
  screen.getByRole('button', { name: /INK$/ }).click();
  await settle();
  screen.getByRole('button', { name: 'New theme' }).click();
  await settle();
  await press();
  expect(home()).toBe('false');
});

import { test, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import Tray from './Tray.svelte';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
let emit: (payload: unknown) => void;
vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(async (_name: string, cb: (e: { payload: unknown }) => void) => {
    emit = (payload) => cb({ payload });
    return () => {};
  }),
}));

let items: { id: string; tip: string; icon: string | null }[];
beforeEach(() => {
  items = [
    { id: '1:1', tip: 'ProtonVPN', icon: 'data:image/png;base64,AAA' },
    { id: '2:1', tip: 'KDE Connect', icon: 'data:image/png;base64,BBB' },
  ];
  vi.mocked(invoke).mockReset().mockImplementation(async (cmd: string) => (cmd === 'tray_icons' ? items : undefined));
});

const settle = () => new Promise((r) => setTimeout(r, 0));
const clicks = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === 'tray_click').map(([, a]) => a);

test('lists icons with their tooltips', async () => {
  render(Tray);
  await settle();
  expect(screen.getByRole('button', { name: 'ProtonVPN' })).toBeInTheDocument();
  expect(screen.getByRole('button', { name: 'KDE Connect' })).toBeInTheDocument();
});

test('left, right and double click send the right button', async () => {
  render(Tray);
  await settle();
  const vpn = screen.getByRole('button', { name: 'ProtonVPN' });
  await fireEvent.click(vpn);
  await fireEvent.contextMenu(vpn);
  await fireEvent.dblClick(vpn);
  expect(clicks()).toEqual([
    { id: '1:1', button: 'left' },
    { id: '1:1', button: 'right' },
    { id: '1:1', button: 'double' },
  ]);
});

test('a tray event replaces the list', async () => {
  render(Tray);
  await settle();
  emit([{ id: '3:1', tip: 'Claude', icon: null }]);
  await settle();
  expect(screen.queryByRole('button', { name: 'ProtonVPN' })).toBeNull();
  expect(screen.getByRole('button', { name: 'Claude' })).toBeInTheDocument();
});

test('Esc hides the flyout', async () => {
  render(Tray);
  await fireEvent.keyDown(window, { key: 'Escape' });
  expect(invoke).toHaveBeenCalledWith('hide_tray');
});

test('an icon without an image shows its first letter', async () => {
  items = [{ id: '3:1', tip: 'claude', icon: null }];
  render(Tray);
  await settle();
  expect(screen.getByRole('button', { name: 'claude' })).toHaveTextContent('C');
});

test('empty shows No background apps', async () => {
  items = [];
  render(Tray);
  await settle();
  expect(screen.getByText('No background apps')).toBeInTheDocument();
});

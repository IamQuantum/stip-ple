import { test, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import Sheet from './Sheet.svelte';
import { editing } from './Board.svelte';
import { prefs } from '../lib/settings.svelte';

const answers: Record<string, unknown> = {
  get_volume: { level: 50, muted: false },
  get_toggles: [],
  todos: [{ id: 1, text: 'Milk', done: false }],
  note: '',
  clips: [],
  phone: { link: 'on', name: 'Phone', battery: null, alerts: [], unread: [], got: [], sync: true },
  chat: { turns: [], busy: false, asks: [], problem: null, earlier: false },
};
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async (c: string) => answers[c]) }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn(async () => () => {}) }));
// jsdom has no real pointers and no animations
Element.prototype.setPointerCapture = () => {};
Element.prototype.animate = () => ({ cancel() {}, currentTime: 0 }) as unknown as Animation;

const settle = () => new Promise((r) => setTimeout(r, 0));
const slot = (name: string) => screen.getAllByRole('group').find((g) => g.classList.contains('slot') && g.getAttribute('aria-label')!.startsWith(name))!;
const box = (tab: 'home' | 'notes' | 'phone' | 'claude', id: string) => prefs.tiles[tab]?.find((b) => b.id === id);
const press = (name: string) => fireEvent.click(screen.getByRole('button', { name }));
const point = (el: Element, type: string, clientX: number, clientY: number) => fireEvent(el, new MouseEvent(type, { bubbles: true, clientX, clientY, button: 0 }));

beforeEach(async () => {
  prefs.tiles = {};
  editing.on = false;
  render(Sheet);
  await settle();
  // jsdom has no layout: columns of 100, rows of 40 and gaps of 12
  document.querySelector('.board')!.getBoundingClientRect = () => new DOMRect(0, 0, 436, 400);
  for (const s of document.querySelectorAll<HTMLElement>('.slot'))
    s.getBoundingClientRect = () => {
      const [row, column, high, wide] = s.style.gridArea.split('/').map((p) => parseInt(p.replace('span', '')));
      return new DOMRect((column - 1) * 112, (row - 1) * 52, wide * 112 - 12, high * 52 - 12);
    };
});
async function drag(el: Element, dx: number, dy: number) {
  await point(el, 'pointerdown', 10, 10);
  await point(el, 'pointermove', 10 + dx, 10 + dy);
  await point(el, 'pointerup', 10 + dx, 10 + dy);
  await settle();
}

test('tiles stay where they are until Arrange is on, and after Done', async () => {
  await drag(slot('Clock'), 224, 208);
  expect(prefs.tiles).toEqual({});
  expect(slot('Clock')).not.toHaveAttribute('tabindex');
  await press('Arrange the tiles');
  expect(slot('Clock')).toHaveAttribute('tabindex', '0');
  expect(slot('Clock').querySelector<HTMLElement>('.inside')!.inert).toBe(true);
  await press('Done');
  expect(slot('Clock').querySelector<HTMLElement>('.inside')!.inert).toBe(false);
  await drag(slot('Clock'), 224, 208);
  expect(prefs.tiles).toEqual({});
});

test('a tile is moved by dragging it and sized by its corner', async () => {
  await press('Arrange the tiles');
  await drag(slot('Clock'), 220, 200);
  expect(box('home', 'clock')).toMatchObject({ x: 2, y: 4 });
  await drag(slot('Weather').querySelector('.corner')!, 0, 60);
  expect(box('home', 'weather')).toMatchObject({ w: 1, h: 5 });
  await press('Reset this tab');
  await settle();
  expect(prefs.tiles.home).toBeUndefined();
  expect(screen.queryByRole('button', { name: 'Reset this tab' })).toBeNull();
});

test('Esc lets go of a tile, then ends arranging, and only then closes the Sheet', async () => {
  await press('Arrange the tiles');
  await point(slot('Clock'), 'pointerdown', 10, 10);
  await point(slot('Clock'), 'pointermove', 230, 210);
  await fireEvent.keyDown(slot('Clock'), { key: 'Escape' });
  await point(slot('Clock'), 'pointerup', 230, 210);
  await settle();
  expect(prefs.tiles).toEqual({});
  expect(editing.on).toBe(true);
  await fireEvent.keyDown(window, { key: 'Escape' });
  expect(editing.on).toBe(false);
  expect(invoke).not.toHaveBeenCalledWith('hide_sheet');
});

test('arrows move a tile, Shift and arrows size it, and the focus stays', async () => {
  await press('Arrange the tiles');
  slot('System').focus();
  await fireEvent.keyDown(slot('System'), { key: 'ArrowRight' });
  await settle();
  expect(box('home', 'system')).toMatchObject({ x: 3, y: 4 });
  expect(slot('System')).toHaveFocus();
  await fireEvent.keyDown(slot('System'), { key: 'ArrowDown', shiftKey: true });
  await settle();
  expect(box('home', 'system')).toMatchObject({ h: 5 });
  expect(screen.getByText('System: column 4, row 5, 1 wide, 5 high')).toBeInTheDocument();
});

test('every tab can be arranged, each for itself; the settings end it', async () => {
  await press('Arrange the tiles');
  for (const [tab, id, name, change] of [
    ['Phone', 'phone', 'Actions', { h: 6 }],
    ['Notes', 'notes', 'To-do', { h: 7 }],
    ['Claude', 'claude', 'Chat', { h: 10 }],
  ] as const) {
    await fireEvent.click(screen.getByRole('tab', { name: tab }));
    await settle();
    await fireEvent.keyDown(slot(name), { key: 'ArrowDown', shiftKey: true });
    await settle();
    expect(prefs.tiles[id]).toContainEqual(expect.objectContaining(change));
  }
  expect(prefs.tiles.home).toBeUndefined();
  await press('Settings');
  expect(editing.on).toBe(false);
  expect(screen.queryByRole('button', { name: 'Arrange the tiles' })).toBeNull();
});

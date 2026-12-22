import { test, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import InkPicker from './InkPicker.svelte';
import { INKS } from '../lib/inks';
import { prefs } from '../lib/settings.svelte';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn(async () => () => {}) }));
const shut = () => screen.getByRole('radiogroup').closest<HTMLElement>('.drawer')!.inert;
const onedit = vi.fn();
const settle = () => new Promise((r) => setTimeout(r, 0));

beforeEach(() => void (prefs.inks = []));
beforeEach(() => vi.mocked(invoke).mockReset().mockImplementation(async (c: string) => (c === 'ink' ? 'cobalt' : undefined)));

test('shows the Ink in use, and the seven to choose from', async () => {
  render(InkPicker, { onedit });
  await settle();
  expect(shut()).toBe(true);
  await fireEvent.click(screen.getByRole('button', { name: 'COBALT INK' }));
  expect(shut()).toBe(false);
  const names = screen.getAllByRole('radio').map((r) => r.getAttribute('aria-label'));
  expect(names).toEqual(['Night', 'Paper', 'Lime', 'Ember', 'Cobalt', 'Bloom', 'Sage']);
  expect(screen.getByRole('radio', { name: 'Cobalt' })).toBeChecked();
  expect(screen.getByRole('radio', { name: 'Cobalt' })).toHaveFocus();
});

test('choosing one keeps it', async () => {
  render(InkPicker, { onedit });
  await settle();
  await fireEvent.click(screen.getByRole('button', { name: / INK$/ }));
  await fireEvent.click(screen.getByRole('radio', { name: 'Lime' }));
  expect(invoke).toHaveBeenCalledWith('ink_set', { name: 'lime' });
  expect(screen.getByRole('button', { name: 'LIME INK' })).toBeInTheDocument();
});

test('Esc closes the row and not the Sheet', async () => {
  const outside = vi.fn();
  window.addEventListener('keydown', outside);
  render(InkPicker, { onedit });
  await settle();
  await fireEvent.click(screen.getByRole('button', { name: / INK$/ }));
  await fireEvent.keyDown(screen.getByRole('radio', { name: 'Cobalt' }), { key: 'Escape' });
  expect(shut()).toBe(true);
  expect(screen.getByRole('button', { name: / INK$/ })).toHaveFocus();
  expect(outside).not.toHaveBeenCalled();
  window.removeEventListener('keydown', outside);
});

test('own themes come after the seven, and can be changed', async () => {
  prefs.inks = [{ name: 'Dusk', ...INKS.bloom }];
  render(InkPicker, { onedit });
  await settle();
  await fireEvent.click(screen.getByRole('button', { name: 'COBALT INK' }));
  expect(screen.queryByRole('button', { name: 'Change it' })).toBeNull();
  await fireEvent.click(screen.getAllByRole('radio')[7]);
  expect(invoke).toHaveBeenCalledWith('ink_set', { name: 'my:Dusk' });
  await fireEvent.click(screen.getByRole('button', { name: 'Change it' }));
  expect(onedit).toHaveBeenLastCalledWith('Dusk');
  await fireEvent.click(screen.getByRole('button', { name: 'New theme' }));
  expect(onedit).toHaveBeenLastCalledWith('');
});

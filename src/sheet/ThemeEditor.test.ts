import { test, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import ThemeEditor from './ThemeEditor.svelte';
import { INKS } from '../lib/inks';
import { prefs } from '../lib/settings.svelte';
import { themeText } from '../lib/themes';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn(async () => () => {}) }));
const settle = () => new Promise((r) => setTimeout(r, 0));
const shown = (v: string) => document.documentElement.style.getPropertyValue(`--ink-${v}`);
const press = async (name: string) => {
  await fireEvent.click(screen.getByRole('button', { name }));
  await settle();
};
const type = (label: string, value: string) => fireEvent.input(screen.getByLabelText(label), { target: { value } });
const onback = vi.fn();
const open = async (name = '') => {
  const r = render(ThemeEditor, { name, onback });
  await settle();
  return r;
};
beforeEach(() => {
  onback.mockReset();
  prefs.inks = [];
  vi.mocked(invoke).mockReset().mockImplementation(async (c: string) => (c === 'ink' ? 'cobalt' : undefined));
});

test('a new theme starts from the colours in use, shows at once and is kept', async () => {
  await open();
  expect(screen.getByLabelText('Accent as a code')).toHaveValue(INKS.cobalt.accent);
  await type('Accent', '#ffcc00');
  expect(shown('accent')).toBe('#ffcc00');
  await press('Save and use');
  expect(screen.getByRole('status')).toHaveTextContent('Give it a name first');
  expect(onback).not.toHaveBeenCalled();
  await type('Name', ' Dusk ');
  await press('Save and use');
  expect(prefs.inks).toEqual([{ name: 'Dusk', ...INKS.cobalt, accent: '#ffcc00' }]);
  expect(invoke).toHaveBeenCalledWith('ink_set', { name: 'my:Dusk' });
  expect(onback).toHaveBeenCalled();
});

test('leaving without saving brings the colours back', async () => {
  const { unmount } = await open();
  await type('Accent', '#ffcc00');
  unmount();
  expect(shown('accent')).not.toBe('#ffcc00');
  expect(prefs.inks).toEqual([]);
});

test('a code that is no colour is put back, and text that can’t be read is named', async () => {
  await open();
  const code = screen.getByLabelText('Text as a code');
  await fireEvent.change(code, { target: { value: 'red' } });
  expect(code).toHaveValue(INKS.cobalt.text);
  expect(screen.queryByRole('note')).toBeNull();
  await fireEvent.change(code, { target: { value: INKS.cobalt.card } });
  expect(screen.getByRole('note')).toHaveTextContent('Text / Tiles');
});

test('a pasted theme is shown before it is kept, and never takes another’s place', async () => {
  prefs.inks = [{ name: 'Dusk', ...INKS.night }];
  await open();
  await type('Paste a theme', 'hello');
  expect(screen.getByRole('status')).toHaveTextContent("That isn't a stip·ple theme");
  await type('Paste a theme', themeText({ name: 'Dusk', ...INKS.sage }));
  expect(shown('accent')).toBe(INKS.sage.accent);
  expect(prefs.inks).toHaveLength(1);
  await press('Save and use');
  expect(prefs.inks.map((t) => t.name)).toEqual(['Dusk', 'Dusk 2']);
});

test('an own theme can be renamed, saved as a file and deleted after a second click', async () => {
  prefs.inks = [
    { name: 'Dusk', ...INKS.sage },
    { name: 'Dawn', ...INKS.paper },
  ];
  await open('Dusk');
  await press('Save file');
  expect(invoke).toHaveBeenCalledWith('theme_file', { name: 'Dusk', text: themeText({ name: 'Dusk', ...INKS.sage }) });
  await type('Name', 'Noon');
  await press('Save and use');
  expect(prefs.inks.map((t) => t.name)).toEqual(['Noon', 'Dawn']);
  document.body.innerHTML = '';
  await open('Noon');
  await press('Delete');
  expect(prefs.inks).toHaveLength(2);
  await press('Really delete?');
  expect(prefs.inks.map((t) => t.name)).toEqual(['Dawn']);
  expect(invoke).toHaveBeenCalledWith('ink_set', { name: 'night' });
});

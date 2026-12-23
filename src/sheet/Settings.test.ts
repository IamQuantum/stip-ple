import { test, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import Sheet from './Sheet.svelte';
import { prefs, startSettings } from '../lib/settings.svelte';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn(async () => () => {}) }));
const defaults = { ...prefs };
const answers: Record<string, unknown> = {
  get_volume: { level: 50, muted: false },
  get_toggles: [],
  todos: [],
  clips: [],
  note: '',
  autostart: true,
  autostart_set: false,
  phone: { link: 'off', name: '', battery: null, alerts: [], unread: [], got: [], sync: true },
  chat: { turns: [], busy: false, asks: [], problem: null, earlier: false },
};
let refuse = '';
beforeEach(() => {
  Object.assign(prefs, defaults);
  refuse = '';
  vi.mocked(invoke).mockReset().mockImplementation(async (c: string) => {
    if (c === 'settings_set' && refuse) throw refuse;
    return answers[c];
  });
});
const settle = () => new Promise((r) => setTimeout(r, 0));
const open = async () => {
  render(Sheet);
  await fireEvent.click(screen.getByRole('button', { name: 'Settings' }));
  await settle();
};
const flip = async (name: string) => {
  await fireEvent.click(screen.getByRole('switch', { name }));
  await settle();
};
const saved = () =>
  vi.mocked(invoke).mock.calls.filter(([c]) => c === 'settings_set').map(([, a]) => (a as { settings: typeof prefs }).settings);

test('the gear opens the settings, Esc and Back leave them', async () => {
  await open();
  expect(screen.queryByTestId('clock-tile')).toBeNull();
  await fireEvent.keyDown(window, { key: 'Escape' });
  expect(screen.getByTestId('clock-tile')).toBeInTheDocument();
  expect(invoke).not.toHaveBeenCalledWith('hide_sheet');
  await fireEvent.click(screen.getByRole('button', { name: 'Settings' }));
  await fireEvent.click(screen.getByRole('button', { name: 'Back' }));
  expect(screen.getByTestId('clock-tile')).toBeInTheDocument();
});

test('the Windows key is only taken when asked for', async () => {
  await open();
  expect(screen.getByRole('switch', { name: 'Windows key opens stip·ple' })).toHaveAttribute('aria-checked', 'false');
  await flip('Windows key opens stip·ple');
  expect(saved()).toEqual([{ ...defaults, winKey: true }]);
});

test('a switch is kept at once, with the others as they were', async () => {
  await open();
  expect(screen.getByRole('switch', { name: 'Weather' })).toHaveAttribute('aria-checked', 'false');
  await flip('Weather');
  expect(saved()).toEqual([{ ...defaults, pillWeather: true }]);
  expect(screen.getByRole('switch', { name: 'Weather' })).toHaveAttribute('aria-checked', 'true');
});

test('Home and the time can’t be turned off, a tab turned off disappears', async () => {
  await open();
  expect(screen.queryByRole('switch', { name: /Home|Time/ })).toBeNull();
  await flip('Notes');
  await flip('Assistant');
  expect(screen.getAllByRole('tab').map((t) => t.textContent?.trim())).toEqual(['Home', 'Phone']);
  expect(screen.queryByRole('textbox', { name: 'Ask Claude' })).toBeNull();
  expect(invoke).toHaveBeenCalledWith('chat_stop');
});

test('a tab that goes while it is open leaves Home', async () => {
  render(Sheet);
  await fireEvent.click(screen.getByRole('tab', { name: 'Phone' }));
  prefs.tabPhone = false;
  await settle();
  expect(screen.getByRole('tab', { name: 'Home' })).toHaveAttribute('aria-selected', 'true');
  expect(screen.getByTestId('clock-tile')).toBeInTheDocument();
});

test('a shortcut another program has is not chosen', async () => {
  await open();
  refuse = 'Another program uses that shortcut';
  await fireEvent.click(screen.getByRole('radio', { name: 'Ctrl + Space' }));
  await settle();
  expect(screen.getByText(refuse)).toBeInTheDocument();
  expect(screen.getByRole('radio', { name: 'Alt + Space' })).toBeChecked();
  refuse = '';
  await fireEvent.click(screen.getByRole('radio', { name: 'None' }));
  await settle();
  expect(screen.getByRole('button', { name: 'Search' })).toHaveTextContent('SEEK');
});

test('start with Windows shows how it really is', async () => {
  await open();
  await flip('Start with Windows');
  expect(invoke).toHaveBeenCalledWith('autostart_set', { on: false });
  expect(screen.getByRole('switch', { name: 'Start with Windows' })).toHaveAttribute('aria-checked', 'false');
});

test('Quit asks first', async () => {
  await open();
  await fireEvent.click(screen.getByRole('button', { name: 'Quit stip·ple' }));
  expect(screen.getByText('Quit stip·ple? The Windows taskbar comes back.')).toBeInTheDocument();
  expect(invoke).not.toHaveBeenCalledWith('quit');
  await fireEvent.click(screen.getByRole('button', { name: 'Quit' }));
  expect(invoke).toHaveBeenCalledWith('quit');
});

test('a failure to read the settings leaves the defaults', async () => {
  vi.mocked(invoke).mockRejectedValueOnce('no');
  await startSettings();
  expect({ ...prefs }).toEqual(defaults);
});

test('two quick changes are both kept', async () => {
  await open();
  fireEvent.click(screen.getByRole('switch', { name: 'Battery' }));
  fireEvent.click(screen.getByRole('switch', { name: 'Notes' }));
  await settle();
  expect(saved().at(-1)).toEqual({ ...defaults, pillBattery: true, tabNotes: false });
});

test('turning sounds on is heard at once, turning them off is not', async () => {
  const clicks = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === 'click').length;
  await open();
  await flip('Mood');
  expect(clicks()).toBe(0);
  await flip('Sounds');
  expect(clicks()).toBe(1);
  await flip('Sounds');
  expect(clicks()).toBe(1);
});

test('the sound can be changed once it is on, and each change is heard', async () => {
  const clicks = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === 'click').length;
  await open();
  expect(screen.queryByRole('slider', { name: 'Sound volume' })).toBeNull();
  await flip('Sounds');
  await fireEvent.click(screen.getByRole('radio', { name: 'Pop' }));
  await settle();
  expect(saved().at(-1)).toMatchObject({ soundStyle: 'pop', soundVolume: 80 });
  expect(clicks()).toBe(2);
  const volume = screen.getByRole('slider', { name: 'Sound volume' });
  for (let i = 0; i < 5; i++) await fireEvent.keyDown(volume, { key: 'ArrowLeft' });
  expect(volume).toHaveAttribute('aria-valuenow', '70');
  await new Promise((r) => setTimeout(r, 260));
  expect(saved().at(-1)).toMatchObject({ soundStyle: 'pop', soundVolume: 70 });
  expect(clicks()).toBe(3); // once, not for every step
  await flip('For toggles');
  const before = clicks();
  await flip('Mood');
  expect(clicks()).toBe(before);
});

test('ChatGPT can take the place of Claude', async () => {
  await open();
  await fireEvent.click(screen.getByRole('radio', { name: 'ChatGPT' }));
  await settle();
  expect(saved().at(-1)).toMatchObject({ agent: 'chatgpt' });
  expect(screen.getByRole('tab', { name: 'ChatGPT' })).toBeInTheDocument();
  expect(screen.getByRole('textbox', { name: 'Ask ChatGPT' })).toBeInTheDocument();
  await flip('Assistant');
  expect(screen.queryByRole('radio', { name: 'ChatGPT' })).toBeNull();
});

test('the setup can be done again, and leaving it ends it', async () => {
  await open();
  await fireEvent.click(screen.getByRole('button', { name: 'Set up again' }));
  await settle();
  expect(screen.getByText('PICK YOUR INK')).toBeInTheDocument();
  await fireEvent.click(screen.getByRole('tab', { name: 'Home' }));
  await settle();
  expect(screen.getByTestId('clock-tile')).toBeInTheDocument();
  expect(saved().at(-1)).toMatchObject({ setup: false });
});

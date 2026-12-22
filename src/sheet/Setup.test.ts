import { test, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import Setup from './Setup.svelte';
import { prefs } from '../lib/settings.svelte';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async () => undefined) }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn(async () => () => {}) }));
const settle = () => new Promise((r) => setTimeout(r, 0));
const press = (name: string) => fireEvent.click(screen.getByRole('button', { name }));
const ondone = vi.fn();
const defaults = { ...prefs };
beforeEach(() => {
  ondone.mockReset();
  Object.assign(prefs, defaults);
  render(Setup, { ondone });
});

test('goes through ink, tabs and assistant, and keeps each choice at once', async () => {
  await fireEvent.click(screen.getByRole('radio', { name: 'Paper' }));
  expect(invoke).toHaveBeenCalledWith('ink_set', { name: 'paper' });
  await press('Next');
  expect(screen.getByText('PICK YOUR TABS')).toHaveFocus();
  await fireEvent.click(screen.getByRole('checkbox', { name: /^Phone/ }));
  await settle();
  expect(prefs.tabPhone).toBe(false);
  await press('Next');
  expect(screen.getByRole('radio', { name: /^Claude/ })).toBeChecked();
  await fireEvent.click(screen.getByRole('radio', { name: /^ChatGPT/ }));
  await settle();
  expect(prefs).toMatchObject({ agent: 'chatgpt', tabClaude: true });
  await fireEvent.click(screen.getByRole('radio', { name: /^None/ }));
  await settle();
  expect(prefs.tabClaude).toBe(false);
  expect(ondone).not.toHaveBeenCalled();
  await press('Done');
  expect(ondone).toHaveBeenCalledOnce();
});

test('can be skipped, and gone back in', async () => {
  await press('Next');
  await press('Back');
  expect(screen.getByText('PICK YOUR INK')).toBeInTheDocument();
  await press('Skip');
  expect(ondone).toHaveBeenCalledOnce();
});

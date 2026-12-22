import { test, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import TodoTile from './TodoTile.svelte';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

type Todo = { id: number; text: string; done: boolean };
let list: Todo[];
let fail = false;
beforeEach(() => {
  fail = false;
  list = [
    { id: 2, text: 'Push the report', done: false },
    { id: 3, text: 'Back up files', done: false },
    { id: 1, text: 'Finish notes', done: true },
  ];
  vi.mocked(invoke)
    .mockReset()
    .mockImplementation(async (cmd: string) => {
      if (fail) throw "Can't open your notes";
      if (cmd === 'todo_add') list = [...list, { id: 9, text: 'New one', done: false }];
      return list;
    });
});
const settle = () => new Promise((r) => setTimeout(r, 0));
const calls = (cmd: string) =>
  vi
    .mocked(invoke)
    .mock.calls.filter(([c]) => c === cmd)
    .map(([, a]) => a);

test('lists to-dos and counts the open ones', async () => {
  render(TodoTile);
  await settle();
  expect(screen.getByText('TO-DO · 2 LEFT')).toBeInTheDocument();
  expect(screen.getByRole('checkbox', { name: 'Finish notes' })).toBeChecked();
  expect(screen.getByRole('checkbox', { name: 'Push the report' })).not.toBeChecked();
});

test('Enter adds a task and empties the field', async () => {
  render(TodoTile);
  await settle();
  const field = screen.getByRole('textbox', { name: 'New to-do' });
  field.focus();
  await fireEvent.input(field, { target: { value: 'New one' } });
  await fireEvent.keyDown(field, { key: 'Enter' });
  await settle();
  expect(calls('todo_add')).toEqual([{ text: 'New one' }]);
  expect(field).toHaveValue('');
  expect(field).toHaveFocus();
  expect(screen.getByText('TO-DO · 3 LEFT')).toBeInTheDocument();
});

test('ticking and removing send the id', async () => {
  render(TodoTile);
  await settle();
  await fireEvent.click(screen.getByRole('checkbox', { name: 'Back up files' }));
  await fireEvent.click(screen.getByRole('button', { name: 'Remove Finish notes' }));
  await settle();
  expect(calls('todo_set')).toEqual([{ id: 3, done: true }]);
  expect(calls('todo_remove')).toEqual([{ id: 1 }]);
});

test('a failed load says so', async () => {
  fail = true;
  render(TodoTile);
  await settle();
  expect(screen.getByRole('status')).toHaveTextContent("Can't open your notes");
});

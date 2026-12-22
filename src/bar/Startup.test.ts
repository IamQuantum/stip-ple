import { test, expect, vi } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import Bar from './Bar.svelte';
import source from './Startup.svelte?raw';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(() => Promise.resolve()) }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn(async () => () => {}) }));

test('the bar works during the animation, which plays once', async () => {
  const { container } = render(Bar);
  const cover = container.querySelector('.startup')!;
  expect(cover).toHaveAttribute('aria-hidden', 'true');
  await fireEvent.click(screen.getByTitle('Wi-Fi networks'));
  expect(invoke).toHaveBeenCalledWith('toggle_wifi');
  // the dots inside end first; the cover stays until it has faded
  await fireEvent.animationEnd(cover.querySelector('.last')!);
  expect(container.querySelector('.startup')).not.toBeNull();
  await fireEvent.animationEnd(cover);
  expect(container.querySelector('.startup')).toBeNull();
});

test('the clock shows only after the red dot is gone, all within 900 ms', () => {
  const [reveal, clear, leave] = ['reveal', 'clear', 'leave'].map((name) => {
    const [, takes, after] = source.match(new RegExp(`${name} (\\d+)ms [\\w-]+ (\\d+)ms both`))!;
    return { from: +after, to: +after + +takes };
  });
  expect(leave.to).toBeLessThanOrEqual(reveal.from);
  expect(clear.to).toBeLessThanOrEqual(leave.to);
  expect(reveal.to).toBeLessThanOrEqual(900);
  expect(source).toContain('pointer-events: none');
});

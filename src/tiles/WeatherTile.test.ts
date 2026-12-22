import { test, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import { invoke } from '@tauri-apps/api/core';
import WeatherTile from './WeatherTile.svelte';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
const settle = () => new Promise((r) => setTimeout(r, 0));
const london = { name: 'London', region: 'England, United Kingdom', lat: 51.5, lon: -0.1 };
const mild = { place: 'London', now: 5, high: 9, low: -2, sky: 'Rain', at: '06:45', old: false };
let answer: unknown = null;
let places: unknown[] = [];

beforeEach(() => {
  answer = null;
  places = [london];
  vi.mocked(invoke).mockReset().mockImplementation(async (c: string) => {
    if (c === 'weather_set') answer = mild;
    if (c === 'weather' && typeof answer === 'string') throw answer;
    return c === 'weather' ? answer : c === 'weather_places' ? places : undefined;
  });
});
const look = async (text: string) => {
  const field = screen.getByRole('textbox', { name: 'Your city' });
  await fireEvent.input(field, { target: { value: text } });
  await fireEvent.submit(field.closest('form')!);
  await settle();
};

test('asks for a city once, then shows its weather', async () => {
  render(WeatherTile);
  await settle();
  await look('lond');
  expect(invoke).toHaveBeenCalledWith('weather_places', { name: 'lond' });
  await fireEvent.click(screen.getByRole('button', { name: /London.*England/ }));
  await settle();
  expect(invoke).toHaveBeenCalledWith('weather_set', { place: london });
  expect(screen.getByText('5°')).toBeInTheDocument();
  expect(screen.getByText('Rain')).toBeInTheDocument();
  expect(screen.getByText('H 9° · L -2°')).toBeInTheDocument();
  const change = () => fireEvent.click(screen.getByRole('button', { name: 'Change the city, now London' }));
  await change();
  await fireEvent.click(screen.getByRole('button', { name: 'KEEP LONDON' }));
  expect(screen.getByText('5°')).toBeInTheDocument();
  await change();
  const outside = vi.fn();
  window.addEventListener('keydown', outside);
  await fireEvent.keyDown(screen.getByRole('textbox', { name: 'Your city' }), { key: 'Escape' });
  window.removeEventListener('keydown', outside);
  expect(screen.getByText('5°')).toBeInTheDocument();
  expect(outside).not.toHaveBeenCalled(); // the Sheet stays open
});

test('says when there is no such place', async () => {
  places = [];
  render(WeatherTile);
  await settle();
  await look('qwxz');
  expect(screen.getByRole('status')).toHaveTextContent('No place found');
});

test('keeps the last weather, with its time', async () => {
  answer = { ...mild, old: true };
  render(WeatherTile);
  await settle();
  expect(screen.getByText('5°')).toBeInTheDocument();
  expect(screen.getByText('AS OF 06:45')).toBeInTheDocument();
});

test('says why there is none', async () => {
  answer = "Can't get the weather";
  render(WeatherTile);
  await settle();
  expect(screen.getByRole('status')).toHaveTextContent("Can't get the weather");
  expect(screen.queryByRole('textbox')).toBeNull();
});

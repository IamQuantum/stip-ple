import type { Ink, InkKey } from './inks';
import { contrast } from './mood';

/** A person's own Ink. As text: this as JSON, nothing more. */
export type Theme = { name: string } & Ink;

/** Each colour and what it is called in the editor. */
export const COLOURS: [InkKey, string][] = [
  ['panel', 'Background'],
  ['card', 'Tiles'],
  ['chip', 'Buttons'],
  ['border', 'Edges'],
  ['text', 'Text'],
  ['sub', 'Softer text'],
  ['quiet', 'Labels'],
  ['off', 'Empty dots'],
  ['accent', 'Accent'],
  ['onAccent', 'On the accent'],
  ['art', 'Cover'],
];
export const LONGEST = 24;
export const isColour = (v: unknown): v is string => typeof v === 'string' && /^#[0-9a-f]{6}$/i.test(v);

/** Without control and invisible characters, at most 24 long. */
export const cleanName = (name: string): string => [...name.replace(/\p{C}/gu, '').replace(/\s+/g, ' ').trim()].slice(0, LONGEST).join('').trim();

/** Someone else's text. Throws what is wrong with it. */
export function parseTheme(text: string): Theme {
  let all: Record<string, unknown>;
  try {
    if (text.length > 2000) throw 0;
    all = JSON.parse(text);
  } catch {
    throw new Error("That isn't a stip·ple theme");
  }
  const keys = COLOURS.map(([k]) => k);
  const known = all && typeof all === 'object' && Object.keys(all).length === keys.length + 1 && Object.hasOwn(all, 'name') && keys.every((k) => Object.hasOwn(all, k));
  if (!known) throw new Error("That isn't a stip·ple theme");
  const bad = COLOURS.find(([k]) => !isColour(all[k]));
  if (bad) throw new Error(`"${bad[1]}" isn't a colour like #ff3b30`);
  const name = typeof all.name === 'string' ? cleanName(all.name) : '';
  if (!name || name !== all.name) throw new Error('Its name is empty, too long or has hidden characters');
  return { name, ...Object.fromEntries(keys.map((k) => [k, all[k]])) } as Theme;
}

export const themeText = (t: Theme): string => JSON.stringify(Object.fromEntries([['name', t.name], ...COLOURS.map(([k]) => [k, t[k]])]), null, 2);

/** `name`, or with a number when it is taken. */
export function freeName(name: string, taken: string[]): string {
  const has = (n: string) => taken.some((t) => t.toLowerCase() === n.toLowerCase());
  let free = name;
  for (let i = 2; has(free); i++) free = `${[...name].slice(0, LONGEST - 1 - `${i}`.length).join('').trim()} ${i}`;
  return free;
}

/** What can't be read well: the text, and what it is on. */
export function hardToRead(ink: Ink): string[] {
  const called = Object.fromEntries(COLOURS);
  const pairs: [InkKey, InkKey][] = [
    ...(['text', 'sub', 'quiet'] as const).flatMap((t) => (['panel', 'card', 'chip'] as const).map((b): [InkKey, InkKey] => [t, b])),
    ['onAccent', 'accent'],
  ];
  // the built-in Inks reach this
  return pairs.filter(([a, b]) => contrast(ink[a], ink[b]) < (a === 'onAccent' ? 4 : 4.45)).map(([a, b]) => `${called[a]} / ${called[b]}`);
}

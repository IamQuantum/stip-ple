import { test, expect } from 'vitest';
import { INKS } from './inks';
import { cleanName, freeName, hardToRead, parseTheme, themeText, type Theme } from './themes';

const dusk: Theme = { name: 'Dusk', ...INKS.cobalt };
const text = (change: object) => JSON.stringify({ ...dusk, ...change });

test('a theme goes out and comes back the same', () => {
  expect(parseTheme(themeText(dusk))).toEqual(dusk);
  expect(Object.keys(JSON.parse(themeText(dusk)))).toHaveLength(12);
});

test('text from someone else is taken only when it is exactly a theme', () => {
  const { art: _, ...short } = dusk;
  const bad = ['', '{', 'null', '3', '[]', '{}', text({ more: 1 }), JSON.stringify(short), JSON.stringify({ ...short, __art: '#000000' })];
  for (const t of bad) expect(() => parseTheme(t), t).toThrow("isn't a stip·ple theme");
  expect(() => parseTheme(text({}) + ' '.repeat(3000))).toThrow("isn't a stip·ple theme");
  for (const c of ['red', '#fff', '#12345g', 'url(https://a.b)', '#123456;', '#123456\n', 5, null, ['#123456']]) expect(() => parseTheme(text({ card: c })), String(c)).toThrow('"Tiles"');
  for (const name of ['', ' ', 'x'.repeat(25), 'a\u202eb', 'a\nb', 7, null]) expect(() => parseTheme(text({ name }))).toThrow('name');
});

test('names are cleaned and never take the place of another', () => {
  expect(cleanName('  My\u200b \n theme ')).toBe('My theme');
  expect([...cleanName('🌙'.repeat(40))]).toHaveLength(24);
  expect(freeName('Dusk', ['Dawn'])).toBe('Dusk');
  expect(freeName('Dusk', ['dusk', 'Dusk 2'])).toBe('Dusk 3');
  const long = freeName('x'.repeat(24), ['x'.repeat(24)]);
  expect(long).toHaveLength(24);
  expect(long.endsWith(' 2')).toBe(true);
});

test('warns of text that can’t be read, and not about the built-in Inks', () => {
  for (const [name, ink] of Object.entries(INKS)) expect(hardToRead(ink), name).toEqual([]);
  expect(hardToRead({ ...INKS.night, quiet: '#202020' })).toEqual(['Labels / Background', 'Labels / Tiles', 'Labels / Buttons']);
});

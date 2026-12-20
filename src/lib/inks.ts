import raw from './inks.json';

export type InkName = 'night' | 'paper' | 'lime' | 'ember' | 'cobalt' | 'bloom' | 'sage';
export type InkKey = 'panel' | 'border' | 'card' | 'chip' | 'text' | 'sub' | 'quiet' | 'off' | 'art' | 'accent' | 'onAccent';
export type Ink = Record<InkKey, string>;

export const DEFAULT_INK: InkName = 'night';

// inks.json also carries a `_note` and a mockup-only `page` colour; drop both
export const INKS = Object.fromEntries(
  Object.entries(raw)
    .filter(([name]) => name !== '_note')
    .map(([name, { page: _page, ...ink }]: [string, any]) => [name, ink]),
) as Record<InkName, Ink>;

const cssVar = (key: string) => '--ink-' + key.replace(/[A-Z]/g, (c) => '-' + c.toLowerCase());

export function applyInk(name: InkName, el: HTMLElement): void {
  const ink = INKS[name] ?? INKS[DEFAULT_INK];
  for (const [key, value] of Object.entries(ink)) el.style.setProperty(cssVar(key), value);
}

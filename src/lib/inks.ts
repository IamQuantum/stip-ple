import raw from './inks.json';
import { ink, onInk } from './ipc';
import { coverAccent } from './mood';
import { prefs } from './settings.svelte';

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

/** A person's own theme is kept as this and its name. */
export const OWN = 'my:';
export const inkTitle = (name: string): string => (name.startsWith(OWN) ? name.slice(OWN.length) : name[0].toUpperCase() + name.slice(1));
/** The colours of an Ink or of an own theme, Night's when there is none. */
export function colours(name: string): Ink {
  const own = name.startsWith(OWN) && prefs.inks.find((t) => OWN + t.name === name);
  if (!own) return Object.hasOwn(INKS, name) ? INKS[name as InkName] : INKS[DEFAULT_INK];
  return Object.fromEntries(Object.keys(INKS.night).map((k) => [k, own[k as InkKey]])) as Ink;
}

export function applyInk(name: string, el: HTMLElement): void {
  paint(colours(name), el);
}
function paint(ink: Ink, el: HTMLElement): void {
  for (const [key, value] of Object.entries(ink)) el.style.setProperty(cssVar(key), value);
}

export const inkName = (name: string): string => (Object.hasOwn(INKS, name) || prefs.inks.some((t) => OWN + t.name === name) ? name : DEFAULT_INK);

/** Colours the page with the chosen Ink, now and when it changes. After the settings, which hold
 *  the own themes. Mount after it, or Night flashes first. */
export async function startInk(): Promise<void> {
  onInk((name) => {
    current = inkName(name);
    repaint();
  });
  current = inkName(await ink().catch(() => ''));
  applyInk(current, document.documentElement);
}

let current: string = DEFAULT_INK;
let draft: Ink | null = null;
let cover: Uint8ClampedArray | null = null;

/** The pixels of the cover the accent follows, or null for the Ink's own accent. */
export function setCover(pixels: Uint8ClampedArray | null): void {
  if (pixels === cover) return;
  cover = pixels;
  repaint();
}

/** Shows a theme that is being made in this window only; null ends it. */
export function preview(ink: Ink | null): void {
  if (!ink && !draft) return;
  draft = ink;
  repaint();
}

function repaint(): void {
  const el = document.documentElement;
  el.classList.add('fading'); // from now on; the first colours don't fade in from nothing
  const ink = draft ?? colours(current);
  paint(ink, el);
  // while a theme is made, its own accent shows
  const mood = !draft && cover && coverAccent(cover, ink);
  if (!mood) return;
  el.style.setProperty(cssVar('accent'), mood.accent);
  el.style.setProperty(cssVar('onAccent'), mood.onAccent);
}

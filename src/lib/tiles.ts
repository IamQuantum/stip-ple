/** Where the tiles of each tab are: four columns, and as many rows as it takes. */
import type { TabId } from './ipc';

export type Box = { id: string; x: number; y: number; w: number; h: number };
/** `least`: the smallest width and height in which the tile still works. */
type Tile = Box & { name: string; least: [number, number] };

export const COLUMNS = 4;
const TALLEST = 12;

const tile = (id: string, name: string, x: number, y: number, w: number, h: number, ...least: [number, number]): Tile => ({ id, name, x, y, w, h, least });
export const BOARDS: Record<TabId, Tile[]> = {
  home: [
    tile('clock', 'Clock', 0, 0, 2, 4, 1, 3),
    tile('weather', 'Weather', 2, 0, 1, 4, 1, 3),
    tile('calendar', 'Calendar', 3, 0, 1, 4, 1, 4),
    tile('music', 'Now playing', 0, 4, 2, 4, 2, 3),
    tile('system', 'System', 2, 4, 1, 4, 1, 3),
    tile('toggles', 'Toggles', 3, 4, 1, 4, 1, 4),
  ],
  phone: [
    tile('status', 'Phone', 0, 0, 1, 5, 1, 4),
    tile('alerts', 'Notifications', 1, 0, 2, 5, 1, 3),
    tile('actions', 'Actions', 3, 0, 1, 5, 1, 5),
    tile('got', 'From your phone', 0, 5, 4, 2, 2, 2),
  ],
  notes: [
    tile('todo', 'To-do', 0, 0, 2, 6, 1, 4),
    tile('note', 'Quick note', 2, 0, 1, 6, 1, 3),
    tile('clipboard', 'Clipboard', 3, 0, 1, 6, 1, 4),
  ],
  claude: [tile('chat', 'Chat', 0, 0, 4, 9, 2, 7)],
};

const hit = (a: Box, b: Box) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
const reading = (a: Box, b: Box) => a.y - b.y || a.x - b.x;

/** Inside the columns and not smaller than the tile allows. */
function fit(tab: TabId, b: Box): Box {
  const [w, h] = BOARDS[tab].find((t) => t.id === b.id)!.least;
  const whole = (n: number, low: number, high: number) => Math.min(high, Math.max(low, Math.round(Number(n)) || 0));
  const size = { w: whole(b.w, w, COLUMNS), h: whole(b.h, h, TALLEST) };
  return { id: b.id, ...size, x: whole(b.x, 0, COLUMNS - size.w), y: whole(b.y, 0, 99) };
}

/** Tiles in the way of an earlier one go to the first free place; then all move up. In reading order. */
function settle(boxes: Box[]): Box[] {
  const kept: Box[] = [];
  const homeless: Box[] = [];
  for (const b of boxes) (kept.some((k) => hit(k, b)) ? homeless : kept).push(b);
  for (const b of homeless) {
    let at = { ...b, x: 0, y: 0 };
    while (kept.some((k) => hit(k, at))) at = at.x + at.w < COLUMNS ? { ...at, x: at.x + 1 } : { ...at, x: 0, y: at.y + 1 };
    kept.push(at);
  }
  const up: Box[] = [];
  for (let b of kept.sort(reading)) {
    while (b.y > 0 && !up.some((u) => hit(u, { ...b, y: b.y - 1 }))) b = { ...b, y: b.y - 1 };
    up.push(b);
  }
  return up.sort(reading);
}

/** What was saved, repaired: every tile of the tab once, none on another. */
export function arrange(tab: TabId, saved: readonly Box[] = []): Box[] {
  const all = BOARDS[tab].map(({ id, x, y, w, h }) => ({ id, x, y, w, h }));
  const known = saved.filter((s, i) => all.some((t) => t.id === s.id) && saved.findIndex((o) => o.id === s.id) === i);
  return settle([...known, ...all.filter((t) => !known.some((k) => k.id === t.id))].map((b) => fit(tab, b)));
}

/** The tab after one tile got another place or size. It keeps that; the others make room. */
export function change(tab: TabId, boxes: Box[], id: string, to: Partial<Box>): Box[] {
  const old = boxes.find((b) => b.id === id)!;
  return settle([fit(tab, { ...old, ...to }), ...boxes.filter((b) => b.id !== id)]);
}

/** One step with the keyboard: as far as it takes until the tile has moved that way. */
export function step(tab: TabId, boxes: Box[], id: string, dx: number, dy: number): Box[] {
  const old = boxes.find((b) => b.id === id)!;
  for (let n = 1; n <= TALLEST; n++) {
    const next = change(tab, boxes, id, { x: old.x + dx * n, y: old.y + dy * n });
    const now = next.find((b) => b.id === id)!;
    if ((now.x - old.x) * dx + (now.y - old.y) * dy > 0) return next;
  }
  return boxes;
}

import { test, expect } from 'vitest';
import type { TabId } from './ipc';
import { arrange, BOARDS, change, COLUMNS, step, type Box } from './tiles';

const TABS = Object.keys(BOARDS) as TabId[];
const bare = (tab: TabId) => BOARDS[tab].map(({ id, x, y, w, h }) => ({ id, x, y, w, h }));
const at = (boxes: Box[], id: string) => {
  const { x, y } = boxes.find((b) => b.id === id)!;
  return [x, y];
};
function sound(tab: TabId, boxes: Box[]) {
  expect(boxes.map((b) => b.id).sort()).toEqual(BOARDS[tab].map((t) => t.id).sort());
  // one expect for all: thousands of them are slow
  const taken = new Set<string>();
  const wrong = boxes.filter((b) => {
    const [w, h] = BOARDS[tab].find((t) => t.id === b.id)!.least;
    let ok = b.w >= w && b.h >= h && b.x >= 0 && b.y >= 0 && b.x + b.w <= COLUMNS;
    for (let x = b.x; x < b.x + b.w; x++)
      for (let y = b.y; y < b.y + b.h; y++) {
        ok &&= !taken.has(`${x},${y}`);
        taken.add(`${x},${y}`);
      }
    return !ok;
  });
  expect(wrong, JSON.stringify(boxes)).toEqual([]);
}

test('every tab starts as designed', () => {
  for (const tab of TABS) {
    sound(tab, arrange(tab));
    expect(arrange(tab)).toEqual(bare(tab));
  }
});

test('damaged settings still show every tile once', () => {
  const box = (id: string, more: object = {}) => ({ id, x: 0, y: 0, w: 1, h: 4, ...more }) as Box;
  for (const saved of [
    [box('later'), box('constructor')],
    [box('clock'), box('clock', { x: 2 }), box('music')],
    [box('clock', { x: -5, y: NaN, w: 99, h: 1e9 }), box('system', { w: 0, h: null, x: '2' })],
  ])
    sound('home', arrange('home', saved));
});

test('a tile dropped on others takes the place, and they take its', () => {
  const home = arrange('home');
  const swapped = change('home', home, 'clock', { x: 2, y: 4 });
  expect(at(swapped, 'clock')).toEqual([2, 4]);
  expect([at(swapped, 'system'), at(swapped, 'toggles')]).toEqual([[0, 0], [1, 0]]);
  expect(at(swapped, 'weather')).toEqual([2, 0]);
  const side = change('home', home, 'weather', { x: 3, y: 0 });
  expect([at(side, 'weather'), at(side, 'calendar')]).toEqual([[3, 0], [2, 0]]);
});

test('a larger tile pushes others away, at the right edge it grows to the left', () => {
  const wide = change('home', arrange('home'), 'clock', { w: 3 });
  expect(wide.find((b) => b.id === 'clock')).toMatchObject({ x: 0, y: 0, w: 3 });
  sound('home', wide);
  const edge = change('home', arrange('home'), 'toggles', { w: 2 });
  expect(edge.find((b) => b.id === 'toggles')).toMatchObject({ x: 2, w: 2 });
  const small = change('home', arrange('home'), 'music', { w: 0, h: 0 });
  expect(small.find((b) => b.id === 'music')).toMatchObject({ w: 2, h: 3 });
});

test('no series of moves and sizes breaks a tab', () => {
  let seed = 7;
  const random = (n: number) => (seed = (seed * 48271) % 2147483647) % n;
  for (const tab of TABS) {
    let boxes = arrange(tab);
    for (let i = 0; i < 1500; i++) {
      const { id } = boxes[random(boxes.length)];
      boxes = random(2) ? change(tab, boxes, id, { x: random(6) - 1, y: random(20) }) : change(tab, boxes, id, { w: random(7), h: random(15) });
      sound(tab, boxes);
      expect(arrange(tab, boxes)).toEqual(boxes); // and it is the same after a restart
    }
  }
});

test('the keyboard can bring a tile to the top left and away again', () => {
  for (const { id } of BOARDS.home) {
    let boxes = arrange('home');
    for (let i = 0; i < 6; i++) boxes = step('home', step('home', boxes, id, 0, -1), id, -1, 0);
    expect(at(boxes, id), id).toEqual([0, 0]);
    expect(at(step('home', boxes, id, 0, 1), id), id).not.toEqual([0, 0]);
  }
  expect(step('home', arrange('home'), 'clock', -1, 0)).toEqual(arrange('home'));
});

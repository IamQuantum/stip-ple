<script module lang="ts">
  /** Whether the tiles can be moved and sized now. */
  export const editing = $state({ on: false });
</script>

<script lang="ts">
  import { tick, type Snippet } from 'svelte';
  import { flip } from 'svelte/animate';
  import type { TabId } from '../lib/ipc';
  import { prefs, save } from '../lib/settings.svelte';
  import { arrange, BOARDS, change, COLUMNS, step, type Box } from '../lib/tiles';

  /** The tiles of a tab, each drawn by the snippet with its id. */
  let { tab, tiles }: { tab: TabId; tiles: Record<string, Snippet> } = $props();

  const GAP = 12;
  const ROW = 40;
  const names = $derived(Object.fromEntries(BOARDS[tab].map((t) => [t.id, t.name])));
  // a new layout counts at once, not only when it is saved
  let draft = $state.raw<Box[] | null>(null);
  const boxes = $derived(draft ?? arrange(tab, prefs.tiles[tab]));

  type Drag = { id: string; how: 'move' | 'size'; x: number; y: number; dx: number; dy: number; box: Box; from: DOMRect; lefts: number[]; tops: number[]; next: Box[] };
  let drag = $state<Drag | null>(null);
  let grid = $state<HTMLElement>();
  const slots: Record<string, HTMLElement | undefined> = $state({});
  let told = $state('');
  $effect(() => {
    if (!editing.on) drag = null;
  });

  // while a tile gets another size the others make room at once; a moved one shows where it will land
  const shown = $derived.by(() => {
    if (drag?.how !== 'size') return boxes;
    const next = new Map(drag.next.map((b) => [b.id, b]));
    return boxes.map((b) => next.get(b.id)!); // in the same order: the pointer belongs to this element
  });
  const landing = $derived(drag?.how === 'move' ? drag.next.find((b) => b.id === drag!.id) : undefined);

  const area = (b: Box) => `${b.y + 1} / ${b.x + 1} / span ${b.h} / span ${b.w}`;
  const nearest = (edges: number[], to: number) => edges.reduce((best, e, i) => (Math.abs(e - to) < Math.abs(edges[best] - to) ? i : best), 0);

  function start(e: PointerEvent, box: Box, how: Drag['how']) {
    if (!editing.on || e.button || !grid) return;
    e.stopPropagation();
    const all = grid.getBoundingClientRect();
    const column = (all.width + GAP) / COLUMNS;
    const heights = (getComputedStyle(grid).gridTemplateRows || '').split(' ').map(parseFloat).filter(Number.isFinite);
    const tops = [all.top];
    for (let i = 0; i < 40; i++) tops.push(tops[i] + (heights[i] ?? ROW) + GAP);
    (e.currentTarget as Element).setPointerCapture?.(e.pointerId);
    const lefts = Array.from({ length: COLUMNS + 1 }, (_, i) => all.left + i * column);
    drag = { id: box.id, how, x: e.clientX, y: e.clientY, dx: 0, dy: 0, box, from: slots[box.id]!.getBoundingClientRect(), lefts, tops, next: boxes };
  }
  function onpointermove(e: PointerEvent) {
    if (!drag) return;
    const [dx, dy] = [e.clientX - drag.x, e.clientY - drag.y];
    const { box, from, lefts, tops } = drag;
    const to =
      drag.how === 'move'
        ? { x: nearest(lefts.slice(0, COLUMNS), from.left + dx), y: nearest(tops, from.top + dy) }
        : // the edge between two tiles is half a gap past the tile
          { w: nearest(lefts, from.right + GAP + dx) - box.x || 1, h: nearest(tops, from.bottom + GAP + dy) - box.y };
    // dragged past the right edge, the tile grows to the left
    if (to.w && from.right + dx > lefts[COLUMNS] + 20 && box.x + box.w === COLUMNS) to.w = box.w + 1;
    [drag.dx, drag.dy, drag.next] = [dx, dy, change(tab, boxes, drag.id, to)];
  }
  function onpointerup() {
    if (drag) keep(drag.next);
    drag = null;
  }
  async function keep(next: Box[]) {
    if (JSON.stringify(next) === JSON.stringify(boxes)) return;
    draft = next;
    const place = tab;
    await save(() => ({ tiles: { ...prefs.tiles, [place]: next } })).catch(() => {});
    if (draft === next) draft = null;
  }
  async function onkeydown(e: KeyboardEvent, box: Box) {
    const way = ({ ArrowRight: [1, 0], ArrowLeft: [-1, 0], ArrowDown: [0, 1], ArrowUp: [0, -1] } as const)[e.key];
    if (!editing.on || !way || e.ctrlKey || e.altKey) return;
    e.preventDefault();
    const [dx, dy] = way;
    const next = e.shiftKey ? change(tab, boxes, box.id, { w: box.w + dx, h: box.h + dy }) : step(tab, boxes, box.id, dx, dy);
    await keep(next);
    await tick();
    slots[box.id]?.focus(); // lost when the page moves it
    const b = next.find((n) => n.id === box.id)!;
    told = `${names[b.id]}: column ${b.x + 1}, row ${b.y + 1}, ${b.w} wide, ${b.h} high`;
  }
  const onescape = (e: KeyboardEvent) => {
    if (e.key !== 'Escape' || !drag) return;
    e.stopPropagation(); // the first Esc only lets go of the tile
    drag = null;
  };
</script>

<svelte:window onkeydowncapture={onescape} />

<div class={['board', { edit: editing.on }]} bind:this={grid}>
  {#if landing}<div class="landing" style:grid-area={area(landing)}></div>{/if}
  {#each shown as box (box.id)}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div
      class={['slot', { moving: landing?.id === box.id, low: box.h < 4 }]}
      role="group"
      aria-label={editing.on ? `${names[box.id]}: arrows move it, Shift and arrows size it` : `${names[box.id]} tile`}
      tabindex={editing.on ? 0 : undefined}
      bind:this={slots[box.id]}
      style:grid-area={area(box)}
      style:transform={landing?.id === box.id ? `translate(${drag!.dx}px, ${drag!.dy}px)` : null}
      onpointerdown={(e) => start(e, box, 'move')}
      {onpointermove}
      {onpointerup}
      onpointercancel={() => (drag = null)}
      onkeydown={(e) => onkeydown(e, box)}
      animate:flip={{ duration: 260 }}
    >
      <div class="inside" inert={editing.on}>{@render tiles[box.id]()}</div>
      {#if editing.on}
        <span class="corner" aria-hidden="true" onpointerdown={(e) => start(e, box, 'size')}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round"><path d="M20 8a12 12 0 0 1-12 12" /></svg>
        </span>
      {/if}
    </div>
  {/each}
</div>
{#if editing.on}<p class="heard" role="status">{told}</p>{/if}

<style>
  .board {
    grid-column: 1 / -1;
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    /* a tile whose content needs more than its rows still gets it */
    grid-auto-rows: minmax(40px, auto);
    gap: 12px;
  }
  .slot,
  .inside {
    min-width: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    border-radius: 28px;
  }
  .slot {
    position: relative;
  }
  .edit .slot {
    cursor: grab;
    touch-action: none;
  }
  /* over the tile, which may cover an outline of the slot */
  .edit .slot::after {
    content: '';
    position: absolute;
    inset: 0;
    border: 1px dashed var(--ink-quiet);
    border-radius: inherit;
    pointer-events: none;
  }
  .low :global(.tile) {
    padding-block: 12px;
    row-gap: 6px;
  }
  .edit .slot:focus-visible {
    outline: 2px solid var(--ink-accent);
  }
  .edit .moving {
    z-index: 2;
    opacity: 0.85;
    cursor: grabbing;
  }
  .landing {
    border: 2px dashed var(--ink-text);
    border-radius: 28px;
    box-sizing: border-box;
  }
  .corner {
    position: absolute;
    right: 0;
    bottom: 0;
    width: 44px;
    height: 44px;
    display: grid;
    place-items: center;
    color: var(--ink-text);
    cursor: nwse-resize;
    touch-action: none;
  }
  .heard {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: 0;
    overflow: hidden;
    clip-path: inset(50%);
  }
</style>

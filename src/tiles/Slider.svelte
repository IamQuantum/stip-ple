<script lang="ts">
  import { dotRow, dotsForPercent } from '../lib/dots';

  const DOTS = 16;
  const STEP = 2;

  let { label, short = label === 'Volume' ? 'VOL' : 'BRI', value, onchange }: { label: string; short?: string; value: number; onchange: (v: number) => void } = $props();

  // while dragging, the slider shows the drag, not the (lagging) system value
  let dragged = $state<number | null>(null);
  const shown = $derived(Math.round(dragged ?? value));

  let track: HTMLElement;
  let frame = 0;
  let pending: number | null = null;
  // at most one change per animation frame, however fast the pointer moves
  function send(v: number) {
    pending = v;
    if (frame) return;
    frame = requestAnimationFrame(() => {
      frame = 0;
      if (pending !== null) onchange(pending);
      pending = null;
    });
  }

  function at(e: PointerEvent) {
    const r = track.getBoundingClientRect();
    return Math.round(Math.min(100, Math.max(0, ((e.clientX - r.left) / (r.width || 1)) * 100)));
  }

  function down(e: PointerEvent) {
    (e.currentTarget as HTMLElement).setPointerCapture?.(e.pointerId);
    dragged = at(e);
    send(dragged);
  }
  function move(e: PointerEvent) {
    if (dragged === null) return;
    dragged = at(e);
    send(dragged);
  }
  function up() {
    if (dragged !== null) onchange(dragged);
    dragged = null;
  }
  function key(e: KeyboardEvent) {
    const d = { ArrowRight: STEP, ArrowUp: STEP, ArrowLeft: -STEP, ArrowDown: -STEP }[e.key];
    if (d === undefined) return;
    e.preventDefault();
    onchange(Math.min(100, Math.max(0, shown + d)));
  }
</script>

<div
  class="slider"
  role="slider"
  tabindex="0"
  aria-label={label}
  aria-valuemin="0"
  aria-valuemax="100"
  aria-valuenow={shown}
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={up}
  onkeydown={key}
>
  <span class="name">{short}</span>
  <span class="dots-row" aria-hidden="true" bind:this={track}>
    {#each dotRow(DOTS, dotsForPercent(shown, DOTS)) as d}<span class="d {d}"></span>{/each}
  </span>
  <span class="val">{shown}</span>
</div>

<style>
  .slider {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 32px;
    font-family: 'Space Mono', monospace;
    font-size: 11px;
    cursor: pointer;
    touch-action: none;
    border-radius: 16px;
  }
  .slider:focus-visible {
    outline: 2px solid var(--ink-accent);
    outline-offset: 2px;
  }
  .name {
    width: 30px;
    color: var(--ink-sub);
  }
  .dots-row {
    display: flex;
    justify-content: space-between;
    flex: 1;
  }
  .d {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--ink-off);
  }
  .d.on {
    background: var(--ink-text);
  }
  .val {
    width: 24px;
    text-align: right;
  }
</style>

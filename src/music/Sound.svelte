<script lang="ts">
  import { playerShape, type Shape } from '../lib/ipc';

  let { shape }: { shape: Shape } = $props();

  const BANDS = ['60', '150', '400', '1K', '2.4K', '6K', '12K'];
  const PRESETS = {
    Flat: [0, 0, 0, 0, 0, 0, 0],
    Bass: [10, 10, 2, -4, -2, 2, 4],
    Vocal: [-6, -4, -2, 4, 6, 4, 0],
    Soft: [4, 4, 2, 0, -4, -8, -10],
    Bright: [-2, -2, 0, 0, 4, 8, 10],
    'Hip hop': [10, 4, -4, 0, 4, 2, 2],
    Acoustic: [-4, 4, 2, -2, 2, 6, 4],
    Rock: [6, 4, -4, -2, 4, 6, 4],
    Electronic: [8, 4, -4, -6, 0, 6, 8],
  };
  const MOST = 12;
  const STEP = 2;
  const LEVELS = Array.from({ length: MOST + 1 }, (_, i) => MOST - i * STEP); // 12 down to -12

  // shown at once; the player's own news comes a moment later
  let mine = $state.raw<Shape | null>(null);
  const now = $derived(mine ?? shape);
  $effect(() => {
    void shape;
    mine = null;
  });
  const change = (to: Partial<Shape>) => void playerShape((mine = { ...now, ...to }));
  const same = (a: number[], b: number[]) => a.every((v, i) => v === b[i]);

  function set(band: number, db: number) {
    const to = Math.min(MOST, Math.max(-MOST, db));
    if (to !== now.bands[band]) change({ bands: now.bands.map((b, i) => (i === band ? to : b)) });
  }
  let held = $state<number | null>(null);
  function point(e: PointerEvent, band: number) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    set(band, LEVELS[Math.min(LEVELS.length - 1, Math.max(0, Math.floor(((e.clientY - r.top) / (r.height || 1)) * LEVELS.length)))]);
  }
  function key(e: KeyboardEvent, band: number) {
    const d = { ArrowUp: STEP, ArrowRight: STEP, ArrowDown: -STEP, ArrowLeft: -STEP }[e.key];
    if (!d || e.ctrlKey) return;
    e.preventDefault();
    set(band, now.bands[band] + d);
  }
  const signed = (db: number) => (db > 0 ? `+${db}` : `${db}`);
</script>

<div class="presets">
  {#each Object.entries(PRESETS) as [name, bands]}
    <button class={{ on: same(bands, now.bands) }} aria-pressed={same(bands, now.bands)} onclick={() => change({ bands })}>{name}</button>
  {/each}
</div>
<div class="bands">
  {#each BANDS.map((name, i) => ({ name, db: now.bands[i] })) as { name, db }, band}
    <div class="band">
      <span class="val">{signed(db)}</span>
      <div
        class="track"
        role="slider"
        tabindex="0"
        aria-label={`${name} Hz`}
        aria-orientation="vertical"
        aria-valuemin={-MOST}
        aria-valuemax={MOST}
        aria-valuenow={db}
        aria-valuetext={`${signed(db)} dB`}
        onpointerdown={(e) => (e.currentTarget.setPointerCapture?.(e.pointerId), (held = band), point(e, band))}
        onpointermove={(e) => held === band && point(e, band)}
        onpointerup={() => (held = null)}
        onpointercancel={() => (held = null)}
        onkeydown={(e) => key(e, band)}
      >
        {#each LEVELS as level}
          <span class={['d', { on: level === 0 || (level > 0 ? db >= level : db <= level), end: level === db }]}></span>
        {/each}
      </div>
      <span class="name">{name}</span>
    </div>
  {/each}
</div>
<button class="even" role="switch" aria-checked={now.even} onclick={() => change({ even: !now.even })}>
  <span class="what"><span>Even loudness</span><span class="hint">Every song about as loud as the next</span></span>
  <span class={['knob', { on: now.even }]} aria-hidden="true"></span>
</button>

<style>
  button {
    border: none;
    cursor: pointer;
  }
  .presets {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .presets button {
    height: 32px;
    padding: 0 14px;
    border-radius: 16px;
    background: var(--ink-chip);
    color: var(--ink-sub);
    font: 500 12px 'Inter', sans-serif;
  }
  .presets .on {
    background: var(--ink-text);
    color: var(--ink-card);
  }
  .bands {
    flex: 1;
    min-height: 0;
    display: flex;
    justify-content: space-between;
    padding: 4px;
  }
  .band {
    width: 44px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    font: 11px 'Space Mono', monospace;
  }
  .val {
    color: var(--ink-text);
  }
  .name {
    color: var(--ink-sub);
  }
  .track {
    flex: 1;
    width: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: space-between;
    padding: 2px 0;
    border-radius: 16px;
    cursor: pointer;
    touch-action: none;
  }
  .track:focus-visible {
    outline: 2px solid var(--ink-accent);
    outline-offset: 2px;
  }
  .d {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--ink-off);
  }
  .d.on {
    background: var(--ink-text);
  }
  .d.end {
    background: var(--ink-accent);
    transform: scale(1.4);
  }
  .even {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 44px;
    padding: 0 4px;
    border-radius: 14px;
    background: transparent;
    color: var(--ink-text);
    font: 500 13px 'Inter', sans-serif;
    text-align: left;
  }
  .what {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .hint {
    font-weight: 400;
    font-size: 12px;
    color: var(--ink-sub);
  }
  .knob {
    width: 40px;
    height: 24px;
    border-radius: 12px;
    background: radial-gradient(circle at 12px 12px, var(--ink-quiet) 7px, transparent 7.5px) var(--ink-chip);
  }
  .knob.on {
    background: radial-gradient(circle at 28px 12px, var(--ink-card) 7px, transparent 7.5px) var(--ink-text);
  }
</style>

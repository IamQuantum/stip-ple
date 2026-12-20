<script lang="ts">
  import { readMeters, type Meters } from '../lib/ipc';
  import { dotRow, dotsForPercent } from '../lib/dots';
  import { whileVisible } from '../lib/visible';

  const EVERY_MS = 2000;
  // the NET row is full at 10 MB/s
  const NET_FULL_BPS = 10_000_000;

  let m = $state<Meters | null>(null);

  $effect(() =>
    whileVisible(() => {
      let timer: ReturnType<typeof setTimeout>;
      let alive = true;
      const tick = async () => {
        const next = await readMeters();
        if (!alive) return;
        m = next;
        timer = setTimeout(tick, EVERY_MS);
      };
      tick();
      return () => {
        alive = false;
        clearTimeout(timer);
      };
    }),
  );

  const rate = (bps: number) => (bps >= 1e6 ? `${(bps / 1e6).toFixed(1)}M` : `${Math.round(bps / 1e3)}K`);

  const rows = $derived(
    m
      ? [
          { label: 'CPU', pct: m.cpu, val: `${Math.round(m.cpu)}%`, hot: false },
          { label: 'RAM', pct: m.ram, val: `${Math.round(m.ram)}%`, hot: false },
          ...(m.battery === null ? [] : [{ label: 'BAT', pct: m.battery, val: `${Math.round(m.battery)}%`, hot: false }]),
          { label: 'NET', pct: (m.net_bps / NET_FULL_BPS) * 100, val: rate(m.net_bps), hot: true },
        ]
      : [],
  );
</script>

<section class="tile system" aria-label="System">
  <span class="label">SYSTEM</span>
  {#each rows as r (r.label)}
    <div class="row">
      <span class="name">{r.label}</span>
      <div class="dots-row" aria-hidden="true">
        {#each dotRow(10, dotsForPercent(r.pct, 10), r.hot) as d}<span class="d {d}"></span>{/each}
      </div>
      <span class="val">{r.val}</span>
    </div>
  {/each}
</section>

<style>
  .system {
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    font-family: 'Space Mono', monospace;
    font-size: 11px;
  }
  .name {
    width: 30px;
    color: var(--ink-sub);
  }
  .dots-row {
    display: flex;
    gap: 3px;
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
  .d.hot {
    background: var(--ink-accent);
  }
</style>

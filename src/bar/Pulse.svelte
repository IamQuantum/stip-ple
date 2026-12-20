<script lang="ts">
  import type { Pulse } from '../lib/pulse';
  import { dotRow, dotsForPercent } from '../lib/dots';

  let { pulse }: { pulse: Pulse } = $props();

  const muted = $derived('muted' in pulse && !!pulse.muted);
  const name = $derived(pulse.kind === 'volume' ? 'Volume' : pulse.kind === 'brightness' ? 'Brightness' : 'Charging');
  const label = $derived(muted ? `${name} muted` : `${name} ${Math.round(pulse.level)}%`);
  const row = $derived(dotRow(16, muted ? 0 : dotsForPercent(pulse.level, 16)));
</script>

<span class="pulse" aria-label={label}>
  <span class="name">{name.toUpperCase()}</span>
  <span class="row">{#each row as d}<span class="d {d}"></span>{/each}</span>
</span>

<style>
  .pulse {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .name {
    font-family: 'Space Mono', monospace;
    font-size: 11px;
    color: var(--ink-sub);
  }
  .row {
    display: flex;
    gap: 4px;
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
</style>

<script lang="ts">
  import type { Pulse } from '../lib/pulse';
  import { dotRow, dotsForPercent } from '../lib/dots';
  import ChargeRing from './ChargeRing.svelte';

  let { pulse }: { pulse: Pulse } = $props();

  const muted = $derived('muted' in pulse && !!pulse.muted);
  const name = $derived(pulse.kind === 'volume' ? 'Volume' : pulse.kind === 'brightness' ? 'Brightness' : 'Charging');
  const short = $derived(pulse.kind === 'volume' ? 'VOL' : pulse.kind === 'brightness' ? 'BRI' : 'CHG');
  const label = $derived(muted ? `${name} muted` : `${name} ${Math.round(pulse.level)}%`);
  const row = $derived(dotRow(16, muted ? 0 : dotsForPercent(pulse.level, 16)));
</script>

<span class="pulse" aria-label={label}>
  <span class="name">{short}</span>
  {#if pulse.kind === 'charging'}
    <ChargeRing level={pulse.level} />
  {:else}
    <span class="row">{#each row as d}<span class="d {d}"></span>{/each}</span>
  {/if}
  <span class="dots value">{muted ? 'MUTE' : Math.round(pulse.level)}</span>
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
  .value {
    font-weight: 900;
    font-size: 20px;
  }
</style>

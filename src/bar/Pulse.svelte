<script lang="ts">
  import { agentName } from '../lib/settings.svelte';
  import type { Pulse } from '../lib/pulse';
  import { dotRow, dotsForPercent } from '../lib/dots';
  import ChargeRing from './ChargeRing.svelte';

  let { pulse }: { pulse: Pulse } = $props();

  const muted = $derived('muted' in pulse && !!pulse.muted);
  const name = $derived(pulse.kind === 'volume' ? 'Volume' : pulse.kind === 'brightness' ? 'Brightness' : 'Charging');
  const short = $derived(pulse.kind === 'volume' ? 'VOL' : pulse.kind === 'brightness' ? 'BRI' : 'CHG');
  const level = $derived('level' in pulse ? pulse.level : 0);
  const label = $derived(muted ? `${name} muted` : `${name} ${Math.round(level)}%`);
  const row = $derived(dotRow(16, muted ? 0 : dotsForPercent(level, 16)));
</script>

{#if pulse.kind === 'song'}
<span class="pulse" aria-label={`Now playing ${pulse.title}${pulse.artist && ` by ${pulse.artist}`}`}>
  <span class="live"></span>
  <span class="song">{pulse.title}</span>
  <span class="song artist">{pulse.artist}</span>
</span>
{:else if pulse.kind === 'phone'}
<span class="pulse" aria-label={`New from ${pulse.app}`}>
  <span class="live"></span>
  <span class="name">{pulse.app}</span>
</span>
{:else if pulse.kind === 'told'}
<span class="pulse">
  <span class="live"></span>
  <span class="name">{pulse.words}</span>
</span>
{:else if pulse.kind === 'claude'}
<span class="pulse">
  <span class="live"></span>
  <span class="name">{agentName().toUpperCase()} {pulse.what === 'asks' ? 'ASKS' : 'IS DONE'}</span>
</span>
{:else}
<span class="pulse" aria-label={label}>
  <span class="name">{short}</span>
  {#if pulse.kind === 'charging'}
    <ChargeRing {level} />
  {:else}
    <span class="row">{#each row as d}<span class="d {d}"></span>{/each}</span>
  {/if}
  <span class="dots value">{muted ? 'MUTE' : Math.round(level)}</span>
</span>
{/if}

<style>
  .pulse {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .live {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--ink-accent);
  }
  .song {
    max-width: 240px;
    overflow: hidden;
    text-overflow: ellipsis;
    font: 600 13px 'Inter', sans-serif;
  }
  .artist {
    max-width: 160px;
    font-weight: 400;
    color: var(--ink-sub);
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

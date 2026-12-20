<script lang="ts">
  import { everyMinute, formatTime } from '../lib/clock';
  import { onBrightness, onCharging, onVolume, toggleSheet } from '../lib/ipc';
  import { createPulse, type Pulse } from '../lib/pulse';
  import PulseView from './Pulse.svelte';

  let time = $state(formatTime(new Date()));
  let hovering = $state(false);
  let pulse = $state<Pulse | null>(null);
  const pulses = createPulse((p) => (pulse = p));

  $effect(() => everyMinute((d) => (time = formatTime(d))));
  $effect(() => {
    const offs = [
      onVolume((v) => pulses.show({ kind: 'volume', level: v.level, muted: v.muted })),
      onBrightness((level) => pulses.show({ kind: 'brightness', level })),
      onCharging((level) => pulses.show({ kind: 'charging', level })),
    ];
    return () => offs.forEach((off) => off.then((f) => f()));
  });
</script>

<button
  class={['dot', { hovering, pulsing: pulse !== null }]}
  aria-label="Open the Sheet"
  onclick={toggleSheet}
  onmouseenter={() => (hovering = true)}
  onmouseleave={() => (hovering = false)}
>
  {#if pulse}
    <PulseView {pulse} />
  {:else}
    <span class="dots time">{time}</span>
  {/if}
</button>

<style>
  .dot {
    height: 40px;
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 0 16px;
    background: var(--ink-panel);
    border: 1px solid var(--ink-border);
    border-radius: 20px;
    white-space: nowrap;
    cursor: pointer;
    transition: padding 150ms ease-out;
  }
  /* hover only stretches the Dot; it never opens anything */
  .dot.hovering {
    padding: 0 24px;
  }
  /* a Pulse stretches the Dot, the same easing as hover */
  .dot.pulsing {
    padding: 0 22px;
  }
  .time {
    font-weight: 900;
    font-size: 20px;
  }
</style>

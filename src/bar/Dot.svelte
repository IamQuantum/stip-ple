<script lang="ts">
  import { everyMinute, formatTime } from '../lib/clock';
  import { onBrightness, onCharging, onVolume, toggleSheet } from '../lib/ipc';
  import { createPulse, type Pulse } from '../lib/pulse';
  import PulseView from './Pulse.svelte';

  // side padding inside the capsule, wider while hovered
  const PAD = 16;
  const PAD_HOVER = 24;

  let time = $state(formatTime(new Date()));
  let hovering = $state(false);
  let pulse = $state<Pulse | null>(null);
  // the last Pulse stays drawn while it fades out
  let last = $state<Pulse | null>(null);
  const pulses = createPulse((p) => {
    pulse = p;
    if (p) last = p;
  });

  let timeEl: HTMLElement;
  let pulseEl = $state<HTMLElement>();
  let width = $state<number>();
  let fontsReady = $state(false);

  $effect(() => everyMinute((d) => (time = formatTime(d))));
  $effect(() => {
    const offs = [
      onVolume((v) => pulses.show({ kind: 'volume', level: v.level, muted: v.muted })),
      onBrightness((level) => pulses.show({ kind: 'brightness', level })),
      onCharging((level) => pulses.show({ kind: 'charging', level })),
    ];
    return () => offs.forEach((off) => off.then((f) => f()));
  });
  // Doto changes the time's width once it loads
  $effect(() => {
    document.fonts?.ready.then(() => (fontsReady = true));
  });
  // the capsule's width follows whatever is showing; CSS animates the change
  $effect(() => {
    void fontsReady;
    void last;
    const el = pulse ? pulseEl : timeEl;
    const pad = hovering ? PAD_HOVER : PAD;
    // +2 for the 1px outline on each side
    if (el) width = el.offsetWidth + pad * 2 + 2;
  });
</script>

<button
  class={['dot', { hovering, pulsing: pulse !== null }]}
  style:width={width === undefined ? undefined : `${width}px`}
  aria-label="Open the Sheet"
  onclick={toggleSheet}
  onmouseenter={() => (hovering = true)}
  onmouseleave={() => (hovering = false)}
>
  <span class="layer">
    <span bind:this={timeEl} class={['dots time fade', pulse ? 'out' : 'in']} aria-hidden={pulse ? 'true' : undefined}>{time}</span>
  </span>
  {#if last}
    <span class="layer">
      <span bind:this={pulseEl} class={['fade', pulse ? 'in' : 'out']} aria-hidden={pulse ? undefined : 'true'}>
        <PulseView pulse={last} />
      </span>
    </span>
  {/if}
</button>

<style>
  .dot {
    position: relative;
    height: 34px;
    min-width: 34px;
    padding: 0;
    box-sizing: border-box;
    background: var(--ink-chip);
    border: 1px solid var(--ink-border);
    border-radius: 17px;
    overflow: hidden;
    cursor: pointer;
    /* always animated: Windows' "Animation effects" is often off, and a jump reads as a glitch */
    transition: width 280ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .layer {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    pointer-events: none;
  }
  .fade {
    display: inline-flex;
    align-items: center;
    white-space: nowrap;
    transition: opacity 140ms ease;
  }
  /* outgoing content leaves first, the incoming one waits for it */
  .out {
    opacity: 0;
  }
  .in {
    opacity: 1;
    transition-delay: 160ms;
  }
  .time {
    font-weight: 900;
    font-size: 20px;
  }
</style>

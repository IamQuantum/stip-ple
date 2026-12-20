<script lang="ts">
  import {
    getBrightness,
    getToggles,
    getVolume,
    onBrightness,
    onVolume,
    setBrightness,
    setToggle,
    setVolume,
    type Toggle,
  } from '../lib/ipc';
  import { whileVisible } from '../lib/visible';
  import Slider from './Slider.svelte';

  const NAMES: Record<Toggle, string> = {
    wifi: 'Wi-Fi',
    bluetooth: 'Bluetooth',
    'do-not-disturb': 'Focus',
    'night-light': 'Night',
  };

  let toggles = $state<[Toggle, boolean][]>([]);
  let volume = $state(0);
  // null: this screen has no brightness control
  let brightness = $state<number | null>(null);

  // the hidden Sheet stays loaded and toggles send no events: re-read them each time it opens
  $effect(() =>
    whileVisible(() => {
      getToggles().then((t) => (toggles = t));
      return () => {};
    }),
  );
  $effect(() => {
    getVolume().then((v) => (volume = v.level));
    getBrightness().then((b) => (brightness = b));
    const offs = [onVolume((v) => (volume = v.level)), onBrightness((b) => (brightness = b))];
    return () => offs.forEach((off) => off.then((f) => f()));
  });

  async function flip(i: number) {
    const [toggle, on] = toggles[i];
    toggles[i] = [toggle, await setToggle(toggle, !on)];
  }
</script>

<section class="tile toggles" aria-label="Toggles">
  <Slider label="Volume" value={volume} onchange={setVolume} />
  {#if brightness !== null}
    <Slider label="Brightness" value={brightness} onchange={setBrightness} />
  {/if}
  <div class="grid">
    {#each toggles as [toggle, on], i (toggle)}
      <button class={['toggle', { on }]} aria-pressed={on} onclick={() => flip(i)}>
        <span class="led" aria-hidden="true"></span>{NAMES[toggle]}
      </button>
    {/each}
  </div>
</section>

<style>
  .toggles {
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px;
    margin-top: 4px;
  }
  .toggle {
    border: none;
    border-radius: 22px;
    background: var(--ink-chip);
    color: var(--ink-text);
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    justify-content: space-between;
    gap: 10px;
    padding: 14px;
    font: 500 12px Inter, sans-serif;
    min-height: 44px;
    cursor: pointer;
  }
  .toggle.on {
    background: var(--ink-text);
    color: var(--ink-card);
  }
  .toggle:focus-visible {
    outline: 2px solid var(--ink-accent);
    outline-offset: 2px;
  }
  .led {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--ink-off);
  }
  .on .led {
    background: var(--ink-accent);
  }
</style>

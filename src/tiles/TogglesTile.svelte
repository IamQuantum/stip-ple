<script lang="ts">
  import {
    connectedName,
    getBrightness,
    getToggles,
    getVolume,
    onBrightness,
    onNetwork,
    onVolume,
    setBrightness,
    setToggle,
    setVolume,
    type Listed,
    type Toggle,
  } from '../lib/ipc';
  import { click } from '../lib/settings.svelte';
  import { whileVisible } from '../lib/visible';
  import ConnectionList from './ConnectionList.svelte';
  import Slider from './Slider.svelte';

  /** Which toggle's list stands in for the sliders and toggles. */
  let { list = $bindable(null) }: { list?: Listed | null } = $props();

  const NAMES: Record<Toggle, string> = {
    wifi: 'Wi-Fi',
    bluetooth: 'Bluetooth',
    'do-not-disturb': 'Focus',
    'night-light': 'Night',
  };

  let toggles = $state<[Toggle, boolean][]>([]);
  // the network and the device in use
  let names = $state<Partial<Record<Toggle, string | null>>>({});
  let volume = $state(0);
  // null: this screen has no brightness control
  let brightness = $state<number | null>(null);

  const LISTED: Listed[] = ['wifi', 'bluetooth'];
  const name = (t: Listed) => connectedName(t).then((n) => (names[t] = n));
  const listed = (t: Toggle): t is Listed => t === 'wifi' || t === 'bluetooth';

  /** What the toggle is connected to, if anything. */
  const used = (t: Toggle, on: boolean) => [names[t]].filter((n) => on && n);
  const listOn = $derived(toggles.find(([t]) => t === list)?.[1] ?? true);

  // the hidden Sheet stays loaded and toggles send no events: re-read them each time it opens
  $effect(() =>
    whileVisible(() => {
      getToggles().then((t) => (toggles = t));
      LISTED.forEach(name);
      return () => (list = null);
    }),
  );
  $effect(() => {
    getVolume().then((v) => (volume = v.level));
    getBrightness().then((b) => (brightness = b));
    const offs = [onVolume((v) => (volume = v.level)), onBrightness((b) => (brightness = b)), onNetwork(() => name('wifi'))];
    return () => offs.forEach((off) => off.then((f) => f()));
  });

  async function flip(i: number) {
    const [toggle, on] = toggles[i];
    click('soundToggles');
    toggles[i] = [toggle, await setToggle(toggle, !on)];
    if (listed(toggle)) name(toggle);
  }
</script>

<section class={['tile toggles', { list }]} aria-label="Toggles">
{#if list}
  <ConnectionList kind={list} on={listOn} onback={() => (list = null)} />
{:else}
  <Slider label="Volume" value={volume} onchange={setVolume} />
  {#if brightness !== null}
    <Slider label="Brightness" value={brightness} onchange={setBrightness} />
  {/if}
  <div class="grid">
    {#each toggles as [toggle, on], i (toggle)}
      <div class="cell">
        <button class={['toggle', { on }]} aria-pressed={on} aria-label={[NAMES[toggle], ...used(toggle, on)].join(', ')} onclick={() => flip(i)}>
          <span class="led" aria-hidden="true"></span>
          <span class="name" title={used(toggle, on)[0]}>{used(toggle, on)[0] ?? NAMES[toggle]}</span>
        </button>
        {#if listed(toggle)}
          <button class={['open', { on }]} aria-label={toggle === 'wifi' ? 'Wi-Fi networks' : 'Bluetooth devices'} onclick={() => (list = toggle)}>
            {@render icon(toggle)}
          </button>
        {/if}
      </div>
    {/each}
  </div>
{/if}
</section>

{#snippet icon(t: Listed)}
  <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    <path d={t === 'wifi' ? 'M2 9a15 15 0 0 1 20 0M5 12.5a10 10 0 0 1 14 0M8.5 16a5 5 0 0 1 7 0M12 19.5h.01' : 'M7 7l10 10-5 5V2l5 5L7 17'} />
  </svg>
  <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    <path d="M9 6l6 6-6 6" />
  </svg>
{/snippet}

<style>
  .toggles {
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  /* as tall as with both sliders: a long list scrolls instead of stretching the Sheet */
  .list {
    box-sizing: border-box;
    height: 252px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px;
    margin-top: 4px;
  }
  .cell {
    position: relative;
    display: flex;
  }
  .name {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* the corner of the toggle opens its list */
  .open {
    position: absolute;
    top: 2px;
    right: 2px;
    display: flex;
    align-items: center;
    justify-content: center;
    height: 32px;
    padding: 0 8px;
    border: none;
    border-radius: 16px;
    background: none;
    color: var(--ink-text);
    cursor: pointer;
  }
  .open.on {
    color: var(--ink-card);
  }
  .open:hover {
    background: color-mix(in srgb, currentColor 14%, transparent);
  }
  .open:focus-visible {
    outline: 2px solid var(--ink-accent);
  }
  .toggle {
    flex: 1;
    min-width: 0;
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

<script lang="ts">
  import { everyMinute, formatDate } from '../lib/clock';
  import { getNetwork, getPower, onNetwork, onPower, onTrayOpen, toggleTray, toggleWifi, type NetKind, type Power } from '../lib/ipc';

  import { prefs } from '../lib/settings.svelte';

  let net = $state<NetKind>('none');
  let power = $state<Power | null>(null);
  let date = $state(formatDate(new Date()));
  let trayOpen = $state(false);

  $effect(() => {
    getNetwork().then((n) => (net = n));
    getPower().then((p) => (power = p));
    const offs = [onNetwork((n) => (net = n)), onPower((p) => (power = p)), onTrayOpen((o) => (trayOpen = o))];
    return () => offs.forEach((off) => off.then((f) => f()));
  });
  $effect(() => everyMinute((d) => (date = formatDate(d))));

  const NET_LABEL: Record<NetKind, string> = { wifi: 'Wi-Fi connected', ethernet: 'Ethernet', none: 'No network' };
</script>

<div class="status">
  <button class="arrow" aria-label="Show background apps" aria-expanded={trayOpen} onclick={toggleTray}>
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <path d={trayOpen ? 'M6 15l6-6 6 6' : 'M6 9l6 6 6-6'} />
    </svg>
  </button>
  <button class="arrow" aria-label={NET_LABEL[net]} title="Wi-Fi networks" onclick={toggleWifi}>
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      {#if net === 'wifi'}
        <path d="M2 9a15 15 0 0 1 20 0M5 12.5a10 10 0 0 1 14 0M8.5 16a5 5 0 0 1 7 0M12 19.5h.01" />
      {:else if net === 'ethernet'}
        <path d="M5 4h14v10H5zM9 14v3M15 14v3M12 14v6M8 8v2M11 8v2M14 8v2" />
      {:else}
        <path d="M2 9a15 15 0 0 1 20 0M5 12.5a10 10 0 0 1 14 0M8.5 16a5 5 0 0 1 7 0M3 3l18 18" />
      {/if}
    </svg>
  </button>
  {#if power?.battery != null && !prefs.pillBattery}
    <span><span class="label">BAT</span> {Math.round(power.battery)}%</span>
  {/if}
  <span>{date}</span>
</div>

<style>
  .status {
    display: flex;
    align-items: center;
    gap: 16px;
    padding-right: 6px;
    font-family: 'Space Mono', monospace;
    font-size: 12px;
    color: var(--ink-text);
    white-space: nowrap;
  }
  .arrow {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    padding: 0;
    border: none;
    border-radius: 13px;
    background: transparent;
    color: var(--ink-text);
    cursor: pointer;
  }
  .arrow:hover,
  .arrow:focus-visible,
  .arrow[aria-expanded='true'] {
    background: var(--ink-chip);
    outline: none;
  }
  .label {
    color: var(--ink-quiet);
  }
</style>

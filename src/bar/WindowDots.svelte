<script lang="ts">
  import { focusWindow, listWindows, onWindows, type WinDot } from '../lib/ipc';

  const MAX = 12;

  let wins = $state<WinDot[]>([]);

  $effect(() => {
    listWindows().then((w) => (wins = w ?? []));
    const off = onWindows((w) => (wins = w));
    return () => off.then((f) => f());
  });

  const shown = $derived(wins.slice(0, MAX));
</script>

<div class={["dots-zone", { empty: wins.length === 0 }]}>
  {#each shown as w (w.id)}
    <button class={{ lit: w.focused }} aria-label={w.title} aria-current={w.focused ? 'true' : undefined} onclick={() => focusWindow(w.id)}>
      <span class="d"></span>
    </button>
  {/each}
  {#if wins.length > MAX}<span class="more">+{wins.length - MAX}</span>{/if}
</div>

<style>
  /* its own pill: the bar itself is transparent over the wallpaper */
  .dots-zone {
    display: inline-flex;
    align-items: center;
    height: 32px;
    padding: 0 6px;
    max-width: 100%;
    box-sizing: border-box;
    overflow: hidden;
    background: var(--ink-panel);
    border: 1px solid var(--ink-border);
    border-radius: 16px;
  }
  .empty {
    display: none;
  }
  button {
    /* 24 px target around an 8 px dot */
    width: 24px;
    height: 24px;
    padding: 0;
    border: none;
    background: none;
    display: grid;
    place-items: center;
    cursor: pointer;
    flex-shrink: 0;
  }
  .d {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--ink-text);
  }
  .lit .d {
    background: var(--ink-accent);
  }
  .more {
    font-family: 'Space Mono', monospace;
    font-size: 11px;
    color: var(--ink-text);
    padding-left: 4px;
  }
</style>

<script lang="ts">
  import { hideTray, onTray, trayClick, trayIcons, type TrayItem } from '../lib/ipc';

  let items = $state<TrayItem[]>([]);

  $effect(() => {
    trayIcons().then((list) => (items = list));
    const off = onTray((list) => (items = list));
    return () => void off.then((f) => f());
  });

  const onkeydown = (e: KeyboardEvent) => e.key === 'Escape' && hideTray();
</script>

<svelte:window {onkeydown} />

<div class="flyout">
  {#each items as item (item.id)}
    <button
      class="app"
      aria-label={item.tip}
      title={item.tip}
      onclick={() => trayClick(item.id, 'left')}
      oncontextmenu={(e) => {
        e.preventDefault();
        trayClick(item.id, 'right');
      }}
      ondblclick={() => trayClick(item.id, 'double')}
    >
      {#if item.icon}
        <img src={item.icon} alt="" width="20" height="20" />
      {:else}
        <span class="letter">{item.tip.charAt(0).toUpperCase() || '?'}</span>
      {/if}
    </button>
  {:else}
    <p class="empty">No background apps</p>
  {/each}
</div>

<style>
  /* many tray icons are plain white, made for a dark taskbar: the edge keeps them visible in light Inks */
  img {
    filter: drop-shadow(0 0 0.5px var(--ink-quiet)) drop-shadow(0 0 1px var(--ink-quiet));
  }
  .flyout {
    box-sizing: border-box;
    height: 100vh;
    /* the window is 24 + rows × 48 px tall: 11 px padding plus the 1 px border fills it exactly */
    padding: 11px;
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    grid-auto-rows: 48px;
    align-content: start;
    background: var(--ink-panel);
    border: 1px solid var(--ink-border);
    border-radius: 12px;
    overflow-y: auto;
  }
  .app {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    margin: auto;
    border: none;
    border-radius: 10px;
    background: transparent;
    color: var(--ink-text);
    cursor: pointer;
  }
  .app:hover,
  .app:focus-visible {
    background: var(--ink-chip);
    outline: none;
  }
  .letter {
    font-family: 'Space Mono', monospace;
    font-size: 14px;
  }
  .empty {
    grid-column: 1 / -1;
    margin: auto;
    font-family: 'Space Mono', monospace;
    font-size: 12px;
    color: var(--ink-quiet);
  }
</style>

<script lang="ts">
  import { focusWindow, listWindows, onWindows, windowIcon, type WinDot } from '../lib/ipc';

  const MAX = 12;

  let wins = $state<WinDot[]>([]);
  // id → icon data URL (null: the window has none); Rust caches per app, this per window
  let icons = $state<Record<number, string | null>>({});

  $effect(() => {
    listWindows().then((w) => (wins = w ?? []));
    const off = onWindows((w) => (wins = w));
    return () => off.then((f) => f());
  });

  $effect(() => {
    const open = new Set(wins.map((w) => w.id));
    for (const id of Object.keys(icons).map(Number)) if (!open.has(id)) delete icons[id];
    for (const w of wins) {
      if (w.id in icons) continue;
      icons[w.id] = null;
      windowIcon(w.id).then((url) => (icons[w.id] = url ?? null));
    }
  });

  const shown = $derived(wins.slice(0, MAX));
</script>

<div class="icons">
  {#each shown as w (w.id)}
    <button
      class={['win', { focused: w.focused }]}
      aria-label={w.title}
      title={w.title}
      aria-current={w.focused ? 'true' : undefined}
      onclick={() => focusWindow(w.id)}
    >
      {#if icons[w.id]}
        <span class="icon" aria-hidden="true" style="mask-image: url('{icons[w.id]}'); -webkit-mask-image: url('{icons[w.id]}')"></span>
      {:else}
        <svg class="glyph" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="4" width="18" height="16" rx="2" /><path d="M3 9h18" /></svg>
      {/if}
      {#if w.focused}<span class="name">{w.app || w.title}</span>{/if}
    </button>
  {/each}
  {#if wins.length > MAX}<span class="more">+{wins.length - MAX}</span>{/if}
</div>

<style>
  .icons {
    display: flex;
    align-items: center;
    gap: 2px;
    min-width: 0;
  }
  .win {
    height: 28px;
    min-width: 28px;
    padding: 0 6px;
    border: none;
    border-radius: 14px;
    background: none;
    color: var(--ink-sub);
    display: flex;
    align-items: center;
    gap: 6px;
    cursor: pointer;
    flex-shrink: 0;
  }
  .win:hover {
    color: var(--ink-text);
  }
  .win:focus-visible {
    outline: 2px solid var(--ink-accent);
    outline-offset: 1px;
  }
  .focused {
    background: var(--ink-chip);
    color: var(--ink-text);
    padding: 0 10px 0 7px;
  }
  /* the app's own icon as a stencil, filled with the ink's colour */
  .icon {
    width: 16px;
    height: 16px;
    flex: none;
    background: currentColor;
    mask-size: contain;
    mask-repeat: no-repeat;
    mask-position: center;
    -webkit-mask-size: contain;
    -webkit-mask-repeat: no-repeat;
    -webkit-mask-position: center;
  }
  .glyph {
    flex: none;
  }
  .name {
    font: 500 12px Inter, sans-serif;
    max-width: 160px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    animation: open 280ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  @keyframes open {
    from {
      max-width: 0;
      opacity: 0;
    }
  }
  .more {
    font-family: 'Space Mono', monospace;
    font-size: 11px;
    color: var(--ink-sub);
    padding-left: 4px;
  }
</style>

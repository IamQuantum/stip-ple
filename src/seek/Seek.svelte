<script lang="ts">
  import { hideSheet, onSeekReady, seek, seekIcon, seekOpen, type Hit } from '../lib/ipc';

  const LABELS = { app: 'APPS', setting: 'SETTINGS', folder: 'FOLDERS', file: 'FILES' };

  let query = $state('');
  let hits = $state.raw<Hit[]>([]);
  let chosen = $state(0);
  let message = $state('');
  let icons = $state<Record<string, string | null>>({});
  let field: HTMLInputElement;
  let list = $state<HTMLElement>();
  let asked = 0;

  $effect(() => field.focus());

  async function search() {
    const mine = ++asked;
    const found = query.trim() ? await seek(query) : [];
    if (mine !== asked) return;
    const before = hits[chosen]?.target;
    hits = found;
    // the list grows while it is read: stay on the row that was chosen
    chosen = chosen ? Math.max(0, found.findIndex((h) => h.target === before)) : 0;
    message = query.trim() && !found.length ? 'Nothing found' : '';
    for (const h of found) {
      if (h.kind === 'setting' || h.target in icons) continue;
      icons[h.target] = null;
      seekIcon(h.target).then((i) => (icons[h.target] = i));
    }
  }

  $effect(() => {
    const off = onSeekReady(search);
    return () => void off.then((f) => f());
  });

  async function open(hit: Hit | undefined) {
    if (!hit) return;
    message = '';
    try {
      await seekOpen(hit.target);
    } catch (e) {
      message = String(e);
    }
  }

  function onkeydown(e: KeyboardEvent) {
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (step) {
      e.preventDefault();
      chosen = Math.min(hits.length - 1, Math.max(0, chosen + step));
      list?.querySelectorAll('[role=option]')[chosen]?.scrollIntoView?.({ block: 'nearest' });
    } else if (e.key === 'Enter') open(hits[chosen]);
    else if (e.key === 'Escape') hideSheet();
  }

  const onbackdrop = (e: MouseEvent) => e.target === e.currentTarget && hideSheet();
</script>

<svelte:window {onkeydown} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="backdrop" onclick={onbackdrop}>
  <div class="field">
    <span class="dots star" aria-hidden="true">✳</span>
    <input
      role="combobox"
      aria-label="Search"
      aria-expanded={hits.length > 0}
      aria-controls="hits"
      aria-activedescendant={hits.length ? `hit-${chosen}` : undefined}
      placeholder="Search apps, settings and files"
      spellcheck="false"
      autocomplete="off"
      bind:this={field}
      bind:value={query}
      oninput={() => {
        chosen = 0;
        search();
      }}
    />
  </div>
  <div class={['card', { empty: !hits.length && !message }]}>
    <p class="note" role="status">{message}</p>
    <!-- the field keeps the keyboard; rows are chosen with the arrows -->
    <div class="hits" id="hits" role="listbox" aria-label="Results" bind:this={list}>
      {#each hits as hit, i (hit.target)}
        {#if hit.kind !== hits[i - 1]?.kind}<span class="label">{LABELS[hit.kind]}</span>{/if}
        <div
          class={['hit', { chosen: i === chosen }]}
          id={`hit-${i}`}
          role="option"
          tabindex="-1"
          aria-selected={i === chosen}
          onclick={() => open(hit)}
        >
          <span class="icon">
            {#if icons[hit.target]}
              <img src={icons[hit.target]} alt="" width="24" height="24" />
            {:else if hit.kind === 'setting'}
              <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
                <path d="M4 7h10M18 7h2M4 17h2M10 17h10M16 4.5v5M8 14.5v5" />
              </svg>
            {/if}
          </span>
          <span class="name">{hit.name}</span>
          <span class="detail">{hit.detail}</span>
        </div>
      {/each}
    </div>
  </div>
</div>

<style>
  .backdrop {
    height: 100vh;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .field,
  .card {
    box-sizing: border-box;
    background: var(--ink-panel);
    border: 1px solid var(--ink-border);
  }
  .field {
    flex-shrink: 0;
    height: 64px;
    padding: 0 24px;
    border-radius: 32px;
    display: flex;
    align-items: center;
    gap: 16px;
  }
  .star {
    font-weight: 900;
    font-size: 24px;
    color: var(--ink-accent);
  }
  input {
    flex: 1;
    min-width: 0;
    height: 100%;
    padding: 0;
    border: none;
    outline: none;
    background: none;
    color: var(--ink-text);
    font: 20px 'Inter', sans-serif;
  }
  input::placeholder {
    color: var(--ink-quiet);
  }
  .card {
    min-height: 0;
    padding: 8px;
    border-radius: 28px;
    display: flex;
    flex-direction: column;
  }
  .card.empty {
    display: none;
  }
  .note {
    margin: 0;
    padding: 12px 16px;
    font-size: 13px;
    color: var(--ink-sub);
  }
  .note:empty {
    display: none;
  }
  .hits {
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--ink-off) transparent;
  }
  .label {
    display: block;
    padding: 10px 16px 6px;
  }
  .hit {
    height: 44px;
    padding: 0 16px;
    border-radius: 20px;
    display: flex;
    align-items: center;
    gap: 14px;
    cursor: pointer;
  }
  .hit:hover {
    background: var(--ink-card);
  }
  .hit.chosen {
    background: var(--ink-chip);
  }
  .icon {
    width: 24px;
    height: 24px;
    flex-shrink: 0;
    display: grid;
    place-items: center;
    color: var(--ink-sub);
  }
  .name,
  .detail {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .name {
    font-size: 14px;
    max-width: 65%;
    flex-shrink: 0;
  }
  .detail {
    margin-left: auto;
    font-size: 12px;
    color: var(--ink-quiet);
  }
</style>

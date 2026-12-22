<script lang="ts">
  import { chat, chatSend, hideSheet, mediaNext, mediaPrevious, mediaToggle, onChat, toggleSeek, type ChatState, type Listed, type TabId } from '../lib/ipc';
  import { DEFAULT_INK } from '../lib/inks';
  import { whileVisible } from '../lib/visible';
  import ClaudeTile from '../tiles/ClaudeTile.svelte';
  import ClipboardTile from '../tiles/ClipboardTile.svelte';
  import ClockTile from '../tiles/ClockTile.svelte';
  import CalendarTile from '../tiles/CalendarTile.svelte';
  import Music from '../music/Music.svelte';
  import NoteTile from '../tiles/NoteTile.svelte';
  import NowPlayingTile from '../tiles/NowPlayingTile.svelte';
  import PhoneTab from '../tiles/PhoneTab.svelte';
  import PlaceholderTile from '../tiles/PlaceholderTile.svelte';
  import SystemTile from '../tiles/SystemTile.svelte';
  import TodoTile from '../tiles/TodoTile.svelte';
  import TogglesTile from '../tiles/TogglesTile.svelte';

  const TABS: [TabId, string][] = [
    ['home', 'Home'],
    ['phone', 'Phone'],
    ['notes', 'Notes'],
    ['claude', 'Claude'],
  ];

  let tab = $state<TabId>('home');
  // the music view stands in for the Home tiles until Back or Esc
  let music = $state(false);
  /** The Wi-Fi or Bluetooth list on Home; the bar's network icon opens it too. */
  let { list = $bindable(null) }: { list?: Listed | null } = $props();
  $effect(() => {
    if (list) [tab, music] = ['home', false];
  });

  let talk = $state<ChatState | null>(null);
  let question = $state('');
  $effect(() => {
    const off = onChat((s) => (talk = s));
    return () => off.then((f) => f());
  });
  $effect(() =>
    whileVisible(() => {
      chat().then((s) => {
        talk = s;
        // a question that came while the Sheet was closed
        if (s?.asks.length) [tab, music, list] = ['claude', false, null];
      });
      return () => {};
    }),
  );
  const ask = (e: SubmitEvent) => {
    e.preventDefault();
    // while Claude answers, the next message can be typed but not sent
    if (!question.trim() || talk?.busy) return;
    chatSend(question);
    question = '';
    [tab, music, list] = ['claude', false, null];
  };

  const onkeydown = (e: KeyboardEvent) => {
    if (e.key === 'Escape') {
      if (tab === 'home' && music) music = false;
      else hideSheet();
      return;
    }
    const act = e.ctrlKey ? { ArrowRight: mediaNext, ArrowLeft: mediaPrevious }[e.key] : e.key === ' ' ? mediaToggle : undefined;
    // a field with text in it, a note and a tick box keep their keys
    const t = e.target;
    const typing =
      t instanceof HTMLTextAreaElement || (t instanceof HTMLInputElement && (t.type === 'checkbox' || t.value !== ''));
    if (!act || typing) return;
    // Space would also press the button clicked last; Enter still does
    e.preventDefault();
    if (!e.repeat) act();
  };
  // the window is larger than the panel; a click on the empty part closes it like a click outside
  const onbackdrop = (e: MouseEvent) => e.target === e.currentTarget && hideSheet();
</script>

<svelte:window {onkeydown} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="backdrop" onclick={onbackdrop}>
  <div class="sheet">
    <div class="head">
      <div class="tabs" role="tablist">
        {#each TABS as [id, name]}
          <button role="tab" aria-selected={tab === id ? 'true' : 'false'} class={{ sel: tab === id }} onclick={() => ([tab, list] = [id, null])}>
            {name}
          </button>
        {/each}
      </div>
      <span class="label">{DEFAULT_INK.toUpperCase()} INK</span>
    </div>

    <div class="grid" role="tabpanel">
      {#if tab === 'home' && music}
        <Music onback={() => (music = false)} />
      {:else if tab === 'home'}
        <ClockTile />
        <PlaceholderTile title="Weather" />
        <CalendarTile />
        <NowPlayingTile onopen={() => ([music, list] = [true, null])} />
        <SystemTile />
        <TogglesTile bind:list />
      {:else if tab === 'phone'}
        <PhoneTab />
      {:else if tab === 'notes'}
        <TodoTile />
        <NoteTile />
        <ClipboardTile />
      {:else}
        <ClaudeTile {talk} />
      {/if}
    </div>

    <form class="tile ask" onsubmit={ask}>
      <span class="dots star" aria-hidden="true">✳</span>
      <input aria-label="Ask Claude" placeholder="Ask Claude…" autocomplete="off" bind:value={question} />
      <button type="button" class="seek" aria-label="Search (Alt + Space)" onclick={toggleSeek}>ALT + SPACE · SEEK</button>
    </form>
  </div>
</div>

<style>
  .backdrop {
    height: 100vh;
  }
  .sheet {
    box-sizing: border-box;
    padding: 16px;
    background: var(--ink-panel);
    border: 1px solid var(--ink-border);
    border-radius: 36px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .tabs {
    display: flex;
    gap: 4px;
    padding: 4px;
    background: var(--ink-card);
    border-radius: 24px;
  }
  .tabs button {
    height: 40px;
    padding: 0 20px;
    border: none;
    border-radius: 20px;
    background: transparent;
    color: var(--ink-sub);
    font: 500 13px 'Inter', sans-serif;
    cursor: pointer;
  }
  .tabs button.sel {
    background: var(--ink-text);
    color: var(--ink-card);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 12px;
  }
  .ask {
    padding: 8px 8px 8px 22px;
    display: flex;
    align-items: center;
    gap: 14px;
  }
  .ask:has(input:focus-visible) {
    outline: 1px solid var(--ink-border);
  }
  .star {
    font-weight: 900;
    font-size: 20px;
    color: var(--ink-accent);
  }
  .ask input {
    flex: 1;
    height: 48px;
    background: none;
    border: none;
    color: var(--ink-text);
    font: 15px 'Inter', sans-serif;
    outline: none;
  }
  .seek {
    border: none;
    cursor: pointer;
    height: 44px;
    padding: 0 16px;
    border-radius: 22px;
    background: var(--ink-chip);
    color: var(--ink-sub);
    display: flex;
    align-items: center;
    font-family: 'Space Mono', monospace;
    font-size: 11px;
  }
</style>

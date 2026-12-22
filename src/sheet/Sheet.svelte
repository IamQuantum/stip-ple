<script lang="ts">
  import { chat, chatSend, hideSheet, mediaNext, mediaPrevious, mediaToggle, onChat, toggleSeek, update, updateOpen, type ChatState, type Listed, type TabId } from '../lib/ipc';
  import InkPicker from './InkPicker.svelte';
  import Settings from './Settings.svelte';
  import { prefs } from '../lib/settings.svelte';
  import { whileVisible } from '../lib/visible';
  import ClaudeTile from '../tiles/ClaudeTile.svelte';
  import ClipboardTile from '../tiles/ClipboardTile.svelte';
  import ClockTile from '../tiles/ClockTile.svelte';
  import CalendarTile from '../tiles/CalendarTile.svelte';
  import Music from '../music/Music.svelte';
  import NoteTile from '../tiles/NoteTile.svelte';
  import NowPlayingTile from '../tiles/NowPlayingTile.svelte';
  import PhoneTab from '../tiles/PhoneTab.svelte';
  import SystemTile from '../tiles/SystemTile.svelte';
  import TodoTile from '../tiles/TodoTile.svelte';
  import TogglesTile from '../tiles/TogglesTile.svelte';
  import WeatherTile from '../tiles/WeatherTile.svelte';

  const TABS: [TabId, string][] = [
    ['home', 'Home'],
    ['phone', 'Phone'],
    ['notes', 'Notes'],
    ['claude', 'Claude'],
  ];

  const KEYS = { 'alt-space': 'Alt + Space', 'ctrl-space': 'Ctrl + Space', off: '' };
  const shown = $derived(TABS.filter(([id]) => id === 'home' || { phone: prefs.tabPhone, notes: prefs.tabNotes, claude: prefs.tabClaude }[id]));

  let tab = $state<TabId>('home');
  $effect(() => {
    if (!shown.some(([id]) => id === tab)) tab = 'home';
  });
  // the settings page stands in for the tiles until Back, Esc or a tab
  let settings = $state(false);
  // the music view stands in for the Home tiles until Back or Esc
  let music = $state(false);
  /** The Wi-Fi or Bluetooth list on Home; the bar's network icon opens it too. */
  let { list = $bindable(null) }: { list?: Listed | null } = $props();
  $effect(() => {
    if (list) [tab, music, settings] = ['home', false, false];
  });

  let talk = $state<ChatState | null>(null);
  let question = $state('');
  let newer = $state<string | null>(null);
  $effect(() => {
    const off = onChat((s) => (talk = s));
    return () => off.then((f) => f());
  });
  $effect(() =>
    whileVisible(() => {
      chat().then((s) => {
        talk = s;
        // a question that came while the Sheet was closed
        if (s?.asks.length) [tab, music, list, settings] = ['claude', false, null, false];
      });
      return () => {};
    }),
  );
  $effect(() =>
    whileVisible(() => {
      void prefs.updates; // turned off: the button goes
      update().then((v) => (newer = v));
      return () => {};
    }),
  );
  const ask = (e: SubmitEvent) => {
    e.preventDefault();
    // while Claude answers, the next message can be typed but not sent
    if (!question.trim() || talk?.busy) return;
    chatSend(question);
    question = '';
    [tab, music, list, settings] = ['claude', false, null, false];
  };

  const onkeydown = (e: KeyboardEvent) => {
    if (e.key === 'Escape') {
      if (settings) settings = false;
      else if (tab === 'home' && music) music = false;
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
        {#each shown as [id, name]}
          <button role="tab" aria-selected={tab === id && !settings} class={{ sel: tab === id && !settings }} onclick={() => ([tab, music, list, settings] = [id, false, null, false])}>
            {name}
          </button>
        {/each}
      </div>
      {#if newer}<button class="newer" title="Open the download page" onclick={updateOpen}>{newer} IS OUT</button>{/if}
      <button class="gear" aria-label="Settings" aria-pressed={settings} title="Settings" onclick={() => ((settings = !settings), (list = null))}>
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
          <path d="M4 7h9M19 7h1M4 17h1M11 17h9" /><circle cx="16" cy="7" r="2.5" /><circle cx="8" cy="17" r="2.5" />
        </svg>
      </button>
      <InkPicker />
    </div>

    <div class="grid" role="tabpanel">
      {#if settings}
        <Settings onback={() => (settings = false)} />
      {:else if tab === 'home' && music}
        <Music onback={() => (music = false)} />
      {:else if tab === 'home'}
        <ClockTile />
        <WeatherTile />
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

    {#if prefs.tabClaude}
    <form class="tile ask" onsubmit={ask}>
      <span class="dots star" aria-hidden="true">✳</span>
      <input aria-label="Ask Claude" placeholder="Ask Claude…" autocomplete="off" bind:value={question} />
      <button type="button" class="seek" aria-label={`Search${KEYS[prefs.shortcut] && ` (${KEYS[prefs.shortcut]})`}`} onclick={toggleSeek}>
        {KEYS[prefs.shortcut] && `${KEYS[prefs.shortcut].toUpperCase()} · `}SEEK
      </button>
    </form>
    {/if}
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
    flex-wrap: wrap;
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
  .newer {
    height: 32px;
    margin-left: auto;
    padding: 0 14px;
    border: 1px solid var(--ink-accent);
    border-radius: 16px;
    background: none;
    color: var(--ink-text);
    font: 11px 'Space Mono', monospace;
    cursor: pointer;
  }
  .newer + .gear {
    margin-left: 8px;
  }
  .newer:focus-visible {
    outline: 2px solid var(--ink-accent);
  }
  .gear {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    margin-left: auto;
    padding: 0;
    border: none;
    border-radius: 20px;
    background: none;
    color: var(--ink-quiet);
    cursor: pointer;
  }
  .gear:hover,
  .gear[aria-pressed='true'] {
    background: var(--ink-card);
    color: var(--ink-text);
  }
  .gear:focus-visible {
    outline: 2px solid var(--ink-accent);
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

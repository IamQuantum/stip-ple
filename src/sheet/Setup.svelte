<script lang="ts">
  import { ink, inkSet } from '../lib/ipc';
  import { DEFAULT_INK, inkName } from '../lib/inks';
  import { prefs, save } from '../lib/settings.svelte';
  import InkRow from './InkRow.svelte';

  /** Three steps on a new install. Every choice counts at once, so leaving early loses nothing. */
  let { ondone }: { ondone: () => void } = $props();

  let step = $state(0);
  let name = $state<string>(DEFAULT_INK);
  let message = $state('');
  ink().then(
    (n) => (name = inkName(n)),
    () => {},
  );

  const TITLES = ['PICK YOUR INK', 'PICK YOUR TABS', 'PICK YOUR ASSISTANT'];
  const TABS = [
    ['tabPhone', 'Phone', "Your Android phone's battery, notifications and files. Needs the free KDE Connect app on the phone and this PC."],
    ['tabNotes', 'Notes', 'To-dos, a quick note and what you copied last.'],
  ] as const;
  const ASSISTANTS = [
    ['claude', 'Claude', 'Needs Claude Code on this PC, signed in to your Claude account.'],
    ['chatgpt', 'ChatGPT', "Needs OpenAI's Codex on this PC, signed in to your ChatGPT account."],
    ['none', 'None', 'You can add one later in the settings.'],
  ] as const;
  const assistant = $derived(prefs.tabClaude ? prefs.agent : 'none');

  const keep = (change: Parameters<typeof save>[0]) => {
    message = '';
    save(change).catch((e) => (message = String(e)));
  };
  let title = $state<HTMLElement>();
  const go = (to: number) => {
    if (to === TITLES.length) return ondone();
    step = to;
    title?.focus(); // read out, and next for the keyboard
  };
</script>

<section class="tile" aria-label="Setup">
  <div class="top">
    <h2 class="label" tabindex="-1" bind:this={title}>{TITLES[step]}</h2>
    <span class="label">{step + 1} OF {TITLES.length}</span>
  </div>

  {#if step === 0}
    <p>These are the colours of the bar and everything in it. You can make your own later.</p>
    <div class="inks" role="radiogroup" aria-label="Ink">
      <InkRow
        {name}
        group="setup-ink"
        onpick={(n) => {
          name = n;
          inkSet(n);
        }}
      />
    </div>
  {:else if step === 1}
    <p>Home is always there. Which others do you want?</p>
    <div class="cards">
      {#each TABS as [key, called, about]}
        <label class="card">
          <input type="checkbox" checked={prefs[key]} onchange={() => keep(() => ({ [key]: !prefs[key] }))} />
          <span><strong>{called}</strong>{about}</span>
        </label>
      {/each}
    </div>
  {:else}
    <p>It answers in its own tab, and asks you before it changes anything.</p>
    <div class="cards" role="radiogroup" aria-label="Assistant">
      {#each ASSISTANTS as [id, called, about]}
        <label class="card">
          <input
            type="radio"
            name="setup-assistant"
            checked={assistant === id}
            onchange={() => keep(() => (id === 'none' ? { tabClaude: false } : { tabClaude: true, agent: id }))}
          />
          <span><strong>{called}</strong>{about}</span>
        </label>
      {/each}
    </div>
  {/if}

  <div class="row">
    <p class="told" role="status">{message}</p>
    {#if step > 0}<button onclick={() => go(step - 1)}>Back</button>{:else}<button onclick={ondone}>Skip</button>{/if}
    <button class="yes" onclick={() => go(step + 1)}>{step === TITLES.length - 1 ? 'Done' : 'Next'}</button>
  </div>
</section>

<style>
  section {
    grid-column: 1 / -1;
    min-height: 330px;
    padding: 24px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .top,
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .top {
    justify-content: space-between;
  }
  h2 {
    margin: 0;
    font-weight: 400;
    outline: none;
  }
  p {
    margin: 0;
    font-size: 14px;
    color: var(--ink-sub);
  }
  .inks {
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: minmax(96px, 1fr);
    gap: 12px;
    padding-bottom: 4px;
    overflow: auto hidden;
    scrollbar-width: thin;
    scrollbar-color: var(--ink-off) transparent;
  }
  .cards {
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: minmax(0, 1fr);
    gap: 12px;
  }
  .card {
    padding: 18px;
    display: flex;
    gap: 12px;
    border: 1px solid var(--ink-border);
    border-radius: 20px;
    font-size: 13px;
    line-height: 1.45;
    color: var(--ink-sub);
    cursor: pointer;
  }
  .card:has(:checked) {
    border-color: var(--ink-text);
  }
  .card:has(:focus-visible) {
    outline: 2px solid var(--ink-accent);
  }
  .card span {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  strong {
    font-weight: 500;
    font-size: 15px;
    color: var(--ink-text);
  }
  input {
    flex-shrink: 0;
    margin: 3px 0 0;
    accent-color: var(--ink-accent);
    outline: none;
  }
  .row {
    margin-top: auto;
  }
  .row p {
    flex: 1;
  }
  button {
    height: 40px;
    padding: 0 22px;
    border: 1px solid var(--ink-border);
    border-radius: 20px;
    background: none;
    color: var(--ink-text);
    font: 13px 'Inter', sans-serif;
    cursor: pointer;
  }
  .yes {
    border: none;
    background: var(--ink-text);
    color: var(--ink-card);
  }
  button:focus-visible {
    outline: 2px solid var(--ink-accent);
  }
</style>

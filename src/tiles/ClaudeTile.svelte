<script lang="ts">
  import { chatAnswer, chatNew, chatSignIn, chatStop, needsSignIn, type ChatState } from '../lib/ipc';
  import { agentName } from '../lib/settings.svelte';

  let { talk }: { talk: ChatState | null } = $props();

  /** Characters that can't be seen, or that reorder the text, are written out. */
  const plain = (s: string) =>
    s.replace(/\r\n/g, '\n').replace(/[^\S \n\t]|[\p{Cc}\p{Cf}]/gu, (c) => (c === '\n' || c === '\t' ? c : `\\u{${c.codePointAt(0)!.toString(16)}}`));

  const ask = $derived(talk?.asks[0]);
  const id = $derived(ask?.id);
  const detail = $derived(plain(ask?.detail ?? ''));
  const lines = $derived(detail.split('\n').length);

  // a click meant for what was there before must not answer a question nobody has read
  let ready = $state(false);
  $effect(() => {
    ready = false;
    if (!id) return;
    const timer = setTimeout(() => (ready = true), 600);
    return () => clearTimeout(timer);
  });
  const answer = (allow: boolean) => {
    if (!id || !ready) return;
    ready = false;
    chatAnswer(id, allow);
  };

  let log = $state<HTMLElement>();
  let atEnd = true;
  $effect(() => {
    void talk;
    if (log && atEnd) log.scrollTop = log.scrollHeight;
  });
  const onscroll = () => (atEnd = !log || log.scrollHeight - log.scrollTop - log.clientHeight < 40);
</script>

<section class="tile claude" aria-label={agentName()}>
  <div class="head">
    <span class="label">{agentName().toUpperCase()}</span>
    {#if talk?.turns.length || talk?.earlier}<button class="new" onclick={chatNew}>NEW CHAT</button>{/if}
  </div>

  <div class="log" role="log" bind:this={log} {onscroll}>
    {#each talk?.turns ?? [] as turn}
      {#if turn.mine}
        <div class="mine">{turn.text}</div>
      {:else}
        <div class="theirs">
          <span class="dots star" aria-hidden="true">✳</span>
          <div class="text">{turn.text}</div>
        </div>
      {/if}
    {:else}
      <p class="quiet">
        {talk?.earlier ? 'Your next message goes on with your last chat.' : `Ask below. ${agentName()} asks you before it changes anything.`}
      </p>
    {/each}
    {#if talk?.busy && !ask}<p class="quiet">Thinking…</p>{/if}
  </div>

  {#if ask}
    <div class="ask" role="group" aria-label={`${agentName()} asks`}>
      <span class="label" role="status">{ask.title.toUpperCase()}{lines > 1 ? ` · ${lines} LINES` : ''}</span>
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <pre tabindex="0" aria-label="What it would do">{detail}</pre>
      <div class="row">
        <button class="yes" disabled={!ready} onclick={() => answer(true)}>Allow</button>
        <button disabled={!ready} onclick={() => answer(false)}>Don't allow</button>
        <button class="stop" onclick={chatStop}>Stop</button>
      </div>
    </div>
  {:else if talk?.busy}
    <div class="row"><button class="stop" onclick={chatStop}>Stop</button></div>
  {:else if talk?.problem}
    <div class="row">
      <p class="problem told" role="alert">{talk.problem}</p>
      {#if needsSignIn(talk.problem)}<button onclick={() => chatSignIn().catch(() => {})}>Sign in</button>{/if}
    </div>
  {/if}
</section>

<style>
  .claude {
    box-sizing: border-box;
    padding: 20px 24px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .head,
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .head {
    justify-content: space-between;
    min-height: 32px;
  }
  .log {
    flex: 1;
    contain: size;
    min-height: 60px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--ink-off) transparent;
    user-select: text;
  }
  .mine,
  .text,
  pre {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .mine {
    align-self: flex-end;
    max-width: 60%;
    padding: 12px 16px;
    border-radius: 20px 20px 6px 20px;
    background: var(--ink-text);
    color: var(--ink-card);
    font-size: 14px;
  }
  .theirs {
    display: flex;
    gap: 12px;
    max-width: 75%;
  }
  .star {
    font-weight: 900;
    font-size: 20px;
    color: var(--ink-accent);
  }
  .text {
    min-width: 0;
    font-size: 14px;
    line-height: 1.6;
  }
  .quiet,
  .problem {
    margin: 0;
    font-size: 13px;
    color: var(--ink-quiet);
  }
  .problem {
    flex: 1;
    color: var(--ink-text);
  }
  .ask {
    padding: 14px 16px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    border: 1px solid var(--ink-accent);
    border-radius: 20px;
  }
  pre {
    margin: 0;
    max-height: 150px;
    overflow-y: auto;
    scrollbar-color: var(--ink-quiet) transparent;
    font: 12px/1.5 'Space Mono', monospace;
    color: var(--ink-text);
    user-select: text;
  }
  button {
    height: 36px;
    padding: 0 18px;
    border: 1px solid var(--ink-border);
    border-radius: 18px;
    background: none;
    color: var(--ink-text);
    font: 500 13px 'Inter', sans-serif;
    cursor: pointer;
  }
  button:disabled {
    opacity: 0.4;
    cursor: default;
  }
  button:focus-visible,
  pre:focus-visible {
    outline: 2px solid var(--ink-accent);
  }
  .yes {
    border: none;
    background: var(--ink-text);
    color: var(--ink-card);
  }
  .stop {
    margin-left: auto;
  }
  .new {
    height: 32px;
    padding: 0 14px;
    font: 11px 'Space Mono', monospace;
    color: var(--ink-sub);
  }
</style>

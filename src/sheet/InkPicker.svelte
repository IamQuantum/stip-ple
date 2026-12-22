<script lang="ts">
  import { tick } from 'svelte';
  import { ink, inkSet, onInk } from '../lib/ipc';
  import { DEFAULT_INK, inkName, inkTitle as title, OWN } from '../lib/inks';
  import { whileVisible } from '../lib/visible';
  import InkRow from './InkRow.svelte';

  /** Opens the editor for an own theme, or '' for a new one. */
  let { onedit }: { onedit: (name: string) => void } = $props();


  let name = $state(DEFAULT_INK as string);
  let open = $state(false);
  let row: HTMLElement;
  let button: HTMLElement;

  ink().then(
    (n) => (name = inkName(n)),
    () => {},
  );
  $effect(() => {
    // the editor changes it too
    const off = onInk((n) => (name = inkName(n)));
    return () => void off.then((f) => f());
  });
  $effect(() => whileVisible(() => () => (open = false)));

  async function toggle() {
    open = !open;
    await tick();
    if (open) row.querySelector<HTMLElement>(':checked')?.focus({ preventScroll: true });
  }
  function onkeydown(e: KeyboardEvent) {
    if (e.key !== 'Escape' || !open) return;
    e.stopPropagation(); // the Sheet stays
    open = false;
    button.focus();
  }
  const edit = (n: string) => {
    open = false;
    onedit(n);
  };
  const pick = (n: string) => {
    name = n;
    inkSet(n);
  };
</script>

<button class="label" aria-expanded={open} bind:this={button} onclick={toggle} {onkeydown}>{title(name).toUpperCase()} INK</button>
<!-- a second line of the Sheet's head, closed to no height -->
<div class={['drawer', { open }]} inert={!open}>
<div class="inner">
  <!-- svelte-ignore a11y_interactive_supports_focus -->
  <div class="row" role="radiogroup" aria-label="Ink" bind:this={row} {onkeydown}>
    <InkRow {name} group="ink" onpick={pick} />
  </div>
  <div class="own">
    <button onclick={() => edit('')}>New theme</button>
    {#if name.startsWith(OWN)}<button onclick={() => edit(title(name))}>Change it</button>{/if}
  </div>
</div>
</div>

<style>
  .inner {
    min-height: 0;
    overflow: hidden;
    display: flex;
    gap: 12px;
  }
  .own {
    padding-top: 16px;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 4px;
  }
  .own button {
    height: 32px;
    font: 12px 'Inter', sans-serif;
    color: var(--ink-text);
    white-space: nowrap;
  }
  .label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  button {
    height: 40px;
    padding: 0 14px;
    border: none;
    border-radius: 20px;
    background: none;
    cursor: pointer;
  }
  button:hover,
  button[aria-expanded='true'] {
    background: var(--ink-card);
  }
  button:focus-visible {
    outline: 2px solid var(--ink-accent);
  }
  .drawer {
    flex-basis: 100%;
    display: grid;
    grid-template-rows: 0fr;
    /* always animated, like the Dot */
    transition: grid-template-rows 380ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .drawer.open {
    grid-template-rows: 1fr;
  }
  .row {
    flex: 1;
    min-width: 0;
    padding-bottom: 4px;
    overflow: auto hidden;
    scrollbar-width: thin;
    scrollbar-color: var(--ink-off) transparent;
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: minmax(96px, 1fr);
    gap: 12px;
  }
</style>

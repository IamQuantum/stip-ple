<script lang="ts">
  import { tick } from 'svelte';
  import { ink, inkSet } from '../lib/ipc';
  import { DEFAULT_INK, inkName, INKS, type InkName } from '../lib/inks';
  import { whileVisible } from '../lib/visible';

  const ALL = Object.entries(INKS) as [InkName, (typeof INKS)[InkName]][];

  let name = $state<InkName>(DEFAULT_INK);
  let open = $state(false);
  let row: HTMLElement;
  let button: HTMLElement;

  ink().then(
    (n) => (name = inkName(n)),
    () => {},
  );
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
  const pick = (n: InkName) => {
    name = n;
    inkSet(n);
  };
</script>

<button class="label" aria-expanded={open} bind:this={button} onclick={toggle} {onkeydown}>{name.toUpperCase()} INK</button>
<!-- a second line of the Sheet's head, closed to no height -->
<div class={['drawer', { open }]} inert={!open}>
  <!-- svelte-ignore a11y_interactive_supports_focus -->
  <div class="row" role="radiogroup" aria-label="Ink" bind:this={row} {onkeydown}>
    {#each ALL as [id, c] (id)}
      <label>
        <input type="radio" name="ink" value={id} checked={id === name} aria-label={id[0].toUpperCase() + id.slice(1)} onchange={() => pick(id)} />
        <span class="mini" aria-hidden="true" style:background={c.panel} style:border-color={c.border}>
          <span style:background={c.card}><i style:background={c.text}></i><i style:background={c.text}></i><i style:background={c.off}></i></span>
          <span style:background={c.card}><i style:background={c.accent}></i></span>
        </span>
        <span class="name" aria-hidden="true">{id.toUpperCase()}</span>
      </label>
    {/each}
  </div>
</div>

<style>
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
    min-height: 0;
    overflow: hidden;
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: 12px;
  }
  label {
    position: relative;
    padding: 16px 4px 2px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    cursor: pointer;
  }
  input {
    position: absolute;
    opacity: 0;
    pointer-events: none;
  }
  .mini {
    box-sizing: border-box;
    width: 100%;
    height: 54px;
    padding: 6px;
    display: grid;
    grid-template-columns: 1.6fr 1fr;
    gap: 5px;
    border: 1px solid;
    border-radius: 16px;
    transition: transform 200ms ease;
  }
  .mini span {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
    border-radius: 10px;
  }
  i {
    width: 7px;
    height: 7px;
    border-radius: 50%;
  }
  label:hover .mini {
    transform: translateY(-2px);
  }
  :checked + .mini {
    outline: 2px solid var(--ink-text);
    outline-offset: 2px;
  }
  :focus-visible + .mini {
    outline: 2px solid var(--ink-accent);
    outline-offset: 2px;
  }
  .name {
    font: 10px 'Space Mono', monospace;
    letter-spacing: 1px;
    color: var(--ink-quiet);
  }
  :checked ~ .name {
    color: var(--ink-text);
  }
</style>

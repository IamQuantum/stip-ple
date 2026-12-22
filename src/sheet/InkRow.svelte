<script lang="ts">
  import { INKS, inkTitle, OWN, type Ink } from '../lib/inks';
  import { prefs } from '../lib/settings.svelte';

  /** The Inks as radio buttons; `group` keeps two rows on one page apart. */
  let { name, group, onpick }: { name: string; group: string; onpick: (name: string) => void } = $props();

  const all = $derived([...Object.entries(INKS), ...prefs.inks.map((t): [string, Ink] => [OWN + t.name, t])]);
</script>

{#each all as [id, c] (id)}
  <label>
    <input type="radio" name={group} value={id} checked={id === name} aria-label={inkTitle(id)} onchange={() => onpick(id)} />
    <span class="mini" aria-hidden="true" style:background={c.panel} style:border-color={c.border}>
      <span style:background={c.card}><i style:background={c.text}></i><i style:background={c.text}></i><i style:background={c.off}></i></span>
      <span style:background={c.card}><i style:background={c.accent}></i></span>
    </span>
    <span class="name" aria-hidden="true">{inkTitle(id).toUpperCase()}</span>
  </label>
{/each}

<style>
  label {
    position: relative;
    padding: 12px 4px 2px;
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
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font: 10px 'Space Mono', monospace;
    letter-spacing: 1px;
    color: var(--ink-quiet);
  }
  :checked ~ .name {
    color: var(--ink-text);
  }
</style>

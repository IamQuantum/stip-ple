<script lang="ts">
  import { tick } from 'svelte';
  import { weather, weatherPlaces, weatherSet, type Place, type Weather } from '../lib/ipc';
  import { whileVisible } from '../lib/visible';

  let now = $state<Weather | null>(null);
  let choosing = $state(false);
  let city = $state('');
  let found = $state<Place[]>([]);
  let message = $state('');
  let field = $state<HTMLElement>();

  const load = () =>
    weather().then(
      (w) => ([now, choosing, message] = [w ?? null, !w, '']),
      (e) => (message = String(e)),
    );
  $effect(() =>
    whileVisible(() => {
      load();
      return () => ([found, city] = [[], '']);
    }),
  );

  async function look(e: SubmitEvent) {
    e.preventDefault();
    if (!city.trim()) return;
    message = '';
    try {
      found = await weatherPlaces(city);
      if (!found.length) message = 'No place found';
    } catch (e) {
      message = String(e);
    }
  }
  async function pick(p: Place) {
    [found, city] = [[], ''];
    await weatherSet(p);
    load();
  }
  const keep = () => ([choosing, found, city, message] = [false, [], '', '']);
  /** Esc leaves the city as it was, and the Sheet open. */
  const onkeydown = (e: KeyboardEvent) => {
    if (e.key !== 'Escape' || !now) return;
    e.stopPropagation();
    keep();
  };
  async function change() {
    choosing = true;
    await tick();
    field?.focus();
  }
</script>

<section class="tile weather" aria-label="Weather">
  {#if now && !choosing}
    <button class="label place" title="Change the city" aria-label={`Change the city, now ${now.place}`} onclick={change}>
      <span class="city">{now.place.toUpperCase()}</span>
      <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M4 20l1-4L16 5l3 3L8 19zM14 7l3 3" />
      </svg>
    </button>
    <span class="dots now">{now.now}°</span>
    <span class="sky">{now.sky}</span>
    <span class="mono">H {now.high}° · L {now.low}°</span>
    {#if now.old}<span class="mono">AS OF {now.at}</span>{/if}
  {:else}
    {#if now}
      <button class="label place" onclick={keep}><span class="city">KEEP {now.place.toUpperCase()}</span></button>
    {:else}
      <span class="label">WEATHER</span>
    {/if}
    {#if choosing}
      <form onsubmit={look}>
        <input aria-label="Your city" placeholder="Your city" autocomplete="off" spellcheck="false" bind:this={field} bind:value={city} {onkeydown} />
      </form>
    {/if}
    {#if found.length}
      <ul>
        {#each found as p}
          <li><button onclick={() => pick(p)} title={`${p.name}, ${p.region}`}>{p.name} <span>{p.region}</span></button></li>
        {/each}
      </ul>
    {/if}
  {/if}
  <p class="told" role="status">{message}</p>
</section>

<style>
  .weather {
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    position: relative;
  }
  .place {
    align-self: flex-start;
    max-width: 100%;
    margin: -6px -8px;
    padding: 6px 8px;
    border: none;
    border-radius: 12px;
    background: none;
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
  }
  .place svg {
    flex-shrink: 0;
  }
  .city {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .place:hover {
    background: var(--ink-chip);
  }
  .now {
    margin-top: 10px;
    font-weight: 900;
    font-size: 56px;
    line-height: 1;
  }
  :global(.low) .now {
    margin-top: 0;
    font-size: 40px;
  }
  .sky {
    font-size: 14px;
  }
  .mono {
    font: 11px 'Space Mono', monospace;
    color: var(--ink-quiet);
  }
  input {
    box-sizing: border-box;
    width: 100%;
    height: 36px;
    margin-top: 6px;
    padding: 0 14px;
    border: 1px dashed var(--ink-border);
    border-radius: 18px;
    background: none;
    color: var(--ink-text);
    font: 13px 'Inter', sans-serif;
  }
  input:focus-visible,
  button:focus-visible {
    outline: 2px solid var(--ink-accent);
  }
  /* over the rest of the tile, so the list doesn't stretch the row */
  ul {
    position: absolute;
    inset: 88px 12px 12px;
    margin: 0;
    padding: 0;
    list-style: none;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--ink-off) transparent;
  }
  li button {
    width: 100%;
    min-height: 32px;
    padding: 4px 8px;
    border: none;
    border-radius: 10px;
    background: none;
    font: 12px 'Inter', sans-serif;
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    cursor: pointer;
  }
  li button:hover {
    background: var(--ink-chip);
  }
  li span {
    color: var(--ink-quiet);
  }
  p {
    margin: 0;
    font-size: 12px;
  }
</style>

<script lang="ts">
  import { everyMinute } from '../lib/clock';
  import { monthGrid } from '../lib/calendar';

  const WEEK = ['M', 'T', 'W', 'T', 'F', 'S', 'S'];

  let now = $state(new Date());
  $effect(() => everyMinute((d) => (now = d)));

  const month = $derived(now.toLocaleDateString('en-GB', { month: 'long' }).toUpperCase());
  const cells = $derived(monthGrid(now.getFullYear(), now.getMonth()));
  const today = $derived(now.getDate());
</script>

<section class="tile calendar">
  <span class="label">{month}</span>
  <div class="grid">
    {#each WEEK as w}<span class="wk">{w}</span>{/each}
    {#each cells as c}
      {#if c === today}
        <span class="day today" aria-current="date">{c}</span>
      {:else}
        <span class="day">{c ?? ''}</span>
      {/if}
    {/each}
  </div>
</section>

<style>
  .calendar {
    padding: 18px 18px 14px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .grid {
    flex: 1;
    grid-auto-rows: minmax(20px, 1fr);
    align-items: center;
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    row-gap: 2px;
    text-align: center;
    font-family: 'Space Mono', monospace;
    font-size: 10.5px;
  }
  .wk {
    color: var(--ink-quiet);
    height: 18px;
    line-height: 18px;
  }
  .day {
    height: 20px;
    line-height: 20px;
    border-radius: 10px;
  }
  .today {
    background: var(--ink-accent);
    color: var(--ink-on-accent);
    font-weight: 700;
  }
</style>

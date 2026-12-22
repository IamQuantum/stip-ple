<script lang="ts">
  import { everyMinute, formatTime } from '../lib/clock';
  import { dotRow } from '../lib/dots';
  import { whileVisible } from '../lib/visible';

  let now = $state(new Date());
  let seconds = $state(new Date().getSeconds());

  $effect(() => everyMinute((d) => (now = d)));

  // The seconds row ticks only while the Sheet is on screen; a hidden Sheet costs nothing.
  $effect(() =>
    whileVisible(() => {
      seconds = new Date().getSeconds();
      const timer = setInterval(() => (seconds = new Date().getSeconds()), 1000);
      return () => clearInterval(timer);
    }),
  );

  const day = $derived(now.toLocaleDateString('en-GB', { weekday: 'long' }).toUpperCase());
  const row = $derived(dotRow(30, Math.floor(seconds / 2) + 1, true));
</script>

<section class="tile clock" data-testid="clock-tile">
  <span class="label">{day}</span>
  <span class="dots time">{formatTime(now)}</span>
  <div class="secs" aria-hidden="true">
    {#each row as d}<span class="d {d}"></span>{/each}
  </div>
</section>

<style>
  .clock {
    /* the digits follow the size of the tile */
    container-type: size;
    padding: 22px 26px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .time {
    font-weight: 900;
    font-size: min(23.3cqi, calc((100cqb - 42px) / 0.9));
    line-height: 0.9;
  }
  .secs {
    display: flex;
    gap: min(4px, 1cqi);
    max-width: 296px;
    margin-top: 8px;
  }
  .d {
    flex: 0 1 6px;
    aspect-ratio: 1;
    border-radius: 50%;
    background: var(--ink-off);
  }
  .d.on {
    background: var(--ink-text);
  }
  .d.hot {
    background: var(--ink-accent);
  }
</style>

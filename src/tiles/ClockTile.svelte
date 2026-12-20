<script lang="ts">
  import { everyMinute, formatTime } from '../lib/clock';
  import { dotRow } from '../lib/dots';

  let now = $state(new Date());
  let seconds = $state(new Date().getSeconds());

  $effect(() => everyMinute((d) => (now = d)));

  // The seconds row ticks only while the Sheet is on screen; a hidden Sheet costs nothing.
  $effect(() => {
    let timer: ReturnType<typeof setInterval> | undefined;
    const sync = () => {
      clearInterval(timer);
      if (document.visibilityState !== 'visible') return;
      seconds = new Date().getSeconds();
      timer = setInterval(() => (seconds = new Date().getSeconds()), 1000);
    };
    sync();
    document.addEventListener('visibilitychange', sync);
    return () => {
      clearInterval(timer);
      document.removeEventListener('visibilitychange', sync);
    };
  });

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
    grid-column: span 2;
    padding: 22px 26px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .time {
    font-weight: 900;
    font-size: 104px;
    line-height: 0.9;
  }
  .secs {
    display: flex;
    gap: 4px;
    margin-top: 8px;
  }
  .d {
    width: 6px;
    height: 6px;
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

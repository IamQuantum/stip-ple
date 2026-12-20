<script lang="ts">
  import { everyMinute, formatTime } from '../lib/clock';
  import { toggleSheet } from '../lib/ipc';

  let time = $state(formatTime(new Date()));
  let hovering = $state(false);

  $effect(() => everyMinute((d) => (time = formatTime(d))));
</script>

<button
  class={["dot", { hovering }]}
  aria-label="Open the Sheet"
  onclick={toggleSheet}
  onmouseenter={() => (hovering = true)}
  onmouseleave={() => (hovering = false)}
>
  <span class="dots time">{time}</span>
</button>

<style>
  .dot {
    height: 40px;
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 0 16px;
    background: var(--ink-panel);
    border: 1px solid var(--ink-border);
    border-radius: 20px;
    white-space: nowrap;
    cursor: pointer;
    transition: padding 150ms ease-out;
  }
  /* hover only stretches the Dot; it never opens anything */
  .dot.hovering {
    padding: 0 24px;
  }
  .time {
    font-weight: 900;
    font-size: 20px;
  }
</style>

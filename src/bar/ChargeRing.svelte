<script lang="ts">
  import { dotRow, dotsForPercent } from '../lib/dots';

  const DOTS = 20;
  const FILL_MS = 600;

  let { level }: { level: number } = $props();

  const target = $derived(dotsForPercent(level, DOTS));
  // the ring fills one dot at a time, all twenty in 600 ms
  let lit = $state(0);
  $effect(() => {
    const goal = target;
    lit = 0;
    let timer: ReturnType<typeof setTimeout>;
    const step = () => {
      if (lit >= goal) return;
      lit++;
      timer = setTimeout(step, FILL_MS / DOTS);
    };
    timer = setTimeout(step, FILL_MS / DOTS);
    return () => clearTimeout(timer);
  });
</script>

<span class="ring" aria-hidden="true">
  {#each dotRow(DOTS, lit) as d, i}
    <span class="d {d}" style:transform="rotate({(i * 360) / DOTS}deg) translateY(-12px)"></span>
  {/each}
</span>

<style>
  .ring {
    position: relative;
    width: 30px;
    height: 30px;
    flex: none;
  }
  .d {
    position: absolute;
    left: 13.5px;
    top: 13.5px;
    width: 3px;
    height: 3px;
    border-radius: 50%;
    background: var(--ink-off);
  }
  .d.on {
    background: var(--ink-accent);
  }
</style>

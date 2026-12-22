<script lang="ts">
  import Dot from './Dot.svelte';
  import Startup from './Startup.svelte';
  import Status from './Status.svelte';
  import WindowIcons from './WindowIcons.svelte';
</script>

<div class="bar">
  <div class="left"><WindowIcons /></div>
  <Dot />
  <div class="right"><Status /></div>
</div>
<Startup />

<style>
  .bar {
    height: 100vh;
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    padding: 0 10px;
    box-sizing: border-box;
    background: var(--ink-panel);
    border-bottom: 1px solid var(--ink-border);
  }
  .left {
    min-width: 0;
    overflow: hidden;
  }
  .right {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    min-width: 0;
  }
</style>

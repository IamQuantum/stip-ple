<script lang="ts">
  import Dot from './Dot.svelte';
  import WindowDots from './WindowDots.svelte';
</script>

<div class="bar">
  <div class="left"><WindowDots /></div>
  <Dot />
  <div class="right"></div>
</div>

<style>
  .bar {
    height: 100vh;
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    padding: 0 12px;
    box-sizing: border-box;
  }
  .left {
    min-width: 0;
    overflow: hidden;
  }
</style>

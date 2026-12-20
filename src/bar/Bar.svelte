<script lang="ts">
  import Dot from './Dot.svelte';
</script>

<div class="bar">
  <div class="left"></div>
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
</style>

<script lang="ts">
  let { title, span = 1, tall = false }: { title: string; span?: number; tall?: boolean } = $props();
</script>

<section class={["tile placeholder", { tall }]} style:grid-column="span {span}" aria-label={title}>
  <span class="label">{title.toUpperCase()}</span>
  <div class="field" aria-hidden="true"></div>
</section>

<style>
  .placeholder {
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 160px;
  }
  .tall {
    min-height: 300px;
  }
  .field {
    flex: 1;
    border-radius: 16px;
    background-image: radial-gradient(var(--ink-off) 1.2px, transparent 1.4px);
    background-size: 10px 10px;
  }
</style>

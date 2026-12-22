<script lang="ts">
  let on = $state(true);
</script>

<!-- once per start: dots spread from the middle and clear again, the red one goes last, and only
     then the bar shows -->
{#if on}
  <div class="startup" aria-hidden="true" onanimationend={(e) => e.target === e.currentTarget && (on = false)}>
    <div class="dots"></div>
    <div class="last"></div>
  </div>
{/if}

<style>
  @property --reach {
    syntax: '<length>';
    inherits: false;
    initial-value: 0px;
  }
  @property --hole {
    syntax: '<length>';
    inherits: false;
    initial-value: 0px;
  }
  .startup {
    position: fixed;
    inset: 0;
    z-index: 1;
    pointer-events: none;
    background: var(--ink-panel);
    animation: reveal 160ms ease-out 740ms both;
  }
  .dots {
    position: absolute;
    inset: 0;
    background: radial-gradient(circle, var(--ink-text) 2.5px, transparent 3px) center / 11px 11px;
    mask-image: radial-gradient(circle at center, transparent calc(var(--hole) - 60px), #000 var(--hole), #000 calc(var(--reach) - 60px), transparent var(--reach));
    animation:
      spread 380ms ease-out both,
      clear 340ms ease-in 300ms both;
  }
  .last {
    position: absolute;
    top: 50%;
    left: 50%;
    width: 12px;
    height: 12px;
    margin: -6px;
    border-radius: 50%;
    background: var(--ink-accent);
    animation: leave 120ms ease-in 620ms both;
  }
  @keyframes spread {
    to {
      --reach: 60vw;
    }
  }
  @keyframes clear {
    to {
      --hole: 60vw;
    }
  }
  @keyframes leave {
    to {
      transform: scale(0);
    }
  }
  @keyframes reveal {
    to {
      opacity: 0;
    }
  }
</style>

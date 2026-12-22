<script lang="ts">
  import { tick } from 'svelte';
  import { onPanelMode, panelReady, type PanelMode } from '../lib/ipc';
  import Seek from '../seek/Seek.svelte';
  import Tray from '../tray/Tray.svelte';
  import Sheet from './Sheet.svelte';

  // one window serves all three: a second WebView would cost about 24 MB
  let mode = $state<PanelMode>('sheet');

  $effect(() => {
    const off = onPanelMode(async (m) => {
      mode = m;
      await tick();
      // the second frame starts once the first, with the new view, is drawn
      requestAnimationFrame(() => requestAnimationFrame(() => panelReady(m)));
    });
    return () => void off.then((f) => f());
  });
</script>

{#if mode === 'tray'}
  <Tray />
{:else if mode === 'seek'}
  <Seek />
{:else}
  <Sheet />
{/if}

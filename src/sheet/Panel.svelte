<script lang="ts">
  import { onPanelMode, type PanelMode } from '../lib/ipc';
  import Seek from '../seek/Seek.svelte';
  import Tray from '../tray/Tray.svelte';
  import Sheet from './Sheet.svelte';

  // one window serves all three: a second WebView would cost about 24 MB
  let mode = $state<PanelMode>('sheet');

  $effect(() => {
    const off = onPanelMode((m) => (mode = m));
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

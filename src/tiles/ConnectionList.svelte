<script lang="ts">
  import { connectionPanel, connections, onNetwork, wifiConnect, wifiScan, type Connection, type Listed } from '../lib/ipc';

  let { kind, on, onback }: { kind: Listed; on: boolean; onback: () => void } = $props();

  const wifi = $derived(kind === 'wifi');
  let list = $state<Connection[] | null>(null);
  let message = $state('');
  let joining = $state('');

  const load = () =>
    connections(kind).then(
      (l) => ((list = l), (message = '')),
      (e) => ((list = []), (message = e === 'location' ? 'Turn on location in Windows to see networks' : String(e))),
    );
  $effect(() => {
    if (!on) return;
    let open = true;
    load();
    if (!wifi) return;
    wifiScan().then(() => {
      if (open && !joining && !message) load();
    });
    const off = onNetwork(load);
    return () => {
      open = false;
      off.then((f) => f());
    };
  });

  async function pick(c: Connection) {
    if (c.connected || joining) return;
    if (!wifi || !c.known) return connectionPanel(kind);
    joining = c.name;
    try {
      await wifiConnect(c.name);
      await load();
    } catch (e) {
      message = String(e);
    }
    joining = '';
  }

  const empty = $derived(
    !on ? `${wifi ? 'Wi-Fi' : 'Bluetooth'} is off` : list === null ? 'Looking…' : list.length ? '' : wifi ? 'No networks in reach' : 'No paired devices',
  );
  const status = (c: Connection) => (joining === c.name ? 'Connecting…' : c.connected ? 'Connected' : c.known && wifi ? 'Saved' : '');
</script>

<div class="head">
  <button class="back" aria-label="Back" onclick={onback}>
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <path d="M15 6l-6 6 6 6" />
    </svg>
  </button>
  <span class="label">{wifi ? 'WI-FI' : 'BLUETOOTH'}</span>
</div>
<p class="note" role="status">{message || empty}</p>
{#if on && list?.length}
  <ul>
    {#each list as c (c.name)}
      <li>
        <button class={{ connected: c.connected }} disabled={joining !== '' && joining !== c.name} onclick={() => pick(c)}>
          <span class="led" aria-hidden="true"></span>
          <span class="name" title={c.name}>{c.name}</span>
          {#if status(c)}<span class="state">{status(c)}</span>{/if}
          {#if c.signal}
            <span class="bars" aria-hidden="true">{#each [1, 2, 3, 4] as n}<span class={{ lit: n <= (c.signal ?? 0) }}></span>{/each}</span>
          {/if}
        </button>
      </li>
    {/each}
  </ul>
{/if}
<button class="more" onclick={() => connectionPanel(kind)}>{wifi ? 'More in Windows' : 'Connect or add in Windows'}</button>

<style>
  .head {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .back {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    margin-left: -8px;
    padding: 0;
    border: none;
    border-radius: 16px;
    background: none;
    color: var(--ink-text);
    cursor: pointer;
  }
  .back:hover {
    background: var(--ink-chip);
  }
  .note {
    margin: 0;
    font-size: 12px;
    color: var(--ink-sub);
  }
  .note:empty {
    display: none;
  }
  ul {
    flex: 1;
    contain: size;
    min-height: 0;
    margin: 0;
    padding: 0;
    list-style: none;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--ink-off) transparent;
  }
  li button {
    width: 100%;
    min-height: 36px;
    padding: 0 4px 0 0;
    display: flex;
    align-items: center;
    gap: 8px;
    border: none;
    border-radius: 10px;
    background: none;
    color: var(--ink-text);
    font: 12px 'Inter', sans-serif;
    text-align: left;
    cursor: pointer;
  }
  li button:not(.connected):hover {
    background: var(--ink-chip);
  }
  li button:disabled {
    opacity: 0.4;
  }
  .connected {
    cursor: default;
  }
  .led {
    flex-shrink: 0;
    width: 6px;
    height: 6px;
    margin-left: 4px;
    border-radius: 50%;
    background: var(--ink-off);
  }
  .connected .led {
    background: var(--ink-accent);
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .state {
    font-size: 11px;
    color: var(--ink-quiet);
  }
  .bars {
    display: flex;
    gap: 2px;
  }
  .bars span {
    width: 4px;
    height: 4px;
    border-radius: 50%;
    background: var(--ink-off);
  }
  .bars .lit {
    background: var(--ink-text);
  }
  .more {
    flex-shrink: 0;
    height: 32px;
    margin-top: auto;
    border: 1px solid var(--ink-border);
    border-radius: 16px;
    background: none;
    color: var(--ink-text);
    font: 12px 'Inter', sans-serif;
    cursor: pointer;
  }
  button:focus-visible {
    outline: 2px solid var(--ink-accent);
    outline-offset: -2px;
  }
</style>

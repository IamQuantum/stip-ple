<script lang="ts">
  import { onPhone, phone, phoneGot, phoneRing, phoneScreenshot, phoneSeen, phoneSendFile, phoneShareClipboard, type PhoneState } from '../lib/ipc';
  import { dotRow, dotsForPercent } from '../lib/dots';
  import Board from '../sheet/Board.svelte';
  import { whileVisible } from '../lib/visible';

  const ACTIONS: [string, () => Promise<void>][] = [
    ['Ring my phone', phoneRing],
    ['Screenshot to phone', phoneScreenshot],
    ['Send a file', phoneSendFile],
    ['Share clipboard', phoneShareClipboard],
  ];

  let now = $state<PhoneState | null>(null);
  // the tiles are drawn only once there is something
  const shown = $derived(now!);
  // seeing them clears the bar's dots at once; here they stay marked until the tab opens again
  let fresh = $state<string[]>([]);
  let busy = $state('');
  let message = $state('');
  let timer: ReturnType<typeof setTimeout> | undefined;

  const show = (s: PhoneState) => {
    now = s;
    if (document.visibilityState !== 'visible' || !s.unread.length) return;
    fresh = [...fresh, ...s.unread];
    phoneSeen();
  };
  $effect(() => {
    const off = onPhone(show);
    return () => off.then((f) => f());
  });
  $effect(() =>
    whileVisible(() => {
      fresh = [];
      phone().then(show);
      return () => {};
    }),
  );

  async function run(name: string, act: () => Promise<void>) {
    busy = name;
    clearTimeout(timer);
    message = '';
    try {
      await act();
    } catch (e) {
      message = String(e);
      timer = setTimeout(() => (message = ''), 3000);
    }
    busy = '';
  }

  const status = $derived(
    now?.link === 'off'
      ? "KDE Connect isn't running"
      : now?.link === 'away'
        ? 'Phone not connected'
        : now?.battery?.charging
          ? 'Charging · connected over Wi-Fi'
          : 'Battery % · connected over Wi-Fi',
  );
</script>

{#if now}
  {#snippet battery()}
  <section class="tile card" aria-label="Phone">
    <span class="label">{shown.name.toUpperCase() || 'PHONE'}</span>
    <span class="dots level">{shown.battery?.level ?? '—'}</span>
    <div class="bars" aria-hidden="true">
      {#each dotRow(12, dotsForPercent(shown.battery?.level ?? 0, 12)) as d}<span class={d}></span>{/each}
    </div>
    <span class="status">{status}</span>
  </section>
  {/snippet}

  {#snippet alerts()}
  <section class="tile card list" aria-label="Notifications">
    <span class="label">NOTIFICATIONS</span>
    {#if shown.alerts.length}
      <ul>
        {#each shown.alerts as a (a.id)}
          <li>
            <span class={['mark', { new: fresh.includes(a.app) }]} aria-hidden="true"></span>
            <span class="mono app">{a.app}</span>
            <span class="text" title={a.text}>{a.text}</span>
            <span class="mono">{a.time ?? ''}</span>
          </li>
        {/each}
      </ul>
    {:else}
      <span class="status none">No new notifications</span>
    {/if}
  </section>
  {/snippet}

  {#snippet actions()}
  <section class="tile card" aria-label="Actions">
    <span class="label">ACTIONS</span>
    {#each ACTIONS as [name, act]}
      <button disabled={shown.link !== 'on' || busy !== ''} onclick={() => run(name, act)}>{name}</button>
    {/each}
    <p class="told" role="status">{message}</p>
  </section>
  {/snippet}

  {#snippet got()}
  <section class="tile card got" aria-label="From your phone">
    <span class="label">FROM YOUR PHONE</span>
    {#if shown.got.length}
      <ul>
        {#each shown.got as g (g.id)}
          <li>
            <span class="mono tag">{g.kind === 'clip' ? 'TEXT' : g.kind === 'picture' ? 'PICTURE' : 'FILE'}</span>
            <span class="text" title={g.name}>{g.name}</span>
            <span class="mono">{g.time}</span>
            <button aria-label={`Copy ${g.name}`} onclick={() => run(g.name, () => phoneGot(g.id, 'copy'))}>Copy</button>
            {#if g.kind === 'picture' || g.kind === 'text'}<button aria-label={`Open ${g.name}`} onclick={() => run(g.name, () => phoneGot(g.id, 'open'))}>Open</button>{/if}
            {#if g.kind !== 'clip'}<button aria-label={`Show ${g.name} in its folder`} onclick={() => run(g.name, () => phoneGot(g.id, 'folder'))}>Folder</button>{/if}
          </li>
        {/each}
      </ul>
    {:else}
      <span class="status none">What you send from KDE Connect on your phone lands here: a shared screenshot or file, or text with Send clipboard. To send files, drop them on the bar.</span>
    {/if}
    {#if shown.link === 'on' && !shown.sync}<span class="status none">What you copy here isn't sent to your phone by itself: clipboard sharing is off in KDE Connect.</span>{/if}
  </section>
  {/snippet}

  <Board tab="phone" tiles={{ status: battery, alerts, actions, got }} />
{/if}

<style>
  .card {
    padding: 22px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  /* a long list scrolls instead of stretching its tile */
  .list ul {
    flex: 1;
    contain: size;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--ink-off) transparent;
  }
  .got {
    padding: 16px 22px;
  }
  .got li {
    padding: 4px 0;
  }
  .tag {
    width: 56px;
  }
  .got ul button {
    height: 28px;
    padding: 0 14px;
    border: 1px solid var(--ink-border);
    background: none;
    color: var(--ink-text);
    font-size: 12px;
  }
  .level {
    font-weight: 900;
    font-size: 72px;
    line-height: 1;
  }
  .bars {
    display: flex;
    gap: 3px;
  }
  .bars span {
    width: 8px;
    height: 14px;
    border-radius: 3px;
    background: var(--ink-off);
  }
  .bars .on {
    background: var(--ink-text);
  }
  .status {
    margin-top: auto;
    font-size: 12px;
    color: var(--ink-quiet);
  }
  .none {
    margin: 9px 0 0;
    font-size: 13px;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    padding: 13px 0;
    display: flex;
    align-items: center;
    gap: 12px;
    border-bottom: 1px solid var(--ink-chip);
  }
  li:last-child {
    border: none;
  }
  .mark {
    flex-shrink: 0;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--ink-text);
  }
  .new {
    background: var(--ink-accent);
  }
  .mono {
    font-family: 'Space Mono', monospace;
    font-size: 11px;
    color: var(--ink-quiet);
  }
  .app {
    width: 80px;
  }
  .text {
    flex: 1;
    min-width: 0;
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  button {
    height: 40px;
    border: 1px solid var(--ink-border);
    border-radius: 20px;
    background: none;
    color: var(--ink-text);
    font: 500 13px 'Inter', sans-serif;
    cursor: pointer;
  }
  button:first-of-type {
    border: none;
    background: var(--ink-text);
    color: var(--ink-card);
  }
  button:disabled {
    opacity: 0.4;
    cursor: default;
  }
  p {
    margin: 0;
    font-size: 12px;
    color: var(--ink-text);
  }
</style>

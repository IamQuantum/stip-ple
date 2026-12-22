<script lang="ts">
  import { onPhone, phone, phoneRing, phoneSeen, phoneSendFile, phoneShareClipboard, type PhoneState } from '../lib/ipc';
  import { dotRow, dotsForPercent } from '../lib/dots';
  import { whileVisible } from '../lib/visible';

  const ACTIONS: [string, () => Promise<void>][] = [
    ['Ring my phone', phoneRing],
    ['Send a file', phoneSendFile],
    ['Share clipboard', phoneShareClipboard],
  ];

  let now = $state<PhoneState | null>(null);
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
  <section class="tile card" aria-label="Phone">
    <span class="label">{now.name.toUpperCase() || 'PHONE'}</span>
    <span class="dots level">{now.battery?.level ?? '—'}</span>
    <div class="bars" aria-hidden="true">
      {#each dotRow(12, dotsForPercent(now.battery?.level ?? 0, 12)) as d}<span class={d}></span>{/each}
    </div>
    <span class="status">{status}</span>
  </section>

  <section class="tile card list" aria-label="Notifications">
    <span class="label">NOTIFICATIONS</span>
    {#if now.alerts.length}
      <ul>
        {#each now.alerts as a (a.id)}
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

  <section class="tile card" aria-label="Actions">
    <span class="label">ACTIONS</span>
    {#each ACTIONS as [name, act]}
      <button disabled={now.link !== 'on' || busy !== ''} onclick={() => run(name, act)}>{name}</button>
    {/each}
    <p class="told" role="status">{message}</p>
  </section>
{/if}

<style>
  .card {
    min-height: 300px;
    padding: 22px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .list {
    grid-column: span 2;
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
    height: 44px;
    border: 1px solid var(--ink-border);
    border-radius: 22px;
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

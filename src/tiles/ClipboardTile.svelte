<script lang="ts">
  import { capture, clipboardSettings, clipCopy, clips, type Clip } from '../lib/ipc';
  import { whileVisible } from '../lib/visible';

  // null: history is off
  let list = $state<Clip[] | null>([]);
  let message = $state('');
  let timer: ReturnType<typeof setTimeout> | undefined;

  const load = () => clips().then((c) => (list = c));
  // the hidden Sheet stays loaded: read the history again each time it opens
  $effect(() =>
    whileVisible(() => {
      load();
      return () => {};
    }),
  );

  async function copy(clip: Clip) {
    if (!(await clipCopy(clip.id))) return load();
    message = 'Copied';
    clearTimeout(timer);
    timer = setTimeout(() => (message = ''), 1500);
  }
</script>

<section class="tile clipboard" aria-label="Clipboard">
  <span class="label">CLIPBOARD</span>
  <p class="message told" role="status">{message}</p>
  {#if list === null}
    <p class="off">Clipboard history is off</p>
    <button class="turn-on" onclick={clipboardSettings}>Turn it on</button>
  {:else}
    <div class="clips">
      {#each list as clip (clip.id)}
        <button class={['clip', { picture: clip.text === null }]} aria-label={`Copy ${clip.text ?? 'Picture'}`} onclick={() => copy(clip)}>
          {clip.text ?? 'Picture'}
        </button>
      {/each}
    </div>
  {/if}
  <div class="capture">
    <button aria-label="Screenshot" onclick={() => capture(false)}>
      <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
        <path d="M4 8V5h3M17 5h3v3M20 16v3h-3M7 19H4v-3" />
      </svg>
    </button>
    <button aria-label="Record screen" onclick={() => capture(true)}><span class="rec" aria-hidden="true"></span></button>
  </div>
</section>

<style>
  .clipboard {
    min-height: 300px;
    max-height: 300px;
    padding: 22px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .message {
    margin: 0;
    font-size: 12px;
    color: var(--ink-text);
  }
  .message:empty {
    display: none;
  }
  .clips {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--ink-off) transparent;
  }
  .clip {
    flex-shrink: 0;
    padding: 10px 12px;
    border: none;
    border-radius: 12px;
    background: var(--ink-chip);
    color: var(--ink-text);
    font: 13px 'Inter', sans-serif;
    text-align: left;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    cursor: pointer;
  }
  .picture {
    color: var(--ink-sub);
  }
  .off {
    margin: 0;
    font-size: 13px;
    color: var(--ink-sub);
  }
  .capture {
    flex-shrink: 0;
    margin-top: auto;
    display: flex;
    gap: 8px;
  }
  .capture button {
    flex: 1;
    height: 44px;
    border: none;
    border-radius: 22px;
    background: var(--ink-chip);
    color: var(--ink-text);
    display: grid;
    place-items: center;
    cursor: pointer;
  }
  .rec {
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--ink-accent);
  }
  .turn-on {
    align-self: flex-start;
    height: 36px;
    padding: 0 16px;
    border: 1px solid var(--ink-border);
    border-radius: 18px;
    background: none;
    color: var(--ink-text);
    font: 13px 'Inter', sans-serif;
    cursor: pointer;
  }
</style>

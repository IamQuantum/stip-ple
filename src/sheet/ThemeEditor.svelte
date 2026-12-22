<script lang="ts">
  import { ink as inUse, inkSet, themeFile } from '../lib/ipc';
  import { colours, inkName, OWN, preview, type InkKey } from '../lib/inks';
  import { prefs, save } from '../lib/settings.svelte';
  import { cleanName, COLOURS, freeName, hardToRead, isColour, LONGEST, parseTheme, themeText, type Theme } from '../lib/themes';

  /** `name`: the own theme to change, or '' for a new one from the colours in use. */
  let { name, onback }: { name: string; onback: () => void } = $props();

  let draft = $state<Theme>({ name: '', ...colours('') });
  let ready = $state(false);
  let message = $state('');
  let pasted = $state('');
  let removing = $state(false);
  let files = $state<HTMLInputElement>();

  $effect(() => {
    const start = name;
    ready = false;
    (start ? Promise.resolve(OWN + start) : inUse().catch(() => '')).then((id) => {
      draft = { name: start, ...colours(inkName(id)) };
      ready = true;
    });
  });
  $effect(() => {
    if (ready) preview($state.snapshot(draft));
  });
  $effect(() => () => preview(null));

  const hard = $derived(hardToRead(draft));

  function typed(e: Event & { currentTarget: HTMLInputElement }, key: InkKey) {
    const v = e.currentTarget.value.trim();
    if (isColour(v)) draft[key] = v;
    else e.currentTarget.value = draft[key]; // not a colour: back to the last one
  }
  function take(text: string) {
    message = '';
    if (!text.trim()) return;
    try {
      draft = parseTheme(text);
      pasted = '';
    } catch (e) {
      message = (e as Error).message;
    }
  }
  const attempt = async (what: () => Promise<unknown>, done = '') => {
    message = '';
    try {
      await what();
      message = done;
      return true;
    } catch (e) {
      message = String(e);
      return false;
    }
  };
  /** The theme as it will be kept or shared; null, with a message, without a name. */
  function finished(): Theme | null {
    const clean = cleanName(draft.name);
    if (!clean) message = 'Give it a name first';
    return clean ? { ...$state.snapshot(draft), name: clean } : null;
  }
  async function keep() {
    const theme = finished();
    if (!theme) return;
    const ok = await attempt(async () => {
      await save(() => {
        const at = name ? prefs.inks.findIndex((t) => t.name === name) : -1;
        const inks = $state.snapshot(prefs.inks);
        theme.name = freeName(theme.name, inks.filter((_, i) => i !== at).map((t) => t.name));
        inks.splice(at < 0 ? inks.length : at, at < 0 ? 0 : 1, theme);
        return { inks };
      });
      await inkSet(OWN + theme.name);
    });
    if (ok) onback();
  }
  async function remove() {
    const ok = await attempt(async () => {
      await inkSet('night'); // it was in use: only that one can be opened here
      await save(() => ({ inks: prefs.inks.filter((t) => t.name !== name) }));
    });
    if (ok) onback();
  }
  const share = (how: (t: Theme) => Promise<unknown>, done: string) => {
    const theme = finished();
    if (theme) attempt(() => how(theme), done);
  };
</script>

<div class="top">
  <button class="back" onclick={onback}>
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M15 6l-6 6 6 6" /></svg>
    Back
  </button>
  <p class="told" role="status">{message}</p>
</div>

<section class="tile colours" aria-label="Colours">
  <span class="label">COLOURS</span>
  <div class="all">
    {#each COLOURS as [key, called] (key)}
      <div class="one">
        <input type="color" aria-label={called} value={draft[key].toLowerCase()} oninput={(e) => (draft[key] = e.currentTarget.value)} />
        <span class="about">
          {called}
          <input class="hex" aria-label={`${called} as a code`} maxlength="7" spellcheck="false" value={draft[key]} onchange={(e) => typed(e, key)} />
        </span>
      </div>
    {/each}
  </div>
  {#if hard.length}
    <p class="hint" role="note"><strong>Hard to read:</strong> {hard.join(', ')}</p>
  {/if}
</section>

<section class="tile side" aria-label="Theme">
  <span class="label">{name ? 'CHANGE THEME' : 'NEW THEME'}</span>
  <input class="field" aria-label="Name" placeholder="Name" maxlength={LONGEST} bind:value={draft.name} />
  <button class="plain yes" onclick={keep}>Save and use</button>
  {#if name}
    <button class="plain" onclick={() => (removing ? remove() : (removing = true))}>{removing ? 'Really delete?' : 'Delete'}</button>
  {/if}
  <span class="label share">SHARE</span>
  <div class="row">
    <button class="plain" onclick={() => share((t) => navigator.clipboard.writeText(themeText(t)), 'Copied: paste it to a friend')}>Copy</button>
    <button class="plain" onclick={() => share((t) => themeFile(t.name, themeText(t)), 'Saved in Downloads')}>Save file</button>
  </div>
  {#if !name}
    <textarea class="field" aria-label="Paste a theme" placeholder="Paste a theme here" spellcheck="false" bind:value={pasted} oninput={() => take(pasted)}></textarea>
    <button class="plain" onclick={() => files?.click()}>Open a file</button>
    <input
      bind:this={files}
      type="file"
      accept=".json"
      hidden
      onchange={async (e) => {
        const field = e.currentTarget;
        const file = field.files?.[0];
        // a theme is under 1 kB; a huge file isn't read
        if (file) take(file.size > 2000 ? '-' : await file.text());
        field.value = '';
      }}
    />
  {/if}
</section>

<style>
  .top {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    gap: 16px;
  }
  section {
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .colours {
    grid-column: span 3;
    min-height: 330px;
  }
  .all {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 14px 12px;
  }
  .one {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .about {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 13px;
  }
  input[type='color'] {
    flex-shrink: 0;
    width: 44px;
    height: 44px;
    padding: 0;
    border: 1px solid var(--ink-quiet);
    border-radius: 14px;
    background: none;
    overflow: hidden;
    cursor: pointer;
  }
  input[type='color']::-webkit-color-swatch-wrapper {
    padding: 0;
  }
  input[type='color']::-webkit-color-swatch {
    border: none;
  }
  .hex {
    width: 84px;
    padding: 2px 0;
    border: none;
    background: none;
    color: var(--ink-quiet);
    font: 11px 'Space Mono', monospace;
  }
  .field {
    box-sizing: border-box;
    width: 100%;
    padding: 10px 14px;
    border: 1px solid var(--ink-border);
    border-radius: 18px;
    background: var(--ink-chip);
    color: var(--ink-text);
    font: 13px 'Inter', sans-serif;
    resize: none;
  }
  textarea {
    height: 40px;
  }
  .field::placeholder {
    color: var(--ink-quiet);
  }
  .share {
    margin-top: 10px;
  }
  .row {
    display: flex;
    gap: 8px;
  }
  .row .plain {
    flex: 1;
  }
  .hint {
    margin: auto 0 0;
    font-size: 12px;
    color: var(--ink-sub);
  }
  p {
    margin: 0;
    font-size: 13px;
  }
  button {
    border: none;
    background: none;
    font: 13px 'Inter', sans-serif;
    color: var(--ink-text);
    cursor: pointer;
  }
  .back {
    height: 36px;
    padding: 0 16px 0 10px;
    display: flex;
    align-items: center;
    gap: 6px;
    border-radius: 18px;
    background: var(--ink-card);
  }
  .plain {
    height: 36px;
    padding: 0 12px;
    border: 1px solid var(--ink-border);
    border-radius: 18px;
  }
  .yes {
    border: none;
    background: var(--ink-text);
    color: var(--ink-card);
  }
  :focus-visible {
    outline: 2px solid var(--ink-accent);
  }
</style>

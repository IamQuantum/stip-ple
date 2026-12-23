<script lang="ts">
  import { chatStop, getAutostart, getPower, quit, setAutostart, type Settings, type Shortcut, type SoundStyle } from '../lib/ipc';
  import Slider from '../tiles/Slider.svelte';
  import { click, prefs, save as keep } from '../lib/settings.svelte';

  let { onback }: { onback: () => void } = $props();

  type Switch = { [K in keyof Settings]: Settings[K] extends boolean ? K : never }[keyof Settings];
  const GROUPS: [string, [Switch, string, string][]][] = [
    ['THE PILL', [
      ['pillSong', 'Song', ''],
      ['pillPhone', 'Phone dots', ''],
      ['pillWeather', 'Weather', 'Asks for it every 30 minutes'],
      ['pillBattery', 'Battery', 'Moves it from the right of the bar'],
    ]],
    ['TABS', [
      ['tabPhone', 'Phone', ''],
      ['phonePictures', 'Copy phone pictures', 'Ready to paste as they arrive'],
      ['tabNotes', 'Notes', ''],
      ['tabClaude', 'Assistant', 'With the Ask bar'],
    ]],
    ['FEEL', [
      ['mood', 'Mood', "The accent follows the song's cover"],
      ['sounds', 'Sounds', ''],
    ]],
  ];
  const SHORTCUTS: [Shortcut, string][] = [
    ['alt-space', 'Alt + Space'],
    ['ctrl-space', 'Ctrl + Space'],
    ['off', 'None'],
  ];

  const STYLES: [SoundStyle, string][] = [
    ['soft', 'Soft'],
    ['tick', 'Tick'],
    ['pop', 'Pop'],
  ];
  // the slider moves many times a second: kept, and heard, once it rests
  let loud = $state<number | null>(null);
  let rest: ReturnType<typeof setTimeout>;
  const setLoud = (v: number) => {
    loud = v;
    clearTimeout(rest);
    rest = setTimeout(() => save(() => ({ soundVolume: v })), 200);
  };

  let message = $state('');
  let starts = $state(false);
  let quitting = $state(false);
  getAutostart().then((on) => (starts = !!on));
  let battery = $state(true);
  getPower().then((p) => (battery = p?.battery !== null));

  const save = async (change: () => Partial<Settings>) => {
    message = '';
    let sound = false;
    try {
      await keep(() => {
        const c = change();
        sound = Object.keys(c).some((k) => k.startsWith('sound'));
        return c;
      });
      // a change of the sound itself is always heard
      click(sound ? undefined : 'soundToggles');
    } catch (e) {
      message = String(e);
    }
  };
  const flip = (key: Switch) => {
    // nobody could answer it with its tab gone
    if (key === 'tabClaude' && prefs.tabClaude) chatStop();
    save(() => ({ [key]: !prefs[key] }));
  };
</script>

{#snippet toggle(name: string, hint: string, on: boolean, onclick: () => void)}
  <button class="switch" role="switch" aria-checked={on} aria-label={name} {onclick}>
    <span class="about">{name}{#if hint}<span class="hint">{hint}</span>{/if}</span>
    <span class={['track', { on }]} aria-hidden="true"><span></span></span>
  </button>
{/snippet}

<div class="top">
  <button class="back" onclick={onback}>
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M15 6l-6 6 6 6" /></svg>
    Back
  </button>
  <p class="told" role="status">{message}</p>
</div>
{#each GROUPS as [title, switches]}
  <section class="tile" aria-label={title}>
    <span class="label">{title}</span>
    {#each switches.filter(([key]) => key !== 'pillBattery' || battery) as [key, name, hint]}{@render toggle(name, hint, prefs[key], () => flip(key))}{/each}
    {#if title === 'TABS'}
      {#if prefs.tabClaude}
        <div class="styles" role="radiogroup" aria-label="Assistant">
          {#each [['claude', 'Claude'], ['chatgpt', 'ChatGPT']] as const as [id, name]}
            <button role="radio" aria-checked={prefs.agent === id} onclick={() => prefs.agent !== id && save(() => ({ agent: id }))}>{name}</button>
          {/each}
        </div>
      {/if}
    {/if}
    {#if title === 'FEEL' && prefs.sounds}
      <Slider label="Sound volume" short="VOL" value={loud ?? prefs.soundVolume} onchange={setLoud} />
      <div class="styles" role="radiogroup" aria-label="Sound">
        {#each STYLES as [id, name]}
          <button role="radio" aria-checked={prefs.soundStyle === id} onclick={() => save(() => ({ soundStyle: id }))}>{name}</button>
        {/each}
      </div>
      {@render toggle('For pill pop-ups', '', prefs.soundPulses, () => flip('soundPulses'))}
      {@render toggle('For toggles', '', prefs.soundToggles, () => flip('soundToggles'))}
    {/if}
  </section>
{/each}
<section class="tile" aria-label="WINDOWS">
  <span class="label">WINDOWS</span>
  {@render toggle('Start with Windows', '', starts, () => setAutostart(!starts).then((on) => (starts = on)))}
  {@render toggle('Tell me about updates', 'Asks GitHub once a day', prefs.updates, () => flip('updates'))}
  {@render toggle('Windows key opens stip·ple', 'Start stays on Ctrl + Esc', prefs.winKey, () => flip('winKey'))}
  <fieldset>
    <legend>Search shortcut</legend>
    {#each SHORTCUTS as [id, name]}
      <label>
        <input
          type="radio"
          name="shortcut"
          value={id}
          checked={prefs.shortcut === id}
          onchange={async (e) => {
            const field = e.currentTarget;
            await save(() => ({ shortcut: id }));
            // refused: the mark goes back too
            if (prefs.shortcut !== id)
              field.closest('fieldset')!.querySelector<HTMLInputElement>(`[value=${prefs.shortcut}]`)!.checked = true;
          }}
        />
        {name}
      </label>
    {/each}
  </fieldset>
  <button class="plain again" onclick={() => save(() => ({ setup: true }))}>Set up again</button>
  {#if quitting}
    <p class="hint">Quit stip·ple? The Windows taskbar comes back.</p>
    <div class="row">
      <button class="plain yes" onclick={quit}>Quit</button>
      <button class="plain" onclick={() => (quitting = false)}>Stay</button>
    </div>
  {:else}
    <button class="plain" onclick={() => (quitting = true)}>Quit stip·ple</button>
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
    min-height: 330px;
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  section > .label {
    margin-bottom: 6px;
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
  .switch {
    min-height: 44px;
    padding: 4px 8px;
    margin: 0 -8px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    border-radius: 12px;
    text-align: left;
  }
  .switch:hover {
    background: var(--ink-chip);
  }
  .about {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .hint,
  legend {
    margin: 0;
    font-size: 11px;
    color: var(--ink-quiet);
  }
  .switch:hover .hint {
    color: var(--ink-sub);
  }
  .track {
    flex-shrink: 0;
    box-sizing: border-box;
    width: 38px;
    height: 22px;
    padding: 4px;
    border-radius: 11px;
    background: var(--ink-off);
  }
  .track span {
    display: block;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: var(--ink-quiet);
    transition: transform 200ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .track.on {
    background: var(--ink-text);
  }
  .track.on span {
    background: var(--ink-accent);
    transform: translateX(16px);
  }
  .styles {
    display: flex;
    gap: 4px;
    padding: 3px;
    border-radius: 18px;
    background: var(--ink-chip);
  }
  .styles button {
    flex: 1;
    height: 30px;
    padding: 0;
    border-radius: 15px;
    font-size: 12px;
  }
  .styles [aria-checked='true'] {
    background: var(--ink-text);
    color: var(--ink-card);
  }
  fieldset {
    margin: 6px 0 0;
    padding: 0;
    border: none;
  }
  legend {
    margin-bottom: 4px;
    padding: 0;
  }
  label {
    min-height: 30px;
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 13px;
    cursor: pointer;
  }
  input {
    margin: 0;
    accent-color: var(--ink-accent);
  }
  .plain {
    height: 36px;
    padding: 0 16px;
    border: 1px solid var(--ink-border);
    border-radius: 18px;
  }
  .yes {
    border: none;
    background: var(--ink-text);
    color: var(--ink-card);
  }
  .again {
    margin-top: auto;
  }
  .row {
    display: flex;
    gap: 8px;
  }
  p {
    margin: 0;
    font-size: 13px;
  }
  button:focus-visible {
    outline: 2px solid var(--ink-accent);
  }
</style>

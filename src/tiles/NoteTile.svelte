<script lang="ts">
  import { note, noteSave } from '../lib/ipc';

  let text = $state('');
  let error = $state('');
  let saved = '';
  let timer: ReturnType<typeof setTimeout> | undefined;

  function save() {
    clearTimeout(timer);
    if (text === saved) return;
    const now = text;
    noteSave(now).then(
      () => ((saved = now), (error = '')),
      () => (error = "Can't save the note"),
    );
  }
  const later = () => (clearTimeout(timer), (timer = setTimeout(save, 500)));

  $effect(() => {
    note().then(
      (t) => (text = saved = t),
      () => (error = "Can't open your notes"),
    );
    // closing the Sheet hides the page; opening Seek removes this tile
    const onhide = () => document.visibilityState === 'hidden' && save();
    document.addEventListener('visibilitychange', onhide);
    return () => {
      document.removeEventListener('visibilitychange', onhide);
      save();
    };
  });
</script>

<section class="tile note" aria-label="Quick note">
  <span class="label">QUICK NOTE</span>
  <p class="error told" role="status">{error}</p>
  <textarea aria-label="Quick note" spellcheck="false" bind:value={text} oninput={later}></textarea>
</section>

<style>
  .note {
    min-height: 300px;
    max-height: 300px;
    padding: 22px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .error {
    margin: 0;
    font-size: 13px;
    color: var(--ink-text);
  }
  .error:empty {
    display: none;
  }
  textarea {
    flex: 1;
    min-height: 0;
    padding: 0;
    resize: none;
    border: none;
    outline: none;
    background: none;
    color: var(--ink-text);
    font: 14px/1.5 'Inter', sans-serif;
    scrollbar-width: thin;
    scrollbar-color: var(--ink-off) transparent;
  }
</style>

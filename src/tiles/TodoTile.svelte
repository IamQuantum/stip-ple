<script lang="ts">
  import { todoAdd, todoRemove, todoSet, todos, type Todo } from '../lib/ipc';

  let list = $state<Todo[]>([]);
  let draft = $state('');
  let error = $state('');
  const left = $derived(list.filter((t) => !t.done).length);

  async function run(work: Promise<Todo[]>) {
    try {
      list = await work;
      error = '';
    } catch (e) {
      error = String(e);
    }
  }
  $effect(() => void run(todos()));

  function onkeydown(e: KeyboardEvent) {
    if (e.key !== 'Enter' || !draft.trim()) return;
    run(todoAdd(draft));
    draft = '';
  }
</script>

<section class="tile todo" aria-label="To-do">
  <span class="label">TO-DO{left ? ` · ${left} LEFT` : ''}</span>
  <p class="error told" role="status">{error}</p>
  <ul>
    {#each list as t (t.id)}
      <li class={{ done: t.done }}>
        <label>
          <input type="checkbox" checked={t.done} onchange={() => run(todoSet(t.id, !t.done))} />
          {t.text}
        </label>
        <button class="remove" aria-label={`Remove ${t.text}`} onclick={() => run(todoRemove(t.id))}>×</button>
      </li>
    {/each}
  </ul>
  <input class="add" aria-label="New to-do" placeholder="+ Add a task" maxlength="200" bind:value={draft} {onkeydown} />
</section>

<style>
  .todo {
    grid-column: span 2;
    min-height: 300px;
    max-height: 300px;
    padding: 22px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .error {
    margin: 0;
    font-size: 13px;
    color: var(--ink-text);
  }
  .error:empty {
    display: none;
  }
  ul {
    flex: 1;
    min-height: 0;
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 10px;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--ink-off) transparent;
  }
  li {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  label {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: 14px;
    overflow-wrap: anywhere;
    cursor: pointer;
  }
  .done label {
    color: var(--ink-quiet);
    text-decoration: line-through;
  }
  input[type='checkbox'] {
    flex-shrink: 0;
    width: 18px;
    height: 18px;
    margin: 0;
    accent-color: var(--ink-accent);
  }
  .remove {
    width: 28px;
    height: 28px;
    border: none;
    border-radius: 14px;
    background: none;
    color: var(--ink-quiet);
    font-size: 18px;
    cursor: pointer;
    opacity: 0;
  }
  li:hover .remove,
  .remove:focus-visible {
    opacity: 1;
  }
  .add {
    flex-shrink: 0;
    height: 44px;
    box-sizing: border-box;
    padding: 0 16px;
    border-radius: 22px;
    border: 1px dashed var(--ink-border);
    background: none;
    color: var(--ink-text);
    font: 13px 'Inter', sans-serif;
    outline: none;
  }
  .add:focus {
    border-style: solid;
  }
</style>

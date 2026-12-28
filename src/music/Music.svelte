<script lang="ts">
  import {
    getAccount,
    getPlaylists,
    googleGuide,
    googleSignIn,
    googleSignOut,
    onPlayer,
    playerState,
    playList,
    playlistSongs,
    playSong,
    playerEndless,
    playerRepeat,
    playerSleep,
    playerVolume,
    queueJump,
    queueMove,
    queueRemove,
    queueShuffle,
    queueSong,
    recentClear,
    recentSongs,
    searchSongs,
    similarSongs,
    type Account,
    type PlayerState,
    type Playlist,
    type Song,
  } from '../lib/ipc';
  import NowPlayingTile from '../tiles/NowPlayingTile.svelte';
  import Slider from '../tiles/Slider.svelte';
  import Sound from './Sound.svelte';

  let { onback }: { onback: () => void } = $props();

  const PAUSE_MS = 300;

  let query = $state('');
  let results = $state.raw<Song[]>([]);
  let message = $state('');
  let player = $state.raw<PlayerState | null>(null);
  const upcoming = $derived((player?.songs ?? []).map((song, index) => ({ song, index, current: index === player?.index })).slice(player?.index ?? 0).slice(0, 100));

  let field: HTMLInputElement;
  $effect(() => field.focus());

  $effect(() => {
    const off = onPlayer((s) => (player = s));
    playerState().then((s) => (player ??= s));
    return () => void off.then((f) => f());
  });

  $effect(() => {
    const q = query.trim();
    if (!q) {
      results = [];
      message = '';
      return;
    }
    let old = false;
    const timer = setTimeout(async () => {
      try {
        const found = await searchSongs(q);
        if (old) return;
        results = found;
        message = found.length ? '' : 'No songs found';
      } catch {
        if (old) return;
        results = [];
        message = "Can't reach YouTube Music";
      }
    }, PAUSE_MS);
    return () => {
      old = true;
      clearTimeout(timer);
    };
  });

  let account = $state<Account | null>(null);
  let signingIn = $state(false);
  let lists = $state.raw<Playlist[]>([]);
  // what the playlist side has to say, shown while no search is typed
  let note = $state('');
  let opened = $state.raw<{ list: Playlist; songs: Song[] } | null>(null);

  async function load() {
    account = await getAccount();
    if (account !== 'signed-in') return;
    try {
      lists = await getPlaylists();
    } catch (e) {
      await failed(e);
    }
  }
  $effect(() => void load());

  async function failed(e: unknown) {
    account = await getAccount();
    note = account === 'signed-in' ? String(e) : 'Sign in again to see your playlists';
    opened = null;
  }

  async function signIn() {
    signingIn = true;
    note = 'Continue in your browser';
    try {
      await googleSignIn();
      note = '';
      await load();
    } catch (e) {
      note = String(e);
    }
    signingIn = false;
  }

  async function signOut() {
    await googleSignOut();
    lists = [];
    account = await getAccount();
  }

  async function openList(list: Playlist) {
    note = '';
    const mine = { list, songs: [] as Song[] };
    opened = mine;
    try {
      const songs = await playlistSongs(list.id);
      if (opened !== mine) return;
      opened = { list, songs };
      note = songs.length ? '' : 'No songs in this playlist';
    } catch (e) {
      if (opened === mine) await failed(e);
    }
  }

  function back() {
    note = '';
    if (query.trim()) query = '';
    else if (opened) opened = null;
    else onback();
  }

  // what the left side shows while no search is typed
  const VIEWS = { similar: 'Similar', recent: 'Recent', playlists: 'Playlists', sound: 'Sound' };
  let view = $state<keyof typeof VIEWS>('playlists');
  let similar = $state.raw<Song[]>([]);
  let similarNote = $state('');
  let recent = $state.raw<Song[]>([]);
  // the last song too, once the queue has ended
  const seed = $derived(player?.songs[Math.min(player.index, player.songs.length - 1)]?.id);
  $effect(() => {
    if (view !== 'similar') return;
    similar = [];
    similarNote = seed ? 'Looking for similar songs…' : 'Play a song, and ones like it show here';
    if (!seed) return;
    let old = false;
    similarSongs(seed).then(
      (found) => old || ([similar, similarNote] = [found, found.length ? '' : 'No similar songs found']),
      () => old || (similarNote = "Can't reach YouTube Music"),
    );
    return () => void (old = true);
  });
  $effect(() => {
    void seed; // a new song: it is in the list a moment later, on the next look
    if (view === 'recent') recentSongs().then((s) => (recent = s));
  });
  const forget = () => recentClear().then(() => (recent = []));

  const SLEEP: [string, number | null][] = [['Off', null], ['15 min', 15], ['30 min', 30], ['60 min', 60], ['End of song', 0]];
  const NEXT_REPEAT = { off: 'all', all: 'one', one: 'off' } as const;
  let choosing = $state(false);

  // dragging a song by its grip; `to` is the row the pointer is over
  let queue = $state<HTMLElement>();
  let drag = $state<{ from: number; to: number } | null>(null);
  const rowAt = (y: number) => {
    for (const row of queue?.querySelectorAll<HTMLElement>('[data-index]') ?? []) {
      const r = row.getBoundingClientRect();
      if (y >= r.top && y < r.bottom) return Number(row.dataset.index);
    }
  };
  function dragged(e: PointerEvent) {
    if (!drag || !queue) return;
    const r = queue.getBoundingClientRect();
    if (e.clientY > r.bottom - 24) queue.scrollTop += 10;
    else if (e.clientY < r.top + 24) queue.scrollTop -= 10;
    const to = rowAt(e.clientY);
    if (to !== undefined) drag.to = Math.max(to, (player?.index ?? 0) + 1);
  }
  function dropped() {
    if (drag && drag.to !== drag.from) queueMove(drag.from, drag.to);
    drag = null;
  }
  // the keyboard's focus goes along with the song
  let follow: number | null = null;
  function gripKey(e: KeyboardEvent, index: number) {
    const to = index + ({ ArrowDown: 1, ArrowUp: -1 }[e.key] ?? 0);
    if (to === index) return;
    e.preventDefault();
    if (to <= (player?.index ?? 0) || to >= (player?.songs.length ?? 0)) return;
    follow = to;
    queueMove(index, to);
  }
  $effect(() => {
    void upcoming;
    if (follow !== null) queue?.querySelector<HTMLElement>(`[data-index="${follow}"] .grip`)?.focus();
    follow = null;
  });

  const length = (s: number) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
</script>

{#snippet row(name: string, by: string, art: string | null, end: string, playing = false)}
  <span class="art">{#if art}<img src={art} alt="" loading="lazy" onerror={(e) => ((e.currentTarget as HTMLElement).style.visibility = 'hidden')} />{/if}</span>
  <span class="names">
    <span class="name">{#if playing}<span class="live"></span>{/if}{name}</span>
    {#if by}<span class="artist">{by}</span>{/if}
  </span>
  <span class="end">{end}</span>
{/snippet}

{#snippet songs(list: Song[], play: (song: Song, index: number) => void)}
  <ul>
    {#each list as song, i}
      <li>
        <button class="song" aria-label={`Play ${song.title} by ${song.artist}`} onclick={() => play(song, i)}>
          {@render row(song.title, song.artist, song.art, length(song.seconds))}
        </button>
        <button class="round small" aria-label={`Add ${song.title} to the queue`} title="Add to the queue" onclick={() => queueSong(song)}>+</button>
      </li>
    {/each}
  </ul>
{/snippet}

{#snippet tool(name: string, path: string, on: boolean, onclick: () => void, extra = '')}
  <button class={['round', 'small', { on }]} aria-label={name} aria-pressed={on} title={name} {onclick}>
    <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <path d={path} />
    </svg>
    {#if extra}<span class="extra">{extra}</span>{/if}
  </button>
{/snippet}

<div class="music">
  <section class="tile find">
    <div class="top">
      <button class="round" aria-label="Back" title="Back" onclick={back}>
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
          <path d="M15 5l-7 7 7 7" />
        </svg>
      </button>
      <input type="search" aria-label="Search songs" placeholder="Search songs…" bind:this={field} bind:value={query} />
    </div>
    {#if !query.trim()}
      <div class="views">
        {#each Object.entries(VIEWS) as [id, name]}
          <button class={['view', { on: view === id }]} aria-pressed={view === id} onclick={() => ([view, opened, note] = [id as typeof view, null, ''])}>{name}</button>
        {/each}
        {#if view === 'recent' && recent.length}<button class="view clear" onclick={forget}>Clear</button>{/if}
      </div>
    {/if}
    <p class="note" role="status">{query.trim() ? message : view === 'similar' ? similarNote : view === 'recent' ? (recent.length ? '' : 'Songs you play show here') : view === 'sound' ? '' : note}</p>
    {#if query.trim()}
      {@render songs(results, playSong)}
    {:else if view === 'similar'}
      {@render songs(similar, playSong)}
    {:else if view === 'recent'}
      {@render songs(recent, playSong)}
    {:else if view === 'sound'}
      {#if player}<Sound shape={player.shape} />{/if}
    {:else if opened}
      <div class="head">
        <span class="label">{opened.list.title}</span>
        {#if !opened.songs.length && !note}<span class="label">LOADING</span>{/if}
      </div>
      {@render songs(opened.songs, (_, i) => playList(opened!.songs, i))}
    {:else if account === 'signed-in'}
      <div class="head">
        <span class="label">YOUR PLAYLISTS</span>
        <button class="pill quiet" onclick={signOut}>Sign out</button>
      </div>
      <ul>
        {#each lists as list}
          <li>
            <button class="song" aria-label={`Open ${list.title}`} onclick={() => openList(list)}>
              {@render row(list.title, '', list.art, list.count === null ? '' : `${list.count} SONGS`)}
            </button>
          </li>
        {/each}
      </ul>
    {:else if account === 'signed-out'}
      <p class="note">Your YouTube playlists and liked songs can show here.</p>
      <button class="pill" disabled={signingIn} onclick={signIn}>Sign in with Google</button>
    {:else if account === 'not-set-up'}
      <p class="note">Your playlists need a one-time setup with Google. Search works without it.</p>
      <button class="pill" onclick={googleGuide}>Open the guide</button>
    {/if}
  </section>

  <NowPlayingTile />

  <section class="tile queue">
    <div class="tools">
      <span class="label">UP NEXT</span>
      {#if player}
        <Slider label="Player volume" short="VOL" value={player.volume} onchange={playerVolume} />
        {@render tool('Endless play: similar songs follow', 'M7 8c-6 0-6 8 0 8 4 0 6-8 10-8 6 0 6 8 0 8-4 0-6-8-10-8z', player.endless, () => playerEndless(!player!.endless))}
        {@render tool('Shuffle what comes next', 'M3 7h3c5 0 7 10 12 10h3M3 17h3c2 0 3-1 4-3M14 9c1-1 2-2 4-2h3M18 4l3 3-3 3M18 14l3 3-3 3', false, queueShuffle)}
        {@render tool({ off: 'Repeat: off', all: 'Repeat: all songs', one: 'Repeat: this song' }[player.repeat], 'M4 11V9a3 3 0 0 1 3-3h13M17 3l3 3-3 3M20 13v2a3 3 0 0 1-3 3H4M7 21l-3-3 3-3', player.repeat !== 'off', () => playerRepeat(NEXT_REPEAT[player!.repeat]), player.repeat === 'one' ? '1' : '')}
        {@render tool('Sleep timer', 'M20 14A8 8 0 1 1 10 4a6.5 6.5 0 0 0 10 10z', player.sleep !== null, () => (choosing = !choosing))}
      {/if}
    </div>
    {#if choosing}
      <div class="views" role="group" aria-label="Pause the music after">
        {#each SLEEP as [name, minutes]}
          <button class={['view', { on: player?.sleep === minutes }]} aria-pressed={player?.sleep === minutes} onclick={() => (playerSleep(minutes), (choosing = false))}>{name}</button>
        {/each}
      </div>
    {/if}
    {#if player?.message}<p class="note" role="alert">{player.message}</p>{/if}
    <ul bind:this={queue}>
      {#each upcoming as { song, index, current }}
        {#if song.auto && !player?.songs[index - 1]?.auto}<li class="label similar">SIMILAR SONGS</li>{/if}
        <li data-index={index} class={{ held: drag?.from === index, above: drag && drag.to === index && index < drag.from, below: drag && drag.to === index && index > drag.from }}>
          {#if !current}
            <button
              class="grip"
              aria-label={`Move ${song.title}`}
              title="Drag to move, or use the arrow keys"
              onpointerdown={(e) => (e.currentTarget.setPointerCapture?.(e.pointerId), (drag = { from: index, to: index }))}
              onpointermove={dragged}
              onpointerup={dropped}
              onpointercancel={() => (drag = null)}
              onkeydown={(e) => gripKey(e, index)}
            >
              <svg width="8" height="14" viewBox="0 0 8 14" fill="currentColor" aria-hidden="true">
                {#each [2, 7, 12] as y}<circle cx="1.5" cy={y} r="1.3" /><circle cx="6.5" cy={y} r="1.3" />{/each}
              </svg>
            </button>
          {/if}
          <button class="song" aria-label={`Jump to ${song.title}`} aria-current={current ? 'true' : undefined} onclick={() => queueJump(index)}>
            {@render row(song.title, song.artist, song.art, current && player?.status === 'loading' ? 'LOADING' : length(song.seconds), current)}
          </button>
          <button class="round small" aria-label={`Remove ${song.title} from the queue`} title="Remove" onclick={() => queueRemove(index)}>×</button>
        </li>
      {:else}
        <li class="note">Songs you add with + wait here</li>
      {/each}
    </ul>
  </section>
</div>

<style>
  .music {
    grid-column: 1 / -1;
    height: 447px;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    grid-template-rows: auto minmax(0, 1fr);
    gap: 12px;
  }
  .find,
  .queue {
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-height: 0;
  }
  .find {
    grid-row: span 2;
  }
  .queue .label {
    padding-left: 4px;
    white-space: nowrap;
  }
  .tools {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .tools :global(.slider) {
    flex: 1;
    min-width: 0;
    margin: 0 8px;
  }
  .tools .round {
    position: relative;
    background: transparent;
    color: var(--ink-quiet);
  }
  .tools .round:hover {
    background: var(--ink-chip);
  }
  .tools .round.on {
    background: var(--ink-chip);
    color: var(--ink-text);
  }
  .extra {
    position: absolute;
    right: 4px;
    bottom: 3px;
    font: 700 9px 'Space Mono', monospace;
  }
  .views {
    display: flex;
    gap: 6px;
  }
  .view {
    height: 32px;
    padding: 0 12px;
    border-radius: 16px;
    background: transparent;
    color: var(--ink-sub);
    font: 500 12px 'Inter', sans-serif;
    white-space: nowrap;
  }
  .view:hover {
    background: var(--ink-chip);
  }
  .view.on {
    background: var(--ink-text);
    color: var(--ink-card);
  }
  .clear {
    margin-left: auto;
  }
  .similar {
    padding: 8px 4px;
  }
  .grip {
    width: 20px;
    height: 40px;
    flex-shrink: 0;
    padding: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--ink-quiet);
    cursor: grab;
    touch-action: none;
  }
  .held {
    opacity: 0.4;
  }
  .above {
    box-shadow: inset 0 2px var(--ink-accent);
  }
  .below {
    box-shadow: inset 0 -2px var(--ink-accent);
  }
  .top {
    display: flex;
    gap: 8px;
  }
  input {
    flex: 1;
    min-width: 0;
    height: 44px;
    box-sizing: border-box;
    padding: 0 18px;
    border: none;
    border-radius: 22px;
    background: var(--ink-chip);
    color: var(--ink-text);
    font: 14px 'Inter', sans-serif;
  }
  input::placeholder {
    color: var(--ink-quiet);
  }
  input::-webkit-search-cancel-button {
    display: none;
  }
  input:focus-visible {
    outline: 1px solid var(--ink-quiet);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--ink-off) transparent;
  }
  li {
    /* long playlists: rows out of sight cost nothing to draw */
    content-visibility: auto;
    contain-intrinsic-size: auto 52px;
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .note {
    margin: 0;
    padding: 0 4px;
    font-size: 13px;
    color: var(--ink-sub);
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    min-height: 32px;
    padding: 0 4px;
  }
  .pill {
    align-self: flex-start;
    height: 44px;
    padding: 0 20px;
    border-radius: 22px;
    background: var(--ink-text);
    color: var(--ink-card);
    font: 500 13px 'Inter', sans-serif;
  }
  .pill:disabled {
    opacity: 0.5;
  }
  .pill.quiet {
    height: 32px;
    padding: 0 14px;
    background: var(--ink-chip);
    color: var(--ink-sub);
  }
  .note:empty {
    display: none;
  }
  button {
    border: none;
    cursor: pointer;
  }
  .song {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 6px;
    border-radius: 14px;
    background: transparent;
    text-align: left;
  }
  .song:hover {
    background: var(--ink-chip);
  }
  .art {
    width: 40px;
    height: 40px;
    flex-shrink: 0;
    border-radius: 8px;
    overflow: hidden;
    background: var(--ink-chip);
  }
  .art img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .names {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .name,
  .artist {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .name {
    font-size: 13px;
    font-weight: 500;
  }
  .artist {
    font-size: 12px;
    color: var(--ink-sub);
  }
  .live {
    display: inline-block;
    width: 7px;
    height: 7px;
    margin-right: 8px;
    border-radius: 50%;
    background: var(--ink-accent);
  }
  .end {
    font: 11px 'Space Mono', monospace;
    color: var(--ink-quiet);
  }
  .round {
    width: 44px;
    height: 44px;
    flex-shrink: 0;
    padding: 0;
    border-radius: 50%;
    background: var(--ink-chip);
    color: var(--ink-text);
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .small {
    width: 32px;
    height: 32px;
    font-size: 16px;
  }
</style>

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
    queueJump,
    queueRemove,
    queueSong,
    searchSongs,
    type Account,
    type PlayerState,
    type Playlist,
    type Song,
  } from '../lib/ipc';
  import NowPlayingTile from '../tiles/NowPlayingTile.svelte';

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
    <p class="note" role="status">{query.trim() ? message : note}</p>
    {#if query.trim()}
      {@render songs(results, playSong)}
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
    <span class="label">UP NEXT</span>
    {#if player?.message}<p class="note" role="alert">{player.message}</p>{/if}
    <ul>
      {#each upcoming as { song, index, current }}
        <li>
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
    grid-template-columns: repeat(4, minmax(0, 1fr));
    grid-template-rows: auto minmax(0, 1fr);
    gap: 12px;
  }
  .find,
  .queue {
    grid-column: span 2;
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

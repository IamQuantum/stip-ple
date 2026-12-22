<script lang="ts">
  import { lyrics, lyricsOn, lyricsSet, mediaNext, mediaPrevious, mediaToggle, nowPlaying, onNowPlaying, playerSeek, type Lyrics, type NowPlaying } from '../lib/ipc';
  import { dotRow, dotsForPercent } from '../lib/dots';
  import { lineAt } from '../lib/lyrics';
  import { whileVisible } from '../lib/visible';

  let { onopen }: { onopen?: () => void } = $props();

  let song = $state.raw<NowPlaying | null>(null);
  let since = 0;
  let position = $state(0);
  const row = $derived(dotRow(30, song?.duration ? dotsForPercent((position / song.duration) * 100, 30) : 0));

  const show = (now: NowPlaying | null) => {
    since = Date.now();
    position = now?.position ?? 0;
    song = now;
  };

  $effect(() => {
    const off = onNowPlaying(show);
    nowPlaying().then((now) => now && !song && show(now));
    return () => void off.then((f) => f());
  });

  // one step per dot, and only while the song moves and the Sheet is open
  $effect(() => {
    const now = song;
    if (!now?.playing || !now.duration) return;
    return whileVisible(() => {
      let timer: ReturnType<typeof setTimeout>;
      const step = () => {
        position = now.position + (Date.now() - since) / 1000;
        timer = setTimeout(step, Math.max(1000, (now.duration / 30) * 1000));
      };
      step();
      return () => clearTimeout(timer);
    });
  });

  // one line of lyrics, only when turned on
  let singing = $state(false);
  let lines = $state.raw<Lyrics>([]);
  let line = $state('');
  lyricsOn().then(
    (on) => (singing = !!on),
    () => {},
  );
  const flip = () => lyricsSet((singing = !singing));
  const title = $derived(song?.title);
  const artist = $derived(song?.artist);
  const duration = $derived(song?.duration);
  $effect(() => {
    lines = [];
    if (!singing || !title || !artist || !duration) return;
    const [t, a, d] = [title, artist, duration];
    let current = true;
    let asked = false;
    const stop = whileVisible(() => {
      if (!asked) lyrics(t, a, d).then((l) => current && (lines = l), () => (asked = false));
      asked = true;
      return () => {};
    });
    return () => {
      current = false;
      stop();
    };
  });
  // one step per line, and only while the song moves and the Sheet is open
  $effect(() => {
    const [now, all] = [song, lines];
    line = '';
    if (!now || !all.length) return;
    const from = since;
    return whileVisible(() => {
      let timer: ReturnType<typeof setTimeout>;
      const step = () => {
        const at = now.position + (now.playing ? (Date.now() - from) / 1000 : 0);
        const [text, next] = lineAt(all, at);
        line = text;
        if (now.playing && next !== undefined) timer = setTimeout(step, Math.max(50, (next - at) * 1000));
      };
      step();
      return () => clearTimeout(timer);
    });
  });

  const STEP = 5;
  function click(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    if (song) playerSeek(((e.clientX - r.left) / r.width) * song.duration);
  }
  function key(e: KeyboardEvent) {
    const d = { ArrowRight: STEP, ArrowUp: STEP, ArrowLeft: -STEP, ArrowDown: -STEP }[e.key];
    if (d === undefined || !song) return;
    e.preventDefault();
    playerSeek(Math.min(song.duration, Math.max(0, position + d)));
  }
</script>

{#snippet round(name: string, path: string, onclick: (() => void) | undefined, keys = '', main = false)}
  <button class={{ main }} aria-label={name} title={keys ? `${name} (${keys})` : name} {onclick}>
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width={main ? 2.5 : 2} aria-hidden="true">
      <path d={path} />
    </svg>
  </button>
{/snippet}

{#snippet dots()}
  {#each row as d}<span class="d {d}"></span>{/each}
{/snippet}

<section class="tile">
  <div class="art">
    {#key song?.art}
      {#if song?.art}<img src={song.art} alt="" onerror={(e) => ((e.currentTarget as HTMLElement).style.visibility = 'hidden')} />{/if}
    {/key}
  </div>
  <div class="about">
    <span class="label">NOW PLAYING</span>
    {#if song}
      <span class="dots title" title={song.title}>{song.title}</span>
      <span class="artist">{song.artist}</span>
      {#if singing}<span class="lyric" title={line}>{line}</span>{/if}
      {#if song.own}
        <div
          class="row seek"
          role="slider"
          tabindex="0"
          aria-label="Position"
          aria-valuemin="0"
          aria-valuemax={song.duration}
          aria-valuenow={Math.round(position)}
          onclick={click}
          onkeydown={key}
        >
          {@render dots()}
        </div>
      {:else}
        <div class="row" aria-hidden="true">{@render dots()}</div>
      {/if}
    {:else}
      <span class="dots title">Nothing yet</span>
    {/if}
    <div class="buttons">
      {#if song}
        {@render round('Previous', 'M19 5 9 12l10 7V5zM5 5v14', mediaPrevious, 'Ctrl + ←')}
        {@render round(song.playing ? 'Pause' : 'Play', song.playing ? 'M8 5v14M16 5v14' : 'm7 4 13 8-13 8V4z', mediaToggle, 'Space', true)}
        {@render round('Next', 'm5 5 10 7-10 7V5zM19 5v14', mediaNext, 'Ctrl + →')}
      {/if}
      {#if song}
        <button class={{ main: singing }} aria-label="Lyrics" aria-pressed={singing} title="Lyrics" onclick={flip}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
            <path d="M4 6h16M4 11h11M4 16h16M4 21h8" />
          </svg>
        </button>
      {/if}
      {#if onopen}
        {@render round('Search for a song', 'M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM16 16l4 4', onopen)}
      {/if}
    </div>
  </div>
</section>

<style>
  .tile {
    grid-column: span 2;
    padding: 20px;
    display: flex;
    gap: 18px;
    align-items: center;
  }
  .art {
    width: 120px;
    height: 120px;
    flex-shrink: 0;
    border-radius: 20px;
    overflow: hidden;
    background: radial-gradient(var(--ink-off) 1.6px, transparent 1.8px) 0 0 / 8px 8px var(--ink-chip);
  }
  .art img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .about {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .title {
    font-weight: 900;
    font-size: 30px;
    line-height: 1;
    text-transform: uppercase;
  }
  .title,
  .lyric,
  .artist {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .artist {
    min-height: 16px;
    font-size: 13px;
    color: var(--ink-sub);
  }
  .lyric {
    min-height: 17px;
    font: 500 13px 'Inter', sans-serif;
    color: var(--ink-text);
  }
  .row {
    display: flex;
    gap: 4px;
    margin-top: 4px;
    width: max-content;
  }
  .seek {
    padding: 8px 0;
    margin: -4px 0 -8px;
    cursor: pointer;
    border-radius: 8px;
  }
  .d {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--ink-off);
  }
  .d.on {
    background: var(--ink-text);
  }
  .buttons {
    display: flex;
    gap: 8px;
    margin-top: 4px;
  }
  button {
    width: 44px;
    height: 44px;
    padding: 0;
    border: none;
    border-radius: 50%;
    background: var(--ink-chip);
    color: var(--ink-text);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
  button.main {
    background: var(--ink-text);
    color: var(--ink-card);
  }
</style>

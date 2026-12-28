import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { Theme } from './themes';
import type { Box } from './tiles';

export type TabId = 'home' | 'phone' | 'notes' | 'claude';

export const toggleSheet = (): Promise<void> => invoke('toggle_sheet');
export const hideSheet = (): Promise<void> => invoke('hide_sheet');

export type Meters = { cpu: number; ram: number; battery: number | null; charging: boolean; net_bps: number };
export const readMeters = (): Promise<Meters> => invoke('read_meters');

export type WinDot = { id: number; title: string; app: string; focused: boolean };
/** The window's own icon as a PNG data URL; null when it has none. */
export const windowIcon = (id: number): Promise<string | null> => invoke('window_icon', { id });
export const listWindows = (): Promise<WinDot[]> => invoke('list_windows');
export const focusWindow = (id: number): Promise<void> => invoke('focus_window', { id });
export const onWindows = (cb: (w: WinDot[]) => void) => listen<WinDot[]>('windows', (e) => cb(e.payload));

export type Volume = { level: number; muted: boolean };
export const getVolume = (): Promise<Volume> => invoke('get_volume');
export const setVolume = (level: number): Promise<void> => invoke('set_volume', { level });
export const onVolume = (cb: (v: Volume) => void) => listen<Volume>('volume', (e) => cb(e.payload));

export const getBrightness = (): Promise<number | null> => invoke('get_brightness');
export const setBrightness = (level: number): Promise<void> => invoke('set_brightness', { level });
export const onBrightness = (cb: (level: number) => void) => listen<number>('brightness', (e) => cb(e.payload));

export type Toggle = 'wifi' | 'bluetooth' | 'do-not-disturb' | 'night-light';
export const getToggles = (): Promise<[Toggle, boolean][]> => invoke('get_toggles');
/** Resolves to the state Windows actually reached. */
export const setToggle = (toggle: Toggle, on: boolean): Promise<boolean> => invoke('set_toggle', { toggle, on });
/** The two toggles with a list behind them. */
export type Listed = 'wifi' | 'bluetooth';
/** A Wi-Fi network in reach or a paired Bluetooth device. `known`: connects without a password; `signal`: 1 to 4. */
export type Connection = { name: string; connected: boolean; known: boolean; secured: boolean; signal: number | null };
/** Rejects with a short reason; "location": Windows keeps the networks back until location access is on. */
export const connections = (kind: Listed): Promise<Connection[]> => invoke('connections', { kind });
/** The network or device in use; null for none. */
export const connectedName = (kind: Listed): Promise<string | null> => invoke('connected_name', { kind });
/** Resolves after about 4 seconds, when `connections` has the news. */
export const wifiScan = (): Promise<void> => invoke('wifi_scan');
export const wifiConnect = (name: string): Promise<void> => invoke('wifi_connect', { name });
/** Windows' own panel, for a new network's password or to connect a device. */
export const connectionPanel = (kind: Listed): Promise<void> => invoke('connection_panel', { kind });
/** The bar's network icon: opens the Sheet with the Wi-Fi list, or closes it. */
export const toggleWifi = (): Promise<void> => invoke('toggle_wifi');
/** That icon was clicked; `open`: the Sheet was open already. */
export const onWifiList = (cb: (open: boolean) => void) => listen<boolean>('wifi-list', (e) => cb(e.payload));
/** The Windows key is opening the Sheet. */
export const onGoHome = (cb: () => void) => listen('go-home', cb);
/** Battery percentage, sent when the charger is plugged in. */
export const onCharging = (cb: (level: number) => void) => listen<number>('charging', (e) => cb(e.payload));

export type NetKind = 'wifi' | 'ethernet' | 'none';
export const getNetwork = (): Promise<NetKind> => invoke('get_network');
export const onNetwork = (cb: (n: NetKind) => void) => listen<NetKind>('network', (e) => cb(e.payload));

/** `charging`: the charger is plugged in. `battery`: null on a PC without one. */
export type Power = { battery: number | null; charging: boolean };
export const getPower = (): Promise<Power> => invoke('get_power');
export const onPower = (cb: (p: Power) => void) => listen<Power>('power', (e) => cb(e.payload));

/** One tray icon in the Background apps flyout; `icon` is a PNG data URL. */
export type TrayItem = { id: string; tip: string; icon: string | null };
export type TrayButton = 'left' | 'right' | 'double';
export const trayIcons = (): Promise<TrayItem[]> => invoke('tray_icons');
export const onTray = (cb: (items: TrayItem[]) => void) => listen<TrayItem[]>('tray', (e) => cb(e.payload));
export const trayClick = (id: string, button: TrayButton): Promise<void> => invoke('tray_click', { id, button });
export const toggleTray = (): Promise<void> => invoke('toggle_tray');
export const hideTray = (): Promise<void> => invoke('hide_tray');
export const onTrayOpen = (cb: (open: boolean) => void) => listen<boolean>('tray-open', (e) => cb(e.payload));
/** What the Sheet's window shows: the Sheet itself, the Background apps flyout, or Seek. */
export type PanelMode = 'sheet' | 'tray' | 'seek';
/** The view for `mode` is on the page: the window may be seen now. */
export const panelReady = (mode: PanelMode): Promise<void> => invoke('panel_ready', { mode });
export const onPanelMode = (cb: (m: PanelMode) => void) => listen<PanelMode>('panel-mode', (e) => cb(e.payload));

/** The song on right now, from our player or another app; `own` marks ours. */
export type NowPlaying = {
  own: boolean;
  title: string;
  artist: string;
  art: string | null;
  playing: boolean;
  position: number;
  duration: number;
};
export const nowPlaying = (): Promise<NowPlaying | null> => invoke('now_playing');
export const onNowPlaying = (cb: (n: NowPlaying | null) => void) =>
  listen<NowPlaying | null>('now-playing', (e) => cb(e.payload));
export const mediaToggle = (): Promise<void> => invoke('media_toggle');
export const mediaNext = (): Promise<void> => invoke('media_next');
export const mediaPrevious = (): Promise<void> => invoke('media_previous');

/** `auto`: added by endless play, not by the person. */
export type Song = { id: string; title: string; artist: string; seconds: number; art: string | null; auto?: boolean };
export type Repeat = 'off' | 'all' | 'one';
/** The equalizer in dB for each of its seven bands, and one loudness for all songs. */
export type Shape = { bands: number[]; even: boolean };
/** Our own player: the queue, and which song in it is on (`songs.length` once it has ended). */
export type PlayerState = {
  songs: Song[];
  index: number;
  status: 'idle' | 'loading' | 'playing' | 'paused';
  position: number;
  message: string | null;
  repeat: Repeat;
  endless: boolean;
  volume: number;
  shape: Shape;
  /** Pauses after so many minutes; 0: when the song ends. */
  sleep: number | null;
};
export const searchSongs = (query: string): Promise<Song[]> => invoke('search_songs', { query });
export const playerState = (): Promise<PlayerState> => invoke('player_state');
export const onPlayer = (cb: (s: PlayerState) => void) => listen<PlayerState>('player', (e) => cb(e.payload));
/** Plays a song now and keeps the queue after it. */
export const playSong = (song: Song): Promise<void> => invoke('play_song', { song });
export const queueSong = (song: Song): Promise<void> => invoke('queue_song', { song });
export const queueJump = (index: number): Promise<void> => invoke('queue_jump', { index });
export const queueRemove = (index: number): Promise<void> => invoke('queue_remove', { index });
export const playerSeek = (seconds: number): Promise<void> => invoke('player_seek', { seconds });
export const queueMove = (from: number, to: number): Promise<void> => invoke('queue_move', { from, to });
export const queueShuffle = (): Promise<void> => invoke('queue_shuffle');
export const playerRepeat = (repeat: Repeat): Promise<void> => invoke('player_repeat', { repeat });
export const playerEndless = (on: boolean): Promise<void> => invoke('player_endless', { on });
export const playerVolume = (volume: number): Promise<void> => invoke('player_volume', { volume });
export const playerSleep = (minutes: number | null): Promise<void> => invoke('player_sleep', { minutes });
export const playerShape = (shape: Shape): Promise<void> => invoke('player_shape', { shape });
/** Songs like the one with this id. */
export const similarSongs = (id: string): Promise<Song[]> => invoke('similar_songs', { id });
export const recentSongs = (): Promise<Song[]> => invoke('recent_songs');
export const recentClear = (): Promise<void> => invoke('recent_clear');
/** Replaces the queue. */
export const playList = (songs: Song[], index: number): Promise<void> => invoke('play_list', { songs, index });

/** The person's Google account, for their own YouTube playlists. */
export type Account = 'not-set-up' | 'signed-out' | 'signed-in';
export type Playlist = { id: string; title: string; count: number | null; art: string | null };
export const getAccount = (): Promise<Account> => invoke('account');
export const googleGuide = (): Promise<void> => invoke('google_guide');
/** Opens Google's page in the browser; resolves once the person has signed in there. */
export const googleSignIn = (): Promise<void> => invoke('google_sign_in');
export const googleSignOut = (): Promise<void> => invoke('google_sign_out');
export const getPlaylists = (): Promise<Playlist[]> => invoke('playlists');
export const playlistSongs = (id: string): Promise<Song[]> => invoke('playlist_songs', { id });

/** One search result; `target` is what `seekOpen` and `seekIcon` take. */
export type Hit = { kind: 'app' | 'setting' | 'folder' | 'file'; name: string; detail: string; target: string };
export const seek = (query: string): Promise<Hit[]> => invoke('seek', { query });
/** Opens the result and closes Seek; rejects with the reason when it can't. */
export const seekOpen = (target: string): Promise<void> => invoke('seek_open', { target });
export const seekIcon = (target: string): Promise<string | null> => invoke('seek_icon', { target });
export const toggleSeek = (): Promise<void> => invoke('toggle_seek');
/** The list has more in it than before: ask again. */
export const onSeekReady = (cb: () => void) => listen('seek-ready', cb);

/** A to-do; lists come back open ones first. Every call rejects with a short reason. */
export type Todo = { id: number; text: string; done: boolean };
export const todos = (): Promise<Todo[]> => invoke('todos');
export const todoAdd = (text: string): Promise<Todo[]> => invoke('todo_add', { text });
export const todoSet = (id: number, done: boolean): Promise<Todo[]> => invoke('todo_set', { id, done });
export const todoRemove = (id: number): Promise<Todo[]> => invoke('todo_remove', { id });
export const note = (): Promise<string> => invoke('note');
export const noteSave = (text: string): Promise<void> => invoke('note_save', { text });

/** An item of Windows' clipboard history; `text` is null for a picture. */
export type Clip = { id: string; text: string | null };
/** null: clipboard history is off. */
export const clips = (): Promise<Clip[] | null> => invoke('clips');
/** false: the item is no longer in the history. */
export const clipCopy = (id: string): Promise<boolean> => invoke('clip_copy', { id });
export const clipboardSettings = (): Promise<void> => invoke('clipboard_settings');
/** Closes the Sheet and starts Snipping Tool: a rectangle screenshot, or a screen recording. */
export const capture = (video: boolean): Promise<void> => invoke('capture', { video });

/** The phone as KDE Connect sees it. off: KDE Connect isn't running; away: the phone isn't connected to it. */
export type PhoneState = {
  link: 'off' | 'away' | 'on';
  name: string;
  battery: { level: number; charging: boolean } | null;
  /** The newest four, newest first; `time` is null for what was on the phone already. */
  alerts: { id: string; app: string; text: string; time: string | null }[];
  /** Apps with something new since the Phone tab was last open, newest first. */
  unread: string[];
  /** The newest three things from the phone, newest first; `clip` is text from its clipboard. */
  got: { id: number; name: string; kind: 'picture' | 'text' | 'other' | 'clip'; time: string }[];
  /** KDE Connect sends what is copied on the PC to the phone by itself. */
  sync: boolean;
};
export const phone = (): Promise<PhoneState> => invoke('phone');
export const onPhone = (cb: (s: PhoneState) => void) => listen<PhoneState>('phone', (e) => cb(e.payload));
/** Something new from one of the apps shown, or a call. */
export const onPhoneAlert = (cb: (app: string) => void) => listen<{ app: string }>('phone-alert', (e) => cb(e.payload.app));
/** A few words for the pill about something on its way. */
export const onPhoneTold = (cb: (words: string) => void) => listen<string>('phone-told', (e) => cb(e.payload));
export const phoneSeen = (): Promise<void> => invoke('phone_seen');
/** These reject with a short reason. */
export const phoneRing = (): Promise<void> => invoke('phone_ring');
export const phoneSendFile = (): Promise<void> => invoke('phone_send_file');
export const phoneShareClipboard = (): Promise<void> => invoke('phone_share_clipboard');
/** Closes the Sheet, starts the area picker and sends the picture. */
export const phoneScreenshot = (): Promise<void> => invoke('phone_screenshot');
/** `open` is refused for kind 'other'; a `clip` can only be copied. */
export const phoneGot = (id: number, act: 'copy' | 'open' | 'folder'): Promise<void> => invoke('phone_got', { id, act });

/** Something Claude wants to do; `detail` is all of it. */
export type Ask = { id: string; title: string; detail: string };
export type ChatState = {
  turns: { mine: boolean; text: string }[];
  busy: boolean;
  /** Oldest first; the page shows the first one. */
  asks: Ask[];
  problem: string | null;
  /** The next message goes on with an earlier conversation. */
  earlier: boolean;
};
/** The newer version that is out, or null. Asks GitHub at most once a day. */
export const update = (): Promise<string | null> => invoke('update');
/** Its page in the browser. */
export const updateOpen = (): Promise<void> => invoke('update_open');

export const needsSignIn = (problem: string) => problem.startsWith('Sign in to ');
export const chat = (): Promise<ChatState> => invoke('chat');
/** Sent while the Sheet can be seen; ask `chat` when it opens. */
export const onChat = (cb: (s: ChatState) => void) => listen<ChatState>('chat', (e) => cb(e.payload));
export const chatSend = (text: string): Promise<void> => invoke('chat_send', { text });
export const chatAnswer = (id: string, allow: boolean): Promise<void> => invoke('chat_answer', { id, allow });
export const chatStop = (): Promise<void> => invoke('chat_stop');
export const chatNew = (): Promise<void> => invoke('chat_new');
/** The sign-in of Claude Code or Codex, in its own window. */
export const chatSignIn = (): Promise<void> => invoke('chat_sign_in');
/** With the Sheet closed: Claude asks something, or has answered. */
export const onChatAlert = (cb: (what: 'asks' | 'done') => void) => listen<'asks' | 'done'>('chat-alert', (e) => cb(e.payload));
/** A question is waiting for an answer. */
export const onChatWaiting = (cb: (waiting: boolean) => void) => listen<boolean>('chat-waiting', (e) => cb(e.payload));

/** The chosen Ink's name; empty before one was chosen. */
export const ink = (): Promise<string> => invoke('ink');
/** Kept, and told to both windows. */
export const inkSet = (name: string): Promise<void> => invoke('ink_set', { name });
export const onInk = (cb: (name: string) => void) => listen<string>('ink', (e) => cb(e.payload));

/** Saves a theme as a file in Downloads and shows it there. */
export const themeFile = (name: string, text: string): Promise<void> => invoke('theme_file', { name, text });

export type Place = { name: string; region: string; lat: number; lon: number };
/** Whole degrees Celsius. `at` is the place's own time; `old`: it couldn't be asked for again. */
export type Weather = { place: string; now: number; high: number; low: number; sky: string; at: string; old: boolean };
/** null before a place was chosen. */
export const weather = (): Promise<Weather | null> => invoke('weather');
export const weatherPlaces = (name: string): Promise<Place[]> => invoke('weather_places', { name });
export const weatherSet = (place: Place): Promise<void> => invoke('weather_set', { place });

/** A song's lines with the second each starts at; empty when it has none. */
export type Lyrics = [number, string][];
export const lyrics = (title: string, artist: string, duration: number): Promise<Lyrics> => invoke('lyrics', { title, artist, duration });
export const lyricsOn = (): Promise<boolean> => invoke('lyrics_on');
export const lyricsSet = (on: boolean): Promise<void> => invoke('lyrics_set', { on });
/** Another city was chosen. */
export const onWeatherPlace = (cb: () => void) => listen('weather-place', cb);

export type Shortcut = 'alt-space' | 'ctrl-space' | 'off';
export type SoundStyle = 'soft' | 'tick' | 'pop';
export type Settings = {
  pillSong: boolean;
  pillPhone: boolean;
  pillWeather: boolean;
  pillBattery: boolean;
  tabPhone: boolean;
  tabNotes: boolean;
  tabClaude: boolean;
  /** Who answers there. */
  agent: 'claude' | 'chatgpt';
  mood: boolean;
  sounds: boolean;
  soundStyle: SoundStyle;
  /** 0 to 100 */
  soundVolume: number;
  soundPulses: boolean;
  soundToggles: boolean;
  shortcut: Shortcut;
  /** The Windows key opens the Sheet in place of Start. */
  winKey: boolean;
  updates: boolean;
  phonePictures: boolean;
  /** The first-run setup is still to do. */
  setup: boolean;
  /** Where the tiles are, for the tabs the person arranged. */
  tiles: Partial<Record<TabId, Box[]>>;
  /** Their own themes. */
  inks: Theme[];
};
export const getSettings = (): Promise<Settings> => invoke('settings');
/** Kept, and told to both windows. Rejects with the reason when the shortcut is taken. */
export const setSettings = (settings: Settings): Promise<void> => invoke('settings_set', { settings });
export const onSettings = (cb: (s: Settings) => void) => listen<Settings>('settings', (e) => cb(e.payload));
export const getAutostart = (): Promise<boolean> => invoke('autostart');
/** Resolves with how it is now. */
export const setAutostart = (on: boolean): Promise<boolean> => invoke('autostart_set', { on });
/** Ends stip·ple; the Windows taskbar comes back. */
export const quit = (): Promise<void> => invoke('quit');
export const playClick = (): Promise<void> => invoke('click');

//! The bar's own player: Windows' MediaPlayer fed with songs already on disk. The current and
//! the next song are always loaded together, so one runs into the other without a gap.

use crate::decode;
use crate::dsp::{SHAPE, Shape};
use crate::queue::{Queue, Repeat};
use crate::remember::{self, Saved};
use crate::songs;
use crate::ytdlp::Trouble;
use crate::ytmusic::{self, Song};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use windows::Foundation::{TimeSpan, TypedEventHandler, Uri};
use windows::Media::Core::MediaSource;
use windows::Media::MediaPlaybackType;
use windows::Media::Playback::{
    CurrentMediaPlaybackItemChangedEventArgs, MediaCommandEnablingRule,
    MediaPlaybackCommandManagerNextReceivedEventArgs,
    MediaPlaybackCommandManagerPreviousReceivedEventArgs, MediaPlaybackItem,
    MediaPlaybackItemChangedReason, MediaPlaybackItemFailedEventArgs, MediaPlaybackList,
    MediaPlaybackState, MediaPlayer,
};
use windows::Storage::Streams::RandomAccessStreamReference;
use windows::core::{HSTRING, Ref, Result};

#[derive(Serialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    #[default]
    Idle,
    Loading,
    Playing,
    Paused,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct PlayerState {
    pub songs: Vec<Song>,
    pub index: usize,
    pub status: Status,
    pub position: f64,
    pub message: Option<String>,
    pub repeat: Repeat,
    pub endless: bool,
    /// 0 to 100
    pub volume: u8,
    pub shape: Shape,
    /// Pauses after so many minutes; 0: when the song ends.
    pub sleep: Option<u32>,
}

enum Cmd {
    /// What was on when the app last ended.
    Restore(Saved),
    Play(Song),
    List(Vec<Song>, usize),
    Add(Song),
    Remove(usize),
    Jump(usize),
    Toggle,
    Next,
    Previous,
    Seek(f64),
    Move(usize, usize),
    Shuffle,
    Repeat(Repeat),
    Endless(bool),
    Volume(u8),
    Shape(Shape),
    Sleep(Option<u32>),
    /// The time is up; the number tells an older timer apart.
    Slept(u64),
    /// Songs like the one with this id.
    Similar(String, Vec<Song>),
    /// A song is on disk, or not.
    Fetched(String, std::result::Result<(), Trouble>),
    /// From Windows' player; `load` tells events of an older song list apart.
    Advanced(u64),
    Ended(u64),
    Failed(u64, MediaPlaybackItem),
    Changed(u64),
}

fn seconds(t: TimeSpan) -> f64 {
    t.Duration as f64 / 1e7
}

fn span(s: f64) -> TimeSpan {
    TimeSpan {
        Duration: (s.max(0.0) * 1e7) as i64,
    }
}

/// Loudness is heard in steps of its square, so the middle of the slider sounds like half.
fn loudness(volume: u8) -> f64 {
    (volume.min(100) as f64 / 100.0).powi(2)
}

/// A fade that is heard as soft, not as slow.
const SHORT: Duration = Duration::from_millis(150);

/// The player's volume and the way to it: music that stops or starts all at once clicks.
#[derive(Clone, Default)]
struct Fader {
    /// Counts fades: a newer one ends the one before.
    turn: Arc<AtomicU64>,
    volume: Arc<AtomicU8>,
}

impl Fader {
    fn full(&self) -> f64 {
        loudness(self.volume.load(Ordering::Relaxed))
    }

    /// At once, and ends a fade.
    fn set(&self, p: &MediaPlayer) {
        self.turn.fetch_add(1, Ordering::SeqCst);
        let _ = p.SetVolume(self.full());
    }

    fn change(&self, p: Option<&MediaPlayer>, volume: u8) {
        self.volume.store(volume.min(100), Ordering::Relaxed);
        if let Some(p) = p {
            let _ = p.SetVolume(self.full());
        }
    }

    /// Goes to silence or back. False when a newer fade took over.
    fn walk(&self, p: &MediaPlayer, up: bool, time: Duration) -> bool {
        const STEPS: u32 = 10;
        let turn = self.turn.fetch_add(1, Ordering::SeqCst) + 1;
        for n in 1..=STEPS {
            let part = if up { n } else { STEPS - n } as f64 / STEPS as f64;
            let _ = p.SetVolume(self.full() * part);
            std::thread::sleep(time / STEPS);
            if self.turn.load(Ordering::SeqCst) != turn {
                return false;
            }
        }
        true
    }

    fn play(&self, p: &MediaPlayer) {
        let _ = p.SetVolume(0.0).and_then(|_| p.Play());
        let (me, p) = (self.clone(), p.clone());
        std::thread::spawn(move || me.walk(&p, true, SHORT));
    }

    fn pause(&self, p: &MediaPlayer, time: Duration) {
        let (me, p) = (self.clone(), p.clone());
        std::thread::spawn(move || {
            if me.walk(&p, false, time) {
                let _ = p.Pause();
                let _ = p.SetVolume(me.full());
            }
        });
    }
}

/// How many songs after the current one are fetched in advance.
const AHEAD: usize = 2;

#[derive(PartialEq, Debug)]
enum Step {
    Again(Duration),
    Skip,
    /// Give up until Play is pressed again.
    Stop,
}

/// What to do after a song has failed `tries` times.
fn step(why: &Trouble, tries: u32) -> Step {
    match why {
        Trouble::Song(_) => Step::Skip,
        // about four minutes in all
        Trouble::Connection if tries <= 10 => Step::Again(Duration::from_secs(match tries {
            0 | 1 => 1,
            2 => 5,
            3 => 10,
            _ => 30,
        })),
        Trouble::Connection | Trouble::Busy => Step::Stop,
    }
}

struct Engine {
    tx: Sender<Cmd>,
    notify: Box<dyn Fn(PlayerState) + Send>,
    muted: bool,
    queue: Queue,
    /// Counts song lists given to Windows' player.
    load: u64,
    /// The queue ticket that is loaded or loading.
    ticket: u64,
    player: Option<MediaPlayer>,
    list: Option<MediaPlaybackList>,
    /// The upcoming song that is loaded behind the current one.
    next_id: Option<String>,
    /// The current song plays as soon as it is on disk.
    waiting: bool,
    fetching: HashSet<String>,
    /// Songs that cannot be had, and why.
    bad: HashMap<String, String>,
    tries: HashMap<String, u32>,
    /// No songs are fetched ahead while this ticket's song is on.
    rest: Option<u64>,
    /// The loaded song has been heard: from here on a pause is a real one.
    started: bool,
    want_playing: bool,
    /// Where to start the current song, in seconds.
    resume_at: f64,
    message: Option<String>,
    endless: bool,
    fader: Fader,
    sleep: Option<u32>,
    /// Counts sleep timers.
    timer: u64,
    /// The song and ticket similar songs were last asked for: once each is enough.
    asked: Option<(String, u64)>,
}

impl Engine {
    fn position(&self) -> f64 {
        let live = || {
            self.list
                .as_ref()
                .and(self.player.as_ref())?
                .PlaybackSession()
                .ok()?
                .Position()
                .ok()
        };
        live().map(seconds).unwrap_or(self.resume_at)
    }

    /// Windows also reports a pause when a song has simply finished.
    fn at_end(&self) -> bool {
        let length = || {
            self.player
                .as_ref()?
                .PlaybackSession()
                .ok()?
                .NaturalDuration()
                .ok()
        };
        length().is_some_and(|d| seconds(d) - self.position() < 0.5)
    }

    fn status(&self) -> Status {
        if self.queue.current().is_none() {
            return Status::Idle;
        }
        if !self.want_playing {
            return Status::Paused;
        }
        if self.sounds() {
            Status::Playing
        } else {
            Status::Loading
        }
    }

    fn tell(&self) {
        (self.notify)(PlayerState {
            songs: self.queue.songs.clone(),
            index: self.queue.index,
            status: self.status(),
            position: self.position(),
            message: self.message.clone(),
            repeat: self.queue.repeat,
            endless: self.endless,
            volume: self.fader.volume.load(Ordering::Relaxed),
            shape: *SHAPE.lock().unwrap(),
            sleep: self.sleep,
        });
    }

    /// Endless play: asks for songs like the last one before the queue runs out.
    fn top_up(&mut self) {
        if !self.endless || !self.want_playing || !self.queue.short(AHEAD) {
            return;
        }
        let Some(last) = self.queue.songs.last() else {
            return;
        };
        let ask = (last.id.clone(), self.queue.ticket());
        if self.asked.as_ref() == Some(&ask) {
            return;
        }
        self.asked = Some(ask.clone());
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            // without an answer the next song asks again
            let songs = ytmusic::similar(&ask.0).unwrap_or_default();
            let _ = tx.send(Cmd::Similar(ask.0, songs));
        });
    }

    fn pause(&mut self, fade: Duration) {
        self.want_playing = false;
        self.sleep = None;
        if let (Some(p), Some(_)) = (&self.player, &self.list) {
            self.fader.pause(p, fade);
        }
    }

    fn sounds(&self) -> bool {
        let state = || {
            self.list
                .as_ref()
                .and(self.player.as_ref())?
                .PlaybackSession()
                .ok()?
                .PlaybackState()
                .ok()
        };
        state() == Some(MediaPlaybackState::Playing)
    }

    fn fetch(&mut self, id: &str, wait: Duration) {
        if !self.fetching.insert(id.into()) {
            return;
        }
        let (tx, id) = (self.tx.clone(), id.to_string());
        std::thread::spawn(move || {
            std::thread::sleep(wait);
            let got = songs::fetch(&id);
            let _ = tx.send(Cmd::Fetched(id, got));
        });
    }

    /// Silences the old song and readies the current one; closes the player at the end.
    fn load_current(&mut self) {
        self.load += 1;
        self.ticket = self.queue.ticket();
        self.next_id = None;
        self.started = false;
        let sounds = self.sounds();
        self.list = None;
        if let Some(p) = &self.player {
            if sounds {
                self.fader.walk(p, false, SHORT);
            }
            let _ = p.Pause();
            let _ = p.SetSource(None);
        }
        self.waiting = self.queue.current().is_some();
        if let Some(song) = self.queue.current() {
            self.tries.remove(&song.id);
        } else {
            if let Some(p) = self.player.take() {
                let _ = p.Close();
            }
            self.resume_at = 0.0;
        }
    }

    /// Starts the current song when it is there, and fetches what is missing: the current song
    /// first, then the ones after it, one at a time.
    fn prepare(&mut self) {
        while self.waiting
            && let Some(id) = self.queue.current().map(|s| s.id.clone())
        {
            if let Some(why) = self.bad.get(&id).cloned() {
                self.leave(why);
            } else if songs::ready(&id) {
                self.waiting = false;
                if let Err(e) = self.start() {
                    self.broken(&id, e.message());
                }
            } else {
                self.fetch(&id, Duration::ZERO);
                return;
            }
        }
        if self.rest == Some(self.ticket) || !self.want_playing && self.list.is_none() {
            return; // nothing is wanted yet: a queue from last time, or one that gave up
        }
        let missing = |s: &&Song| !self.bad.contains_key(&s.id) && !songs::ready(&s.id);
        let next = self.queue.ahead(AHEAD).find(missing);
        if let Some(id) = next.map(|s| s.id.clone())
            && self.fetching.is_empty()
        {
            self.fetch(&id, Duration::ZERO);
        }
    }

    /// Goes on to the next song, or stops when too many failed in a row.
    fn leave(&mut self, why: String) {
        let title = self.queue.current().map(|s| s.title.clone());
        self.message = Some(format!("Skipped {}: {why}", title.unwrap_or_default()));
        if self.queue.skip() {
            self.resume_at = 0.0;
            self.load_current();
        } else {
            self.stop(why);
        }
    }

    fn stop(&mut self, why: String) {
        self.message = Some(why);
        self.want_playing = false;
        self.waiting = false;
        self.list = None;
        self.next_id = None;
    }

    /// Windows cannot play the file: fetch it once more, then count the song as bad.
    fn broken(&mut self, id: &str, why: String) {
        let tries = self.tries.entry(id.into()).or_default();
        *tries += 1;
        if *tries > 1 {
            self.bad.insert(id.into(), why);
        }
        self.list = None;
        self.next_id = None;
        if let Some(p) = &self.player {
            let _ = p.SetSource(None);
        }
        let _ = std::fs::remove_file(songs::path(id));
        self.waiting = true;
    }

    fn fetched(&mut self, id: String, got: std::result::Result<(), Trouble>) {
        self.fetching.remove(&id);
        let current = self.waiting && self.queue.current().is_some_and(|s| s.id == id);
        let Err(why) = got else {
            self.tries.remove(&id);
            return;
        };
        let tries = self.tries.entry(id.clone()).or_default();
        *tries += 1;
        match step(&why, *tries) {
            Step::Again(wait) => {
                if current {
                    self.message = Some("Waiting for the connection…".into());
                }
                if current || self.queue.ahead(AHEAD).any(|s| s.id == id) {
                    self.fetch(&id, wait);
                }
            }
            Step::Skip => {
                let Trouble::Song(why) = why else { return };
                self.bad.insert(id, why);
            }
            Step::Stop => {
                self.rest = Some(self.ticket); // asked for again when its turn comes
                if current {
                    self.stop(match why {
                        Trouble::Busy => "YouTube wants a break. Try again later".into(),
                        _ => "No connection to YouTube".into(),
                    });
                }
            }
        }
    }

    /// Keeps the song after the current one loaded, whatever was done to the queue.
    fn sync_next(&mut self) {
        let Some(list) = &self.list else { return };
        let ready = |s: &&Song| songs::ready(&s.id);
        let stops = self.sleep == Some(0);
        let upcoming = self.queue.upcoming().filter(|s| !stops && ready(s));
        let upcoming = upcoming.cloned();
        if upcoming.as_ref().map(|s| &s.id) == self.next_id.as_ref() {
            return;
        }
        let Ok(items) = list.Items() else { return };
        while items.Size().is_ok_and(|n| n > 1) && items.RemoveAtEnd().is_ok() {}
        self.next_id = upcoming.as_ref().map(|s| s.id.clone());
        if let Some(song) = upcoming
            && let Ok(item) = Self::item(&song)
        {
            let _ = items.Append(&item);
        }
    }

    /// Keeps the files of the songs around the current one.
    fn tidy(&self) {
        let from = self.queue.index.saturating_sub(1);
        let near = self.queue.songs.iter().skip(from).take(2);
        let ids: Vec<&str> = near
            .chain(self.queue.ahead(AHEAD))
            .map(|s| s.id.as_str())
            .chain(self.fetching.iter().map(String::as_str))
            .collect();
        songs::keep_only(&ids);
    }

    fn item(song: &Song) -> Result<MediaPlaybackItem> {
        let path = songs::path(&song.id);
        // without our own reader there is no equalizer, but there is music
        let source = decode::source(&path, songs::level(&song.id)).or_else(|_| {
            MediaSource::CreateFromUri(&Uri::CreateUri(&HSTRING::from(path.as_path()))?)
        })?;
        let item = MediaPlaybackItem::Create(&source)?;
        let show = item.GetDisplayProperties()?;
        show.SetType(MediaPlaybackType::Music)?;
        let music = show.MusicProperties()?;
        music.SetTitle(&HSTRING::from(&song.title))?;
        music.SetArtist(&HSTRING::from(&song.artist))?;
        if let Some(art) = &song.art {
            let uri = Uri::CreateUri(&HSTRING::from(art))?;
            show.SetThumbnail(&RandomAccessStreamReference::CreateFromUri(&uri)?)?;
        }
        item.ApplyDisplayProperties(&show)?;
        Ok(item)
    }

    fn new_player(&self) -> Result<MediaPlayer> {
        let p = MediaPlayer::new()?;
        p.SetIsMuted(self.muted)?;
        p.SetRealTimePlayback(true)?; // a change of the equalizer is heard sooner
        // Next and Previous on the keyboard follow our queue, not the two loaded songs
        let keys = p.CommandManager()?;
        keys.NextBehavior()?
            .SetEnablingRule(MediaCommandEnablingRule::Always)?;
        keys.PreviousBehavior()?
            .SetEnablingRule(MediaCommandEnablingRule::Always)?;
        let tx = self.tx.clone();
        keys.NextReceived(&TypedEventHandler::new(
            move |_, a: Ref<MediaPlaybackCommandManagerNextReceivedEventArgs>| {
                let _ = tx.send(Cmd::Next);
                a.ok()?.SetHandled(true)
            },
        ))?;
        let tx = self.tx.clone();
        keys.PreviousReceived(&TypedEventHandler::new(
            move |_, a: Ref<MediaPlaybackCommandManagerPreviousReceivedEventArgs>| {
                let _ = tx.send(Cmd::Previous);
                a.ok()?.SetHandled(true)
            },
        ))?;
        Ok(p)
    }

    fn start(&mut self) -> Result<()> {
        let Some(song) = self.queue.current().cloned() else {
            return Ok(());
        };
        if self.player.is_none() {
            self.player = Some(self.new_player()?);
        }
        let p = self.player.clone().unwrap();
        let list = MediaPlaybackList::new()?;
        list.Items()?.Append(&Self::item(&song)?)?;

        let load = self.load;
        let tx = self.tx.clone();
        list.CurrentItemChanged(&TypedEventHandler::new(
            move |_, a: Ref<CurrentMediaPlaybackItemChangedEventArgs>| {
                let a = a.ok()?;
                if a.Reason()? == MediaPlaybackItemChangedReason::EndOfStream && a.NewItem().is_ok()
                {
                    let _ = tx.send(Cmd::Advanced(load));
                }
                Ok(())
            },
        ))?;
        let tx = self.tx.clone();
        list.ItemFailed(&TypedEventHandler::new(
            move |_, a: Ref<MediaPlaybackItemFailedEventArgs>| {
                let _ = tx.send(Cmd::Failed(load, a.ok()?.Item()?));
                Ok(())
            },
        ))?;
        p.SetSource(&list)?;
        let tx = self.tx.clone();
        p.MediaEnded(&TypedEventHandler::new(move |_, _| {
            let _ = tx.send(Cmd::Ended(load));
            Ok(())
        }))?;
        let session = p.PlaybackSession()?;
        let tx = self.tx.clone();
        session.PlaybackStateChanged(&TypedEventHandler::new(move |_, _| {
            let _ = tx.send(Cmd::Changed(load));
            Ok(())
        }))?;
        if self.resume_at > 0.0 {
            session.SetPosition(span(self.resume_at))?;
            self.resume_at = 0.0;
        }
        self.list = Some(list);
        self.fader.set(&p);
        if self.want_playing { p.Play() } else { Ok(()) }
    }

    fn handle(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Restore(s) => {
                self.queue.replace(Vec::new(), s.index);
                self.queue.songs = s.songs;
                self.queue.repeat = s.repeat;
                self.ticket = self.queue.ticket(); // nothing is loaded before Play
                self.resume_at = s.position;
                self.endless = s.endless;
                self.fader.change(None, s.volume);
                *SHAPE.lock().unwrap() = s.shape.checked();
            }
            Cmd::Move(from, to) => self.queue.shift(from, to),
            Cmd::Shuffle => self.queue.shuffle(),
            Cmd::Repeat(repeat) => self.queue.set_repeat(repeat),
            Cmd::Endless(on) => {
                self.endless = on;
                self.asked = None;
                if !on {
                    self.queue.drop_auto();
                }
            }
            Cmd::Volume(volume) => self.fader.change(self.player.as_ref(), volume),
            Cmd::Shape(shape) => *SHAPE.lock().unwrap() = shape.checked(),
            Cmd::Sleep(minutes) => {
                self.sleep = minutes;
                self.timer += 1;
                if let Some(m) = minutes.filter(|m| *m > 0) {
                    let (tx, timer) = (self.tx.clone(), self.timer);
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_secs(m as u64 * 60));
                        let _ = tx.send(Cmd::Slept(timer));
                    });
                }
            }
            Cmd::Slept(timer) if timer == self.timer && self.sleep.is_some() => {
                self.pause(Duration::from_secs(4))
            }
            Cmd::Slept(_) => return,
            Cmd::Similar(id, songs) => {
                let last = self.queue.songs.last().map(|s| &s.id);
                if self.endless && self.queue.short(AHEAD) && last == Some(&id) {
                    self.queue.extend(songs);
                }
            }
            Cmd::Play(song) => {
                self.queue.play_now(song);
                self.want_playing = true;
            }
            Cmd::List(songs, index) => {
                self.queue.replace(songs, index);
                self.want_playing = true;
            }
            Cmd::Add(song) => {
                let idle = self.queue.current().is_none();
                self.queue.add(song);
                self.want_playing |= idle;
            }
            Cmd::Remove(i) => self.queue.remove(i),
            Cmd::Jump(i) => {
                self.queue.jump(i);
                self.want_playing = true;
            }
            Cmd::Toggle => {
                self.want_playing = !self.want_playing;
                match (&self.player, &self.list) {
                    (Some(p), Some(_)) => {
                        if self.want_playing {
                            self.fader.play(p);
                        } else {
                            self.fader.pause(p, SHORT);
                        }
                    }
                    // stopped after errors: try again
                    _ if self.want_playing && !self.waiting => {
                        self.message = None;
                        self.rest = None;
                        self.bad.clear();
                        self.load_current();
                    }
                    _ => {}
                }
            }
            Cmd::Next => {
                self.queue.next();
                self.want_playing = true;
            }
            Cmd::Previous => {
                if self.position() > 3.0 || self.queue.index == 0 {
                    return self.handle(Cmd::Seek(0.0));
                }
                self.queue.previous();
                self.want_playing = true;
            }
            Cmd::Seek(to) => match (&self.player, &self.list) {
                (Some(p), Some(_)) => {
                    let _ = p.PlaybackSession().and_then(|s| s.SetPosition(span(to)));
                }
                _ => self.resume_at = to.max(0.0),
            },
            Cmd::Fetched(id, got) => self.fetched(id, got),
            Cmd::Advanced(load) if load == self.load => {
                self.queue.ended();
                self.ticket = self.queue.ticket(); // already playing: nothing to load
                self.next_id = None;
                self.want_playing = true;
                if let Some(list) = &self.list {
                    let _ = list.Items().and_then(|i| i.RemoveAt(0));
                }
                if self.sleep == Some(0) {
                    self.pause(SHORT); // set too late to take the next song out
                }
            }
            Cmd::Ended(load) if load == self.load => {
                self.queue.ended();
                self.want_playing = true;
                if self.sleep == Some(0) {
                    self.pause(SHORT);
                }
            }
            Cmd::Failed(load, item) if load == self.load => {
                let first = self
                    .list
                    .as_ref()
                    .and_then(|l| l.Items().ok()?.GetAt(0).ok());
                // the song behind it is looked at when its turn comes
                if first.as_ref() == Some(&item)
                    && let Some(id) = self.queue.current().map(|s| s.id.clone())
                {
                    self.resume_at = self.position();
                    self.load += 1;
                    self.broken(&id, "Windows can't play it".into());
                }
            }
            Cmd::Changed(load) if load == self.load => {
                let state = self
                    .player
                    .as_ref()
                    .and_then(|p| p.PlaybackSession().ok()?.PlaybackState().ok());
                match state {
                    Some(MediaPlaybackState::Playing) => {
                        self.want_playing = true;
                        self.started = true;
                        self.queue.played();
                        self.message = None;
                    }
                    // paused from the keyboard or Windows' own controls
                    Some(MediaPlaybackState::Paused) if self.started && !self.at_end() => {
                        self.want_playing = false;
                    }
                    _ => {}
                }
            }
            Cmd::Advanced(_) | Cmd::Ended(_) | Cmd::Failed(..) | Cmd::Changed(_) => return,
        }
        if self.queue.ticket() != self.ticket {
            self.resume_at = 0.0;
            self.load_current();
            self.tidy();
        }
        self.top_up();
        self.prepare();
        self.sync_next();
        self.tell();
    }
}

fn spawn(muted: bool, notify: Box<dyn Fn(PlayerState) + Send>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let own = tx.clone();
    std::thread::spawn(move || {
        let mut engine = Engine {
            tx: own,
            notify,
            muted,
            queue: Queue::default(),
            load: 0,
            ticket: 0,
            player: None,
            list: None,
            next_id: None,
            waiting: false,
            fetching: HashSet::new(),
            bad: HashMap::new(),
            tries: HashMap::new(),
            rest: None,
            started: false,
            want_playing: false,
            resume_at: 0.0,
            message: None,
            endless: false,
            fader: Fader {
                volume: Arc::new(100.into()),
                ..Default::default()
            },
            sleep: None,
            timer: 0,
            asked: None,
        };
        for cmd in rx {
            engine.handle(cmd);
        }
    });
    tx
}

static PLAYER: OnceLock<Sender<Cmd>> = OnceLock::new();
static STATE: Mutex<Option<(PlayerState, Instant)>> = Mutex::new(None);

/// The latest state, with the position moved on to now.
pub fn state() -> PlayerState {
    match &*STATE.lock().unwrap() {
        Some((s, at)) => {
            let mut s = s.clone();
            if s.status == Status::Playing {
                s.position += at.elapsed().as_secs_f64();
            }
            s
        }
        None => PlayerState::default(),
    }
}

/// The player's thread; it starts with the queue of the last run, paused.
fn engine(app: &AppHandle) -> &'static Sender<Cmd> {
    PLAYER.get_or_init(|| {
        let app = app.clone();
        let tx = spawn(
            // for silent checks of the real app
            std::env::var_os("STIP_PLE_MUTED").is_some(),
            Box::new(move |s| {
                *STATE.lock().unwrap() = Some((s.clone(), Instant::now()));
                remember::note(s.clone());
                let _ = app.emit("player", s);
                crate::now_playing::refresh();
            }),
        );
        let _ = tx.send(Cmd::Restore(remember::load()));
        tx
    })
}

pub fn start(app: &AppHandle) {
    engine(app);
}

fn send(app: &AppHandle, cmd: Cmd) {
    let _ = engine(app).send(cmd);
}

#[tauri::command]
pub fn player_state() -> PlayerState {
    state()
}

#[tauri::command]
pub fn play_song(app: AppHandle, song: Song) {
    send(&app, Cmd::Play(song));
}

#[tauri::command]
pub fn play_list(app: AppHandle, songs: Vec<Song>, index: usize) {
    send(&app, Cmd::List(songs, index));
}

#[tauri::command]
pub fn queue_song(app: AppHandle, song: Song) {
    send(&app, Cmd::Add(song));
}

#[tauri::command]
pub fn queue_remove(app: AppHandle, index: usize) {
    send(&app, Cmd::Remove(index));
}

#[tauri::command]
pub fn queue_jump(app: AppHandle, index: usize) {
    send(&app, Cmd::Jump(index));
}

#[tauri::command]
pub fn player_toggle(app: AppHandle) {
    send(&app, Cmd::Toggle);
}

#[tauri::command]
pub fn player_next(app: AppHandle) {
    send(&app, Cmd::Next);
}

#[tauri::command]
pub fn player_previous(app: AppHandle) {
    send(&app, Cmd::Previous);
}

#[tauri::command]
pub fn player_seek(app: AppHandle, seconds: f64) {
    send(&app, Cmd::Seek(seconds));
}

#[tauri::command]
pub fn queue_move(app: AppHandle, from: usize, to: usize) {
    send(&app, Cmd::Move(from, to));
}

#[tauri::command]
pub fn queue_shuffle(app: AppHandle) {
    send(&app, Cmd::Shuffle);
}

#[tauri::command]
pub fn player_repeat(app: AppHandle, repeat: Repeat) {
    send(&app, Cmd::Repeat(repeat));
}

#[tauri::command]
pub fn player_endless(app: AppHandle, on: bool) {
    send(&app, Cmd::Endless(on));
}

#[tauri::command]
pub fn player_volume(app: AppHandle, volume: u8) {
    send(&app, Cmd::Volume(volume));
}

#[tauri::command]
pub fn player_shape(app: AppHandle, shape: Shape) {
    send(&app, Cmd::Shape(shape));
}

/// Pauses after so many minutes, or when the song ends (0); None turns it off.
#[tauri::command]
pub fn player_sleep(app: AppHandle, minutes: Option<u32>) {
    send(&app, Cmd::Sleep(minutes));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bad_connection_waits_and_a_bad_song_is_skipped() {
        let bad = Trouble::Song("x".into());
        assert_eq!(step(&bad, 1), Step::Skip);
        let offline = Trouble::Connection;
        assert!((1..=10).all(|n| matches!(step(&offline, n), Step::Again(_))));
        assert_eq!(step(&offline, 11), Step::Stop);
        assert_eq!(step(&Trouble::Busy, 1), Step::Stop);
    }

    #[test]
    #[ignore = "needs the internet and a sound device; plays muted"]
    fn live_gapless() {
        let song = |id: &str, seconds| Song {
            id: id.into(),
            title: id.into(),
            artist: String::new(),
            seconds,
            art: None,
            auto: false,
        };
        let (out, states) = channel();
        let tx = spawn(
            true,
            Box::new(move |s| {
                let _ = out.send(s);
            }),
        );
        let until = |what: &str, ok: &dyn Fn(&PlayerState) -> bool| {
            let start = Instant::now();
            loop {
                let s = states
                    .recv_timeout(Duration::from_secs(40))
                    .unwrap_or_else(|_| panic!("waiting for {what}"));
                eprintln!(
                    "{:>5} ms {} {:?} {:.2} {:?}",
                    start.elapsed().as_millis(),
                    s.index,
                    s.status,
                    s.position,
                    s.message
                );
                if ok(&s) {
                    return start.elapsed();
                }
            }
        };
        tx.send(Cmd::List(
            vec![song("khnokW3Mw24", 338), song("ZFZM6jDTWd4", 545)],
            0,
        ))
        .unwrap();
        until("the first song", &|s| s.status == Status::Playing);
        let start = Instant::now();
        while !songs::ready("ZFZM6jDTWd4") {
            assert!(
                start.elapsed() < Duration::from_secs(60),
                "the next song never came"
            );
            std::thread::sleep(Duration::from_millis(100));
        }
        std::thread::sleep(Duration::from_secs(1)); // Windows opens it
        tx.send(Cmd::Seek(333.6)).unwrap();
        let took = until("the second song", &|s| {
            s.index == 1 && s.status == Status::Playing
        });
        assert!(
            took < Duration::from_millis(5500),
            "4 s were left, the change came after {took:?}"
        );
        tx.send(Cmd::Toggle).unwrap();
        until("a pause", &|s| s.status == Status::Paused);
        tx.send(Cmd::Next).unwrap();
        until("the end", &|s| s.status == Status::Idle);
    }

    #[test]
    #[ignore = "needs the internet and a sound device; plays muted"]
    fn live_continues_where_it_was() {
        let (out, states) = channel();
        let tx = spawn(
            true,
            Box::new(move |s| {
                let _ = out.send(s);
            }),
        );
        let song = Song {
            id: "khnokW3Mw24".into(),
            title: "x".into(),
            artist: String::new(),
            seconds: 338,
            art: None,
            auto: false,
        };
        tx.send(Cmd::Play(song)).unwrap();
        tx.send(Cmd::Seek(100.0)).unwrap(); // before the song is there
        loop {
            let s = states.recv_timeout(Duration::from_secs(40)).unwrap();
            if s.status == Status::Playing {
                assert!((99.0..103.0).contains(&s.position), "{}", s.position);
                return;
            }
        }
    }

    #[test]
    #[ignore = "needs the internet and a sound device; plays muted"]
    fn live_a_restored_queue_waits_then_never_ends() {
        let (out, states) = channel();
        let tx = spawn(
            true,
            Box::new(move |s| {
                let _ = out.send(s);
            }),
        );
        let song = Song {
            id: "khnokW3Mw24".into(),
            title: "x".into(),
            artist: String::new(),
            seconds: 338,
            art: None,
            auto: false,
        };
        tx.send(Cmd::Restore(Saved {
            songs: vec![song],
            position: 330.0,
            volume: 50,
            ..Default::default()
        }))
        .unwrap();
        let s = states.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!((s.status, s.position), (Status::Paused, 330.0));
        // nothing is asked for before Play
        assert!(states.recv_timeout(Duration::from_secs(3)).is_err());
        let until = |ok: &dyn Fn(&PlayerState) -> bool| {
            loop {
                let s = states.recv_timeout(Duration::from_secs(60)).unwrap();
                eprintln!(
                    "{} of {} {:?} {:.1}",
                    s.index,
                    s.songs.len(),
                    s.status,
                    s.position
                );
                if ok(&s) {
                    return s;
                }
            }
        };
        tx.send(Cmd::Toggle).unwrap();
        let s = until(&|s| s.status == Status::Playing);
        assert!(s.position >= 329.0, "{}", s.position);
        let s = until(&|s| s.index == 1 && s.status == Status::Playing);
        assert!(s.songs.len() > 5 && s.songs[1].auto);
        // the end of the song stops it, on the next one
        tx.send(Cmd::Sleep(Some(0))).unwrap();
        let length = s.songs[1].seconds as f64;
        tx.send(Cmd::Seek(length - 4.0)).unwrap();
        let s = until(&|s| s.index == 2 && s.sleep.is_none());
        assert_eq!(s.status, Status::Paused);
        std::thread::sleep(Duration::from_secs(3));
        assert!(states.try_iter().all(|s| s.status == Status::Paused));
    }

    #[test]
    #[ignore = "needs the internet and a sound device; plays muted"]
    fn live_next_songs_are_ready() {
        let song = |id: &str| Song {
            id: id.into(),
            title: id.into(),
            artist: String::new(),
            seconds: 300,
            art: None,
            auto: false,
        };
        let (out, states) = channel();
        let tx = spawn(
            true,
            Box::new(move |s| {
                let _ = out.send(s);
            }),
        );
        let ids = ["khnokW3Mw24", "ZFZM6jDTWd4", "Jb6gcoR266U"];
        tx.send(Cmd::List(ids.map(song).to_vec(), 0)).unwrap();
        let playing = |index: usize| {
            let start = Instant::now();
            loop {
                let s = states.recv_timeout(Duration::from_secs(40)).unwrap();
                assert!(s.message.is_none(), "{:?}", s.message);
                if s.index == index && s.status == Status::Playing {
                    return start.elapsed();
                }
            }
        };
        println!("first song after {:?}", playing(0));
        let start = Instant::now();
        while !ids.iter().all(|id| songs::ready(id)) {
            assert!(
                start.elapsed() < Duration::from_secs(60),
                "the next two never came"
            );
            std::thread::sleep(Duration::from_millis(100));
        }
        println!("next two on disk after {:?}", start.elapsed());
        for index in [1, 2] {
            tx.send(Cmd::Next).unwrap();
            let took = playing(index);
            println!("Next took {took:?}");
            assert!(took < Duration::from_secs(1));
        }
    }
}

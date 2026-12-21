//! The bar's own player: Windows' MediaPlayer fed with YouTube Music links. The current and the
//! next song are always loaded together, so one runs into the other without a gap.

use crate::queue::{OnFail, Queue};
use crate::ytdlp;
use crate::ytmusic::Song;
use serde::Serialize;
use std::net::ToSocketAddrs;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, OnceLock};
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
}

enum Cmd {
    Play(Song),
    List(Vec<Song>, usize),
    Add(Song),
    Remove(usize),
    Jump(usize),
    Toggle,
    Next,
    Previous,
    Seek(f64),
    /// A link arrived for the song asked for in that load.
    Linked {
        load: u64,
        id: String,
        next: bool,
        link: std::result::Result<String, String>,
    },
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

/// Each song sits on its own server, and the first lookup of a new name can fail. Windows'
/// player gives up on that at once, so look the name up here first; Windows remembers it.
fn find_server(link: &str) {
    let Some(host) = link.split('/').nth(2) else {
        return;
    };
    for _ in 0..6 {
        if (host, 443).to_socket_addrs().is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(400));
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
    /// The upcoming song already asked for, so it is fetched once.
    next_id: Option<String>,
    /// Fetches of the upcoming song that failed.
    next_failures: u32,
    /// The loaded song has been heard: from here on a pause is a real one.
    started: bool,
    want_playing: bool,
    /// Where to continue after a fresh link, in seconds.
    resume_at: f64,
    message: Option<String>,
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
        let state = || {
            self.list
                .as_ref()
                .and(self.player.as_ref())?
                .PlaybackSession()
                .ok()?
                .PlaybackState()
                .ok()
        };
        if state() == Some(MediaPlaybackState::Playing) {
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
        });
    }

    fn fetch(&self, song: &Song, next: bool) {
        let (tx, load, id) = (self.tx.clone(), self.load, song.id.clone());
        std::thread::spawn(move || {
            let link = ytdlp::resolve(&id);
            if let Ok(link) = &link {
                find_server(link);
            }
            let _ = tx.send(Cmd::Linked {
                load,
                id,
                next,
                link,
            });
        });
    }

    /// Silences the old song and asks for the current one's link; closes the player at the end.
    fn load_current(&mut self) {
        self.load += 1;
        self.ticket = self.queue.ticket();
        self.next_id = None;
        self.next_failures = 0;
        self.started = false;
        self.list = None;
        if let Some(p) = &self.player {
            let _ = p.Pause();
            let _ = p.SetSource(None);
        }
        match self.queue.current() {
            Some(song) => self.fetch(song, false),
            None => {
                if let Some(p) = self.player.take() {
                    let _ = p.Close();
                }
                self.resume_at = 0.0;
            }
        }
    }

    /// Keeps the song after the current one loaded, whatever was done to the queue.
    fn sync_next(&mut self) {
        let Some(list) = &self.list else { return };
        let upcoming = self.queue.upcoming().cloned();
        if upcoming.as_ref().map(|s| &s.id) == self.next_id.as_ref() {
            return;
        }
        if let Ok(items) = list.Items() {
            while items.Size().is_ok_and(|n| n > 1) && items.RemoveAtEnd().is_ok() {}
        }
        self.next_id = upcoming.as_ref().map(|s| s.id.clone());
        if let Some(song) = upcoming {
            self.fetch(&song, true);
        }
    }

    /// Asks for the upcoming song again, twice at most; after that it loads when its turn comes.
    fn next_failed(&mut self) {
        self.next_failures += 1;
        if self.next_failures <= 2 {
            self.next_id = None;
        }
    }

    fn item(song: &Song, link: &str) -> Result<MediaPlaybackItem> {
        let source = MediaSource::CreateFromUri(&Uri::CreateUri(&HSTRING::from(link))?)?;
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

    fn start(&mut self, link: &str) -> Result<()> {
        let Some(song) = self.queue.current().cloned() else {
            return Ok(());
        };
        if self.player.is_none() {
            self.player = Some(self.new_player()?);
        }
        let p = self.player.clone().unwrap();
        let list = MediaPlaybackList::new()?;
        list.Items()?.Append(&Self::item(&song, link)?)?;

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
        if self.want_playing { p.Play() } else { Ok(()) }
    }

    fn current_failed(&mut self, why: String) {
        let at = self.position();
        match self.queue.failed() {
            OnFail::Retry => {
                self.resume_at = at.max(self.resume_at);
                self.load_current();
            }
            OnFail::Skip => {
                let title = self
                    .queue
                    .current()
                    .map(|s| s.title.clone())
                    .unwrap_or_default();
                self.message = Some(format!("Skipped {title}: {why}"));
                self.queue.next();
            }
            OnFail::Stop => {
                self.message = Some(why);
                self.want_playing = false;
                self.list = None;
                self.next_id = None;
            }
        }
    }

    fn handle(&mut self, cmd: Cmd) {
        match cmd {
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
                        let _ = if self.want_playing {
                            p.Play()
                        } else {
                            p.Pause()
                        };
                    }
                    // stopped after errors: try again
                    _ if self.want_playing && self.message.take().is_some() => self.load_current(),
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
            Cmd::Linked { load, .. } if load != self.load => return,
            Cmd::Linked {
                next: false, link, ..
            } => match link.and_then(|l| self.start(&l).map_err(|e| e.message())) {
                Ok(()) => {}
                Err(why) => self.current_failed(why),
            },
            Cmd::Linked {
                next: true,
                id,
                link,
                ..
            } => {
                match (&self.list, self.queue.upcoming(), link) {
                    (Some(list), Some(song), Ok(link)) if song.id == id => {
                        if let (Ok(items), Ok(item)) = (list.Items(), Self::item(song, &link))
                            && items.Size().is_ok_and(|n| n == 1)
                        {
                            let _ = items.Append(&item);
                        }
                        return;
                    }
                    (Some(_), Some(song), Err(_)) if song.id == id => self.next_failed(),
                    _ => return, // the queue changed meanwhile
                }
            }
            Cmd::Advanced(load) if load == self.load => {
                self.queue.next();
                self.ticket = self.queue.ticket(); // already playing: nothing to load
                self.next_id = None;
                self.next_failures = 0;
                self.want_playing = true;
                if let Some(list) = &self.list {
                    let _ = list.Items().and_then(|i| i.RemoveAt(0));
                }
            }
            Cmd::Ended(load) if load == self.load => {
                self.queue.next();
                self.want_playing = true;
            }
            Cmd::Failed(load, item) if load == self.load => {
                let first = self
                    .list
                    .as_ref()
                    .and_then(|l| l.Items().ok()?.GetAt(0).ok());
                if first.as_ref() == Some(&item) {
                    self.current_failed("YouTube stopped the song".into());
                } else {
                    if let Some(items) = self.list.as_ref().and_then(|l| l.Items().ok()) {
                        let _ = items.RemoveAtEnd();
                    }
                    self.next_failed();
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
        }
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
            next_failures: 0,
            started: false,
            want_playing: false,
            resume_at: 0.0,
            message: None,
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

/// The player's thread starts with the first command.
fn send(app: &AppHandle, cmd: Cmd) {
    let tx = PLAYER.get_or_init(|| {
        let app = app.clone();
        spawn(
            // for silent checks of the real app
            std::env::var_os("STIP_PLE_MUTED").is_some(),
            Box::new(move |s| {
                *STATE.lock().unwrap() = Some((s.clone(), Instant::now()));
                let _ = app.emit("player", s);
                crate::now_playing::refresh();
            }),
        )
    });
    let _ = tx.send(cmd);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "needs the internet and a sound device; plays muted"]
    fn live_gapless() {
        let song = |id: &str, seconds| Song {
            id: id.into(),
            title: id.into(),
            artist: String::new(),
            seconds,
            art: None,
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
                    .recv_timeout(Duration::from_secs(25))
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
        std::thread::sleep(Duration::from_secs(7)); // the next song's link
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
        };
        tx.send(Cmd::Play(song)).unwrap();
        tx.send(Cmd::Seek(100.0)).unwrap(); // before the link is there, like a retry
        loop {
            let s = states.recv_timeout(Duration::from_secs(25)).unwrap();
            if s.status == Status::Playing {
                assert!((99.0..103.0).contains(&s.position), "{}", s.position);
                return;
            }
        }
    }
}

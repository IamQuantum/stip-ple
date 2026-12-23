//! The song on right now: from the bar's own player, or from any other app through Windows'
//! media sessions. Every change is a "now-playing" event; nothing polls.

use crate::player;
use base64::Engine;
use serde::Serialize;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;
use tauri::{AppHandle, Emitter};
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::core::Result;

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct NowPlaying {
    pub own: bool,
    pub title: String,
    pub artist: String,
    pub art: Option<String>,
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
}

/// Worth telling the windows: anything but the position moving on by itself.
fn changed(old: &Option<NowPlaying>, new: &Option<NowPlaying>, elapsed: f64) -> bool {
    let (Some(o), Some(n)) = (old, new) else {
        return old != new;
    };
    let expected = o.position + if o.playing { elapsed } else { 0.0 };
    (n.position - expected).abs() > 2.0
        || *n
            != NowPlaying {
                position: n.position,
                ..o.clone()
            }
}

/// Ours, unless it is paused while another app plays.
fn choose(own: Option<NowPlaying>, other: Option<NowPlaying>) -> Option<NowPlaying> {
    match (own, other) {
        (Some(own), Some(other)) if !own.playing && other.playing => Some(other),
        (own, other) => own.or(other),
    }
}

fn own() -> Option<NowPlaying> {
    let s = player::state();
    let song = s.songs.get(s.index)?;
    Some(NowPlaying {
        own: true,
        title: song.title.clone(),
        artist: song.artist.clone(),
        art: song.art.clone(),
        playing: matches!(s.status, player::Status::Playing | player::Status::Loading),
        position: s.position,
        duration: song.seconds.into(),
    })
}

/// Title, artist and cover of another app's song.
type About = (String, String, Option<String>);

/// A cover as a data URL; a larger one than this is no cover.
const MAX_ART: u64 = 2_000_000;

fn about(session: &Session) -> Result<About> {
    let p = session.TryGetMediaPropertiesAsync()?.join()?;
    let art = || -> Result<Option<String>> {
        let stream = p.Thumbnail()?.OpenReadAsync()?.join()?;
        let size = stream.Size()?;
        let kind = stream.ContentType()?.to_string();
        if size == 0 || size > MAX_ART || !kind.starts_with("image/") {
            return Ok(None);
        }
        let reader = DataReader::CreateDataReader(&stream)?;
        reader.LoadAsync(size as u32)?.join()?;
        let mut bytes = vec![0u8; reader.UnconsumedBufferLength()? as usize];
        reader.ReadBytes(&mut bytes)?;
        let data = base64::engine::general_purpose::STANDARD.encode(bytes);
        Ok(Some(format!("data:{kind};base64,{data}")))
    };
    Ok((
        p.Title()?.to_string(),
        p.Artist()?.to_string(),
        art().unwrap_or(None),
    ))
}

fn other(session: &Session, about: &About) -> Result<NowPlaying> {
    let playing = session.GetPlaybackInfo()?.PlaybackStatus()? == PlaybackStatus::Playing;
    let t = session.GetTimelineProperties()?;
    let start = t.StartTime()?.Duration;
    let duration = (t.EndTime()?.Duration - start) as f64 / 1e7;
    let mut position = (t.Position()?.Duration - start) as f64 / 1e7;
    if playing {
        // apps report their position now and then: add the time since
        let now = unsafe { GetSystemTimeAsFileTime() };
        let now = ((now.dwHighDateTime as i64) << 32) | now.dwLowDateTime as i64;
        position += (now - t.LastUpdatedTime()?.UniversalTime) as f64 / 1e7;
    }
    Ok(NowPlaying {
        own: false,
        title: about.0.clone(),
        artist: about.1.clone(),
        art: about.2.clone(),
        playing,
        position: position.clamp(0.0, duration.max(0.0)),
        duration,
    })
}

enum Msg {
    /// Another session became the current one.
    Session,
    /// Its song changed.
    Song,
    /// Something started, stopped or jumped, here or there.
    State,
    Toggle,
    Next,
    Previous,
}

static TX: OnceLock<Sender<Msg>> = OnceLock::new();
static LAST: Mutex<Option<(Option<NowPlaying>, Instant)>> = Mutex::new(None);

fn send(msg: Msg) {
    if let Some(tx) = TX.get() {
        let _ = tx.send(msg);
    }
}

/// Our own player has news.
pub fn refresh() {
    send(Msg::State);
}

fn follow(manager: &Manager) -> Option<Session> {
    let s = manager.GetCurrentSession().ok()?;
    let exe = std::env::current_exe().ok()?;
    let by = s.SourceAppUserModelId().ok()?.to_string();
    if by
        .to_lowercase()
        .ends_with(&exe.file_name()?.to_str()?.to_lowercase())
    {
        return None; // our own player: its news comes from itself
    }
    let _ = s.MediaPropertiesChanged(&TypedEventHandler::new(|_, _| {
        send(Msg::Song);
        Ok(())
    }));
    let _ = s.PlaybackInfoChanged(&TypedEventHandler::new(|_, _| {
        send(Msg::State);
        Ok(())
    }));
    let _ = s.TimelinePropertiesChanged(&TypedEventHandler::new(|_, _| {
        send(Msg::State);
        Ok(())
    }));
    Some(s)
}

fn work(app: &AppHandle, rx: Receiver<Msg>) {
    let manager = Manager::RequestAsync().and_then(|m| m.join()).ok();
    if let Some(m) = &manager {
        let _ = m.CurrentSessionChanged(&TypedEventHandler::new(|_, _| {
            send(Msg::Session);
            Ok(())
        }));
    }
    let mut session = None;
    let mut song = None;
    while let Ok(first) = rx.recv() {
        let (mut new_session, mut new_song) = (false, false);
        // the buttons are for the song that is shown
        let ours = now_playing().is_some_and(|s| s.own);
        // a song change arrives as a burst of events: answer it once
        for msg in std::iter::once(first).chain(rx.try_iter()) {
            match msg {
                Msg::Session => new_session = true,
                Msg::Song => new_song = true,
                Msg::State => {}
                _ if ours => match msg {
                    Msg::Toggle => player::player_toggle(app.clone()),
                    Msg::Next => player::player_next(app.clone()),
                    _ => player::player_previous(app.clone()),
                },
                _ => {
                    if let Some(s) = &session {
                        let s: &Session = s;
                        let _ = match msg {
                            Msg::Toggle => s.TryTogglePlayPauseAsync(),
                            Msg::Next => s.TrySkipNextAsync(),
                            _ => s.TrySkipPreviousAsync(),
                        };
                    }
                }
            }
        }
        if new_session {
            session = manager.as_ref().and_then(follow);
        }
        if new_session || new_song {
            song = session.as_ref().and_then(|s| about(s).ok());
        }
        let theirs = || {
            let o = other(session.as_ref()?, song.as_ref()?).ok()?;
            (!o.title.is_empty()).then_some(o)
        };
        let now = choose(own(), theirs());
        let mut last = LAST.lock().unwrap();
        let news = match &*last {
            Some((old, at)) => changed(old, &now, at.elapsed().as_secs_f64()),
            None => true,
        };
        if news {
            *last = Some((now.clone(), Instant::now()));
            drop(last);
            let _ = app.emit("now-playing", now);
        }
    }
}

pub fn watch(app: &AppHandle) {
    let (tx, rx) = channel();
    let _ = tx.send(Msg::Session);
    let _ = TX.set(tx);
    let app = app.clone();
    std::thread::spawn(move || work(&app, rx));
}

/// The song on right now, with its position moved on to this moment.
#[tauri::command]
pub fn now_playing() -> Option<NowPlaying> {
    let last = LAST.lock().unwrap();
    let (song, at) = last.as_ref()?;
    let mut song = song.clone()?;
    if song.playing {
        song.position += at.elapsed().as_secs_f64();
    }
    Some(song)
}

#[tauri::command]
pub fn media_toggle() {
    send(Msg::Toggle);
}

#[tauri::command]
pub fn media_next() {
    send(Msg::Next);
}

#[tauri::command]
pub fn media_previous() {
    send(Msg::Previous);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(own: bool, position: f64) -> NowPlaying {
        NowPlaying {
            own,
            title: "a".into(),
            artist: "b".into(),
            art: None,
            playing: true,
            position,
            duration: 100.0,
        }
    }

    #[test]
    fn our_player_wins_over_others() {
        let (ours, theirs) = (Some(song(true, 0.0)), Some(song(false, 0.0)));
        let mut paused = ours.clone();
        paused.as_mut().unwrap().playing = false;
        let mut both = theirs.clone();
        both.as_mut().unwrap().playing = false;
        assert!(choose(ours, theirs.clone()).unwrap().own);
        assert!(!choose(None, theirs.clone()).unwrap().own);
        assert!(!choose(paused.clone(), theirs).unwrap().own);
        assert!(choose(paused, both).unwrap().own);
        assert!(choose(None, None).is_none());
    }

    #[test]
    fn only_real_changes_are_sent() {
        let old = Some(song(false, 10.0));
        assert!(!changed(&old, &Some(song(false, 15.0)), 5.0));
        assert!(changed(&old, &Some(song(false, 60.0)), 5.0)); // a seek
        assert!(changed(&old, &None, 5.0));
        let mut paused = song(false, 15.0);
        paused.playing = false;
        assert!(changed(&old, &Some(paused), 5.0));
        assert!(!changed(&None, &None, 5.0));
    }
}

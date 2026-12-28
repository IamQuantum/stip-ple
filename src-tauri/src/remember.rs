//! What the player keeps between two runs: the queue with its place, and the songs heard last.

use crate::dsp::Shape;
use crate::player::{PlayerState, Status};
use crate::queue::Repeat;
use crate::store;
use crate::ytmusic::Song;
use serde::{Deserialize, Serialize};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

const QUEUE: &str = "player";
const RECENT: &str = "recent-songs";
/// Songs kept from a long queue, and how many of them are before the current one.
const KEPT: usize = 500;
const BEFORE: usize = 50;
const HEARD: usize = 50;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Saved {
    pub songs: Vec<Song>,
    pub index: usize,
    pub position: f64,
    pub repeat: Repeat,
    pub endless: bool,
    /// 0 to 100
    pub volume: u8,
    pub shape: Shape,
}

impl Default for Saved {
    fn default() -> Self {
        Saved {
            songs: Vec::new(),
            index: 0,
            position: 0.0,
            repeat: Repeat::Off,
            endless: true,
            volume: 100,
            shape: Shape::default(),
        }
    }
}

impl From<PlayerState> for Saved {
    fn from(s: PlayerState) -> Self {
        let from = s.index.saturating_sub(BEFORE).min(s.songs.len());
        Saved {
            songs: s.songs.into_iter().skip(from).take(KEPT).collect(),
            index: s.index - from,
            position: s.position,
            repeat: s.repeat,
            endless: s.endless,
            volume: s.volume,
            shape: s.shape,
        }
    }
}

fn read(text: &str) -> Saved {
    let mut s: Saved = serde_json::from_str(text).unwrap_or_default();
    s.index = s.index.min(s.songs.len());
    s
}

pub fn load() -> Saved {
    read(&store::setting(QUEUE))
}

fn write(s: PlayerState) {
    let text = serde_json::to_string(&Saved::from(s)).unwrap_or_default();
    store::set_setting(QUEUE, &text);
}

/// The newest first, each song once.
fn heard(mut songs: Vec<Song>, mut song: Song) -> Vec<Song> {
    song.auto = false;
    songs.retain(|s| s.id != song.id);
    songs.insert(0, song);
    songs.truncate(HEARD);
    songs
}

fn recent() -> Vec<Song> {
    serde_json::from_str(&store::setting(RECENT)).unwrap_or_default()
}

/// One change to the list at a time, or clearing it could be undone by a song that starts.
static LIST: Mutex<()> = Mutex::new(());

fn add(song: Song) {
    let _one = LIST.lock().unwrap();
    let songs = heard(recent(), song);
    store::set_setting(RECENT, &serde_json::to_string(&songs).unwrap_or_default());
}

static TX: OnceLock<Sender<PlayerState>> = OnceLock::new();

/// The player has news. It is written once nothing has changed for a second.
pub fn note(state: PlayerState) {
    let tx = TX.get_or_init(|| {
        let (tx, rx) = channel::<PlayerState>();
        std::thread::spawn(move || {
            let mut last = None;
            while let Ok(mut state) = rx.recv() {
                loop {
                    let song = state.songs.get(state.index);
                    if state.status == Status::Playing && song.map(|s| &s.id) != last.as_ref() {
                        last = song.map(|s| s.id.clone());
                        song.cloned().into_iter().for_each(add);
                    }
                    match rx.recv_timeout(Duration::from_secs(1)) {
                        Ok(newer) => state = newer,
                        Err(RecvTimeoutError::Timeout) => break write(state),
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
            }
        });
        tx
    });
    let _ = tx.send(state);
}

/// The app ends: keeps the place in the song too.
pub fn now() {
    if TX.get().is_some() {
        write(crate::player::state());
    }
}

#[tauri::command]
pub async fn recent_songs() -> Vec<Song> {
    recent()
}

#[tauri::command]
pub async fn recent_clear() {
    let _one = LIST.lock().unwrap();
    store::set_setting(RECENT, "");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(n: usize) -> Song {
        Song {
            id: n.to_string(),
            title: String::new(),
            artist: String::new(),
            seconds: 1,
            art: None,
            auto: n > 2,
        }
    }

    #[test]
    fn a_long_queue_is_cut_around_the_current_song() {
        let state = PlayerState {
            songs: (0..2000).map(song).collect(),
            index: 1000,
            position: 7.5,
            ..Default::default()
        };
        let s = Saved::from(state);
        assert_eq!((s.songs.len(), s.position), (KEPT, 7.5));
        assert_eq!(s.songs[s.index].id, "1000");
        assert_eq!(read(&serde_json::to_string(&s).unwrap()), s);
    }

    #[test]
    fn damaged_text_is_an_empty_queue() {
        for text in ["", "{", r#"{"songs":3}"#, r#"{"index":9}"#] {
            assert_eq!(read(text), Saved::default(), "{text}");
        }
    }

    #[test]
    fn a_song_heard_again_moves_up() {
        let mut songs = Vec::new();
        for n in (0..60).chain([30]) {
            songs = heard(songs, song(n));
        }
        assert_eq!((songs.len(), songs[0].id.as_str()), (HEARD, "30"));
        assert_eq!(songs.iter().filter(|s| s.id == "30").count(), 1);
        assert!(!songs[0].auto);
    }
}

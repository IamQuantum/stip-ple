//! The play queue: which song is on, what comes next, and when to give up.

use crate::ytmusic::Song;
use serde::{Deserialize, Serialize};
use std::hash::{BuildHasher, RandomState};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

/// Similar songs added at a time.
const MORE: usize = 10;
/// Endless play forgets the oldest songs beyond this many.
const LONGEST: usize = 500;

#[derive(Default)]
pub struct Queue {
    pub songs: Vec<Song>,
    pub index: usize,
    pub repeat: Repeat,
    ticket: u64,
    failures: u32,
}

impl Queue {
    /// None before the first song and after the last one has ended.
    pub fn current(&self) -> Option<&Song> {
        self.songs.get(self.index)
    }

    /// What plays when the current song has ended.
    pub fn upcoming(&self) -> Option<&Song> {
        let first = || self.songs.first().filter(|_| self.repeat == Repeat::All);
        match self.repeat {
            Repeat::One => self.current(),
            _ => self.songs.get(self.index + 1).or_else(first),
        }
    }

    fn later(&mut self) -> &mut [Song] {
        let from = (self.index + 1).min(self.songs.len());
        &mut self.songs[from..]
    }

    /// Takes out the similar songs still to come.
    pub fn drop_auto(&mut self) {
        let (mut i, now) = (0, self.index);
        self.songs.retain(|s| {
            i += 1;
            i - 1 <= now || !s.auto
        });
    }

    /// Changes whenever the current song does: a link asked for under an old ticket is stale.
    pub fn ticket(&self) -> u64 {
        self.ticket
    }

    fn go(&mut self, index: usize) {
        self.index = index;
        self.ticket += 1;
    }

    /// Plays a song right away, keeping the rest of the queue after it.
    pub fn play_now(&mut self, mut song: Song) {
        self.drop_auto();
        song.auto = false;
        let at = (self.index + 1).min(self.songs.len());
        self.songs.insert(at, song);
        self.go(at);
    }

    pub fn replace(&mut self, mut songs: Vec<Song>, index: usize) {
        songs.iter_mut().for_each(|s| s.auto = false);
        self.songs = songs;
        self.failures = 0;
        self.go(index);
    }

    /// Adds a song after the person's own ones, before the similar ones.
    pub fn add(&mut self, mut song: Song) {
        song.auto = false;
        let own = self.later().iter().take_while(|s| !s.auto).count();
        let at = (self.index + 1 + own).min(self.songs.len());
        self.songs.insert(at, song);
        if self.index == at {
            self.go(at); // the queue had ended: the new song is the current one
        }
    }

    /// Fewer than `n` songs are left, and the queue doesn't start again.
    pub fn short(&self, n: usize) -> bool {
        self.repeat == Repeat::Off && self.songs.len() < self.index + 1 + n
    }

    /// Adds similar songs that aren't in the queue yet.
    pub fn extend(&mut self, similar: Vec<Song>) {
        let ended = self.current().is_none();
        let before = self.songs.len();
        for mut song in similar {
            if self.songs.len() < before + MORE && !self.songs.iter().any(|s| s.id == song.id) {
                song.auto = true;
                self.songs.push(song);
            }
        }
        let old = self
            .songs
            .len()
            .saturating_sub(LONGEST)
            .min(self.index.saturating_sub(1));
        self.songs.drain(..old);
        self.index -= old;
        if ended && self.current().is_some() {
            self.go(self.index);
        }
    }

    /// Mixes the songs still to come; the similar ones stay last.
    pub fn shuffle(&mut self) {
        let dice = RandomState::new();
        let mut n = 0;
        self.later().sort_by_cached_key(|s| {
            n += 1;
            (s.auto, dice.hash_one(n))
        });
    }

    /// Moves a song that is still to come to another place among them.
    pub fn shift(&mut self, from: usize, to: usize) {
        let later = self.index + 1..self.songs.len();
        if later.contains(&from) && later.contains(&to) {
            let mut song = self.songs.remove(from);
            song.auto = false; // the person wants it there
            self.songs.insert(to, song);
        }
    }

    pub fn set_repeat(&mut self, repeat: Repeat) {
        self.repeat = repeat;
        if repeat != Repeat::Off {
            self.drop_auto();
        }
    }

    pub fn remove(&mut self, i: usize) {
        if i >= self.songs.len() {
            return;
        }
        self.songs.remove(i);
        if i < self.index {
            self.index -= 1;
        } else if i == self.index {
            self.go(i);
        }
    }

    pub fn jump(&mut self, i: usize) {
        if i < self.songs.len() {
            self.failures = 0;
            self.go(i);
        }
    }

    /// False when that was the last song.
    pub fn next(&mut self) -> bool {
        if self.index < self.songs.len() {
            let next = self.index + 1;
            let again = next == self.songs.len() && self.repeat != Repeat::Off;
            self.go(if again { 0 } else { next });
        }
        self.current().is_some()
    }

    /// The song has played to its end.
    pub fn ended(&mut self) {
        if self.repeat == Repeat::One {
            self.go(self.index);
        } else {
            self.next();
        }
    }

    pub fn previous(&mut self) {
        if self.index > 0 {
            self.go(self.index - 1);
        }
    }

    /// Leaves a song that cannot be played. False after three in a row: then the problem is
    /// not the songs.
    pub fn skip(&mut self) -> bool {
        self.failures += 1;
        if self.failures >= 3 {
            return false;
        }
        self.next();
        true
    }

    /// The next `n` songs after the current one.
    pub fn ahead(&self, n: usize) -> impl Iterator<Item = &Song> {
        let first = if self.repeat == Repeat::All {
            self.index
        } else {
            0
        };
        self.songs
            .iter()
            .skip(self.index + 1)
            .chain(self.songs.iter().take(first))
            .take(n)
    }

    pub fn played(&mut self) {
        self.failures = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(id: &str) -> Song {
        Song {
            id: id.into(),
            title: id.into(),
            artist: String::new(),
            seconds: 100,
            art: None,
            auto: false,
        }
    }
    fn q(ids: &[&str], index: usize) -> Queue {
        let mut q = Queue::default();
        q.replace(ids.iter().map(|i| s(i)).collect(), index);
        q
    }
    fn ids(q: &Queue) -> String {
        q.songs
            .iter()
            .map(|s| s.id.as_str())
            .collect::<Vec<_>>()
            .join("")
    }
    fn now(q: &Queue) -> &str {
        &q.current().unwrap().id
    }

    #[test]
    fn play_now_goes_after_the_current_song() {
        let mut q = q(&["a", "b", "c"], 0);
        q.play_now(s("x"));
        assert_eq!((ids(&q).as_str(), now(&q)), ("axbc", "x"));
        let mut empty = Queue::default();
        empty.play_now(s("x"));
        assert_eq!(now(&empty), "x");
    }

    #[test]
    fn next_at_the_end_stops() {
        let mut q = q(&["a", "b"], 0);
        assert_eq!(q.upcoming().unwrap().id, "b");
        assert!(q.next());
        assert!(q.upcoming().is_none());
        assert!(!q.next());
        assert!(q.current().is_none());
        q.add(s("c"));
        assert_eq!(now(&q), "c");
    }

    #[test]
    fn removing_before_the_current_keeps_it_playing() {
        let mut q = q(&["a", "b", "c"], 2);
        let t = q.ticket();
        q.remove(0);
        assert_eq!((now(&q), q.ticket()), ("c", t));
        q.remove(9); // out of range: ignored
        assert_eq!(ids(&q), "bc");
    }

    #[test]
    fn removing_the_current_moves_to_the_next() {
        let mut q = q(&["a", "b", "c"], 1);
        let t = q.ticket();
        q.remove(1);
        assert_eq!(now(&q), "c");
        assert_ne!(q.ticket(), t);
    }

    #[test]
    fn previous_stays_on_the_first_song() {
        let mut q = q(&["a", "b"], 1);
        q.previous();
        q.previous();
        assert_eq!(now(&q), "a");
    }

    #[test]
    fn stale_resolve_is_ignored() {
        let mut q = q(&["a", "b", "c"], 0);
        let t = q.ticket();
        q.jump(2);
        assert_ne!(q.ticket(), t);
        assert_eq!(now(&q), "c");
        let t = q.ticket();
        q.jump(9);
        assert_eq!((now(&q), q.ticket()), ("c", t));
    }

    #[test]
    fn three_failures_in_a_row_stop() {
        let mut q = q(&["a", "b", "c", "d"], 0);
        assert!(q.skip());
        assert!(q.skip());
        assert!(!q.skip());
        assert_eq!(now(&q), "c");
        q.played();
        assert!(q.skip());
    }

    #[test]
    fn the_songs_ahead_end_with_the_queue() {
        let mut q = q(&["a", "b", "c", "d"], 0);
        assert_eq!(q.ahead(2).count(), 2);
        q.jump(2);
        assert_eq!(q.ahead(2).next().unwrap().id, "d");
        q.jump(3);
        assert_eq!(q.ahead(2).count(), 0);
        q.next();
        assert_eq!(q.ahead(2).count(), 0);
    }

    #[test]
    fn repeat_all_starts_again() {
        let mut q = q(&["a", "b", "c"], 2);
        q.set_repeat(Repeat::All);
        assert_eq!(q.upcoming().unwrap().id, "a");
        assert_eq!(q.ahead(2).map(|s| s.id.as_str()).collect::<String>(), "ab");
        assert!(!q.short(2));
        q.ended();
        assert_eq!(now(&q), "a");
    }

    #[test]
    fn repeat_one_plays_the_same_song_until_next_is_pressed() {
        let mut q = q(&["a", "b"], 1);
        q.set_repeat(Repeat::One);
        let t = q.ticket();
        assert_eq!(q.upcoming().unwrap().id, "b");
        q.ended();
        assert_eq!(now(&q), "b");
        assert_ne!(q.ticket(), t);
        q.next();
        assert_eq!(now(&q), "a");
    }

    #[test]
    fn similar_songs_come_last_and_never_twice() {
        let mut q = q(&["a", "b"], 1);
        assert!(q.short(2));
        q.extend(vec![s("a"), s("x"), s("y")]);
        assert_eq!((ids(&q).as_str(), q.short(2)), ("abxy", false));
        q.add(s("c"));
        assert_eq!(ids(&q), "abcxy");
        q.shift(4, 2);
        assert_eq!(ids(&q), "abycx");
        q.play_now(s("n")); // another mood: the similar song goes, the moved one stays
        assert_eq!((ids(&q).as_str(), now(&q)), ("abnyc", "n"));
    }

    #[test]
    fn similar_songs_go_on_after_the_end() {
        let mut q = q(&["a"], 0);
        q.next();
        let t = q.ticket();
        q.extend(vec![]);
        assert_eq!((q.ticket(), q.current().is_none()), (t, true));
        q.extend(vec![s("x")]);
        assert_eq!(now(&q), "x");
        assert_ne!(q.ticket(), t);
    }

    #[test]
    fn endless_play_does_not_grow_forever() {
        let many: Vec<Song> = (0..600).map(|i| s(&i.to_string())).collect();
        let mut q = Queue::default();
        q.replace(many, 599);
        q.extend(vec![s("x")]);
        assert_eq!((q.songs.len(), now(&q)), (LONGEST, "599"));
    }

    #[test]
    fn only_songs_to_come_are_moved_or_mixed() {
        let mut q = q(&["a", "b", "c", "d", "e", "f", "g", "h"], 1);
        q.shift(0, 3);
        q.shift(3, 1);
        q.shift(3, 8);
        assert_eq!(ids(&q), "abcdefgh");
        q.extend(vec![s("x")]);
        let t = q.ticket();
        q.shuffle();
        let mixed = ids(&q);
        assert!(mixed.starts_with("ab") && mixed.ends_with('x'));
        let mut all: Vec<char> = mixed.chars().collect();
        all.sort();
        assert_eq!(all.iter().collect::<String>(), "abcdefghx");
        assert_eq!(q.ticket(), t);
    }
}

//! The play queue: which song is on, what comes next, and what to do when one fails.

use crate::ytmusic::Song;

#[derive(PartialEq, Debug)]
pub enum OnFail {
    Retry,
    Skip,
    Stop,
}

#[derive(Default)]
pub struct Queue {
    pub songs: Vec<Song>,
    pub index: usize,
    ticket: u64,
    retried: bool,
    failures: u32,
}

impl Queue {
    /// None before the first song and after the last one has ended.
    pub fn current(&self) -> Option<&Song> {
        self.songs.get(self.index)
    }

    pub fn upcoming(&self) -> Option<&Song> {
        self.songs.get(self.index + 1)
    }

    /// Changes whenever the current song does: a link asked for under an old ticket is stale.
    pub fn ticket(&self) -> u64 {
        self.ticket
    }

    fn go(&mut self, index: usize) {
        self.index = index;
        self.ticket += 1;
        self.retried = false;
    }

    /// Plays a song right away, keeping the rest of the queue after it.
    pub fn play_now(&mut self, song: Song) {
        let at = (self.index + 1).min(self.songs.len());
        self.songs.insert(at, song);
        self.go(at);
    }

    pub fn replace(&mut self, songs: Vec<Song>, index: usize) {
        self.songs = songs;
        self.failures = 0;
        self.go(index);
    }

    pub fn add(&mut self, song: Song) {
        self.songs.push(song);
        if self.index + 1 == self.songs.len() {
            self.go(self.index); // the queue had ended: the new song is the current one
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
            self.go(self.index + 1);
        }
        self.current().is_some()
    }

    pub fn previous(&mut self) {
        if self.index > 0 {
            self.go(self.index - 1);
        }
    }

    /// The current song could not play: try it once more with a fresh link, then skip it.
    /// Three broken songs in a row mean the problem is not the songs.
    pub fn failed(&mut self) -> OnFail {
        if !self.retried {
            self.retried = true;
            return OnFail::Retry;
        }
        self.failures += 1;
        if self.failures >= 3 {
            OnFail::Stop
        } else {
            OnFail::Skip
        }
    }

    pub fn played(&mut self) {
        self.retried = false;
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
    fn failed_song_retries_once_then_skips() {
        let mut q = q(&["a", "b", "c"], 0);
        assert_eq!(q.failed(), OnFail::Retry);
        assert_eq!(q.failed(), OnFail::Skip);
        q.next();
        assert_eq!(q.failed(), OnFail::Retry);
        q.played();
        assert_eq!(q.failed(), OnFail::Retry);
    }

    #[test]
    fn three_failures_in_a_row_stop() {
        let mut q = q(&["a", "b", "c", "d"], 0);
        for _ in 0..2 {
            assert_eq!(q.failed(), OnFail::Retry);
            assert_eq!(q.failed(), OnFail::Skip);
            q.next();
        }
        assert_eq!(q.failed(), OnFail::Retry);
        assert_eq!(q.failed(), OnFail::Stop);
    }
}

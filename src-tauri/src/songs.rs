//! Songs are fetched whole before they play. YouTube slows a plain download to little more than
//! playing speed but serves pieces at full speed, and a file on disk cannot stall mid-song.
//! Only the songs around the current one are kept.

use crate::http;
use crate::ytdlp::{Trouble, resolve, valid_id};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

const PIECE: u64 = 1024 * 1024;
/// About one link in four is bad: YouTube serves the start of the song and refuses the rest for
/// good (measured 2026-12-21). The next link is usually fine, so this many are tried.
const LINKS: u32 = 5;

fn dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").unwrap_or_default();
    PathBuf::from(base).join("stip-ple").join("songs")
}

pub fn path(id: &str) -> PathBuf {
    dir().join(format!("{id}.webm"))
}

/// On disk and measured.
pub fn ready(id: &str) -> bool {
    let song = path(id);
    song.exists() && gain_path(&song).exists()
}

/// Beside the song: how much louder or quieter it should be, in dB.
fn gain_path(song: &Path) -> PathBuf {
    song.with_extension("gain")
}

/// One that can't be measured gets 0 and still plays.
fn measure(song: &Path) -> Result<(), Trouble> {
    let gain = crate::decode::level(song).unwrap_or(0.0);
    fs::write(gain_path(song), gain.to_string())
        .map_err(|e| Trouble::Song(format!("Can't save the song: {e}")))
}

pub fn level(id: &str) -> f64 {
    let text = fs::read_to_string(gain_path(&path(id))).unwrap_or_default();
    text.parse()
        .ok()
        .filter(|l: &f64| l.is_finite())
        .unwrap_or(0.0)
}

/// Deletes every kept song but these; one that is still open goes the next time.
pub fn keep_only(ids: &[&str]) {
    for file in fs::read_dir(dir()).into_iter().flatten().flatten() {
        let name = file.file_name();
        let id = name.to_str().and_then(|n| n.split('.').next());
        if id.is_none_or(|id| !ids.contains(&id)) {
            let _ = fs::remove_file(file.path());
        }
    }
}

/// The length YouTube puts in the link.
fn length(link: &str) -> Option<u64> {
    link.split(['?', '&'])
        .find_map(|p| p.strip_prefix("clen="))?
        .parse()
        .ok()
}

/// Appends the missing pieces to `to`. Each piece is asked for up to five times.
fn pieces(
    to: &Path,
    whole: Option<u64>,
    mut get: impl FnMut(u64) -> Result<(u16, Vec<u8>), String>,
    pause: Duration,
) -> Result<(), Trouble> {
    let disk = |e: std::io::Error| Trouble::Song(format!("Can't save the song: {e}"));
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(to)
        .map_err(disk)?;
    let mut have = file.metadata().map_err(disk)?.len();
    while whole.is_none_or(|w| have < w) {
        let mut tries = 0;
        let bytes = loop {
            match get(have) {
                Ok((206, bytes)) if !bytes.is_empty() => break bytes,
                Ok((416, _)) if whole.is_none() => return Ok(()),
                Ok((code @ 400..=499, _)) => {
                    return Err(Trouble::Song(format!("YouTube answered HTTP {code}")));
                }
                _ if tries == 4 => return Err(Trouble::Connection),
                _ => std::thread::sleep(pause * 2u32.pow(tries)),
            }
            tries += 1;
        };
        file.write_all(&bytes).map_err(disk)?;
        have += bytes.len() as u64;
        if whole.is_none() && (bytes.len() as u64) < PIECE {
            break;
        }
    }
    Ok(())
}

/// Downloads to `to`, with a new link when YouTube refuses one. What is already there is kept.
fn download(
    to: &Path,
    mut link: impl FnMut() -> Result<String, Trouble>,
    mut get: impl FnMut(&str, u64) -> Result<(u16, Vec<u8>), String>,
    pause: Duration,
) -> Result<(), Trouble> {
    let mut used = 0;
    loop {
        let link = link()?;
        let whole = length(&link);
        // the length in the name: pieces of two different versions must not be mixed
        let part = to.with_extension(format!("{}.part", whole.unwrap_or(0)));
        used += 1;
        match pieces(&part, whole, |from| get(&link, from), pause) {
            Err(Trouble::Song(_)) if used < LINKS => {}
            Ok(()) => return fs::rename(&part, to).map_err(|e| Trouble::Song(e.to_string())),
            failed => return failed,
        }
    }
}

/// Makes sure the song is on disk and measured. Blocking, for a worker thread; an interrupted download
/// goes on where it stopped.
pub fn fetch(id: &str) -> Result<(), Trouble> {
    if !valid_id(id) {
        return Err(Trouble::Song("Not a YouTube song".into()));
    }
    let to = path(id);
    if to.exists() {
        // from before songs were measured, or stopped in between
        return if ready(id) { Ok(()) } else { measure(&to) };
    }
    fs::create_dir_all(dir()).map_err(|e| Trouble::Song(e.to_string()))?;
    let get = |link: &str, from| http::part(link, from, PIECE);
    download(&to, || resolve(id), get, Duration::from_millis(500))?;
    measure(&to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_that_cannot_be_measured_still_plays() {
        let song = std::env::temp_dir().join(format!("stip-ple-bad-{}.webm", std::process::id()));
        fs::write(&song, "not a song").unwrap();
        measure(&song).unwrap();
        assert_eq!(fs::read_to_string(gain_path(&song)).unwrap(), "0");
        fs::remove_file(gain_path(&song)).unwrap();
        fs::remove_file(&song).unwrap();
    }

    fn run(name: &str, song: &[u8], whole: bool, fail: &[usize]) -> (Result<(), Trouble>, Vec<u8>) {
        let to = std::env::temp_dir().join(format!("stip-ple-{name}-{}", std::process::id()));
        let _ = fs::remove_file(&to);
        let mut n = 0;
        let get = |from: u64| {
            n += 1;
            if fail.contains(&n) {
                return Err("lost".to_string());
            }
            let from = from as usize;
            if from >= song.len() {
                return Ok((416, vec![]));
            }
            Ok((
                206,
                song[from..(from + PIECE as usize).min(song.len())].to_vec(),
            ))
        };
        let r = pieces(&to, whole.then_some(song.len() as u64), get, Duration::ZERO);
        let got = fs::read(&to).unwrap();
        fs::remove_file(&to).unwrap();
        (r, got)
    }

    #[test]
    fn a_song_survives_lost_pieces() {
        let song: Vec<u8> = (0..PIECE * 2 + 77).map(|i| (i % 251) as u8).collect();
        for whole in [true, false] {
            let (r, got) = run(&format!("lost{whole}"), &song, whole, &[1, 2, 4, 5, 6]);
            assert_eq!(r, Ok(()));
            assert!(got == song);
        }
    }

    #[test]
    fn a_dead_connection_is_reported_as_such() {
        let song = vec![1; PIECE as usize + 5];
        let (r, got) = run("dead", &song, true, &[2, 3, 4, 5, 6]);
        assert_eq!(r, Err(Trouble::Connection));
        assert_eq!(got.len(), PIECE as usize); // kept, to go on from
    }

    #[test]
    fn a_refused_link_is_replaced_and_the_song_goes_on() {
        let song: Vec<u8> = (0..PIECE * 3 + 9).map(|i| (i % 251) as u8).collect();
        let to = std::env::temp_dir().join(format!("stip-ple-links-{}.webm", std::process::id()));
        let (mut links, mut asked) = (0, Vec::new());
        let link = || {
            links += 1;
            Ok(format!("https://x/{links}?clen={}", song.len()))
        };
        // two bad links, which serve only the start
        let get = |link: &str, from: u64| {
            asked.push(from / PIECE);
            if from > 0 && !link.contains("/3?") {
                return Ok((403, vec![]));
            }
            let from = from as usize;
            Ok((
                206,
                song[from..(from + PIECE as usize).min(song.len())].to_vec(),
            ))
        };
        let r = download(&to, link, get, Duration::ZERO);
        let got = fs::read(&to);
        let _ = fs::remove_file(&to);
        let _ = fs::remove_file(to.with_extension(format!("{}.part", song.len())));
        assert_eq!(r, Ok(()));
        assert!(got.unwrap() == song);
        assert_eq!(asked, [0, 1, 1, 1, 2, 3]); // nothing twice, no waiting on a bad link
    }

    #[test]
    fn a_song_nobody_may_have_is_given_up_at_once() {
        let mut links = 0;
        let link = || {
            links += 1;
            Err(Trouble::Song("unavailable".into()))
        };
        let r = download(Path::new("x.webm"), link, |_, _| panic!(), Duration::ZERO);
        assert_eq!(r, Err(Trouble::Song("unavailable".into())));
        assert_eq!(links, 1);
    }

    #[test]
    fn reads_the_length_from_the_link() {
        assert_eq!(length("https://x/y?a=1&clen=6126038&b=2"), Some(6126038));
        assert_eq!(length("https://x/y?a=1"), None);
    }

    #[test]
    #[ignore = "needs the internet"]
    fn live_fetch() {
        let start = std::time::Instant::now();
        let _ = fs::remove_file(path("khnokW3Mw24"));
        fetch("khnokW3Mw24").unwrap();
        println!(
            "{} bytes in {:?}",
            fs::metadata(path("khnokW3Mw24")).unwrap().len(),
            start.elapsed()
        );
    }
}

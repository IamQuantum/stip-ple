//! Timed lyrics from LRCLIB, asked for only when the person has turned them on.

use crate::{google::encode, http, store};
use serde_json::Value;
use std::sync::Mutex;

const ON: &str = "lyrics";
type Lines = Vec<(f64, String)>;

/// The last song asked about and its lines.
static LAST: Mutex<Option<(String, Lines)>> = Mutex::new(None);

/// `[01:02.50]words` lines; one line can carry several times.
fn timed(text: &str) -> Lines {
    let mut lines = Lines::new();
    for line in text.lines() {
        let mut rest = line.trim();
        let mut times = Vec::new();
        while let Some((tag, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            let time = tag.split_once(':').and_then(|(m, s)| {
                Some(m.parse::<u32>().ok()? as f64 * 60.0 + s.parse::<f64>().ok()?)
            });
            let Some(time) = time.filter(|t| t.is_finite()) else {
                break;
            };
            times.push(time);
            rest = after;
        }
        lines.extend(times.into_iter().map(|t| (t, rest.trim().to_string())));
    }
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    lines
}

fn read(body: &[u8]) -> Lines {
    let v: Value = serde_json::from_slice(body).unwrap_or_default();
    timed(v["syncedLyrics"].as_str().unwrap_or_default())
}

fn url(title: &str, artist: &str, duration: f64) -> String {
    format!(
        "https://lrclib.net/api/get?artist_name={}&track_name={}&duration={}",
        encode(artist),
        encode(title),
        duration.round()
    )
}

/// The song's lines with the second each starts at; empty when there are none.
#[tauri::command]
pub async fn lyrics(title: String, artist: String, duration: f64) -> Result<Lines, String> {
    let url = url(&title, &artist, duration);
    if let Some((_, lines)) = LAST.lock().unwrap().as_ref().filter(|l| l.0 == url) {
        return Ok(lines.clone());
    }
    let lines = match http::get(&url, None) {
        Ok(body) => read(&body),
        Err(e) if e == "HTTP 404" => Lines::new(),
        Err(_) => return Err("Can't get lyrics".into()),
    };
    *LAST.lock().unwrap() = Some((url, lines.clone()));
    Ok(lines)
}

#[tauri::command]
pub async fn lyrics_on() -> bool {
    store::setting(ON) == "on"
}

#[tauri::command]
pub async fn lyrics_set(on: bool) {
    store::set_setting(ON, if on { "on" } else { "" });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_timed_lines() {
        let l = timed(
            "[ar:Someone]\n[00:06.04]Hello, it's me \n\n[01:02.50]x\nno time\n[00:01.00][00:09.00] again [x]",
        );
        let want = [
            (1.0, "again [x]"),
            (6.04, "Hello, it's me"),
            (9.0, "again [x]"),
            (62.5, "x"),
        ];
        assert_eq!(l, want.map(|(t, s)| (t, s.to_string())));
        assert!(read(br#"{"syncedLyrics":null,"plainLyrics":"x"}"#).is_empty());
        assert!(read(b"").is_empty());
    }

    #[test]
    fn the_song_is_escaped() {
        assert_eq!(
            url("A & B", "Beyoncé", 180.4),
            "https://lrclib.net/api/get?artist_name=Beyonc%C3%A9&track_name=A%20%26%20B&duration=180"
        );
    }

    #[test]
    #[ignore = "asks LRCLIB"]
    fn live_a_known_song_has_lines() {
        let body = http::get(&url("Hello", "Adele", 295.0), None).unwrap();
        assert!(read(&body).len() > 10);
    }
}

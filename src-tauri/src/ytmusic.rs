//! YouTube Music search, without an account.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Song {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub seconds: u32,
    pub art: Option<String>,
    /// Added by endless play, not by the person.
    #[serde(default)]
    pub auto: bool,
}

/// `5:38` or `1:02:03`.
fn seconds(text: &str) -> Option<u32> {
    if !text.contains(':') {
        return None;
    }
    text.split(':').try_fold(0u32, |sum, part| {
        sum.checked_mul(60)?.checked_add(part.parse().ok()?)
    })
}

fn song(row: &Value) -> Option<Song> {
    let column = |i: usize| -> Option<String> {
        let runs =
            row["flexColumns"][i]["musicResponsiveListItemFlexColumnRenderer"]["text"]["runs"]
                .as_array()?;
        Some(runs.iter().filter_map(|r| r["text"].as_str()).collect())
    };
    let about = column(1).unwrap_or_default(); // Artist • Album • 5:38
    let parts: Vec<&str> = about.split(" • ").collect();
    Some(Song {
        id: row["playlistItemData"]["videoId"].as_str()?.into(),
        title: column(0)?,
        artist: parts[0].into(),
        seconds: parts.last().and_then(|t| seconds(t)).unwrap_or(0),
        art: row["thumbnail"]["musicThumbnailRenderer"]["thumbnail"]["thumbnails"]
            .as_array()
            .and_then(|a| a.last()?["url"].as_str())
            .map(Into::into),
        auto: false,
    })
}

/// A row of YouTube Music's own "up next".
fn next_song(row: &Value) -> Option<Song> {
    let text = |v: &Value| -> Option<String> {
        let runs = v["runs"].as_array()?;
        Some(runs.iter().filter_map(|r| r["text"].as_str()).collect())
    };
    let about = text(&row["longBylineText"]).unwrap_or_default(); // Artist • Album • 2016
    let covers = row["thumbnail"]["thumbnails"].as_array();
    Some(Song {
        id: row["videoId"].as_str()?.into(),
        title: text(&row["title"])?,
        artist: about.split(" • ").next().unwrap_or_default().into(),
        seconds: text(&row["lengthText"])
            .and_then(|t| seconds(&t))
            .unwrap_or(0),
        // the largest is far more than a list or the tile needs
        art: covers
            .and_then(|a| {
                a.iter()
                    .find(|t| t["width"].as_u64() >= Some(120))
                    .or(a.last())
            })
            .and_then(|t| t["url"].as_str())
            .map(Into::into),
        auto: false,
    })
}

/// Every row with this name, wherever YouTube puts it in the answer.
fn rows(json: &Value, name: &str, read: fn(&Value) -> Option<Song>) -> Vec<Song> {
    match json {
        Value::Object(o) => match o.get(name) {
            Some(row) => read(row).into_iter().collect(),
            None => o.values().flat_map(|v| rows(v, name, read)).collect(),
        },
        Value::Array(a) => a.iter().flat_map(|v| rows(v, name, read)).collect(),
        _ => Vec::new(),
    }
}

fn parse_songs(json: &Value) -> Vec<Song> {
    rows(json, "musicResponsiveListItemRenderer", song)
}

fn parse_next(json: &Value) -> Vec<Song> {
    rows(json, "playlistPanelVideoRenderer", next_song)
}

/// Blocking.
fn ask(what: &str, mut body: Value) -> Result<Value, String> {
    let t = unsafe { windows::Win32::System::SystemInformation::GetSystemTime() };
    body["context"] = json!({ "client": {
        "clientName": "WEB_REMIX",
        "clientVersion": format!("1.{:04}{:02}{:02}.01.00", t.wYear, t.wMonth, t.wDay),
        "hl": "en",
    }});
    let url = format!("https://music.youtube.com/youtubei/v1/{what}?prettyPrint=false");
    match crate::http::post(&url, "application/json", &body.to_string())? {
        (200, text) => Ok(serde_json::from_str(&text).unwrap_or_default()),
        (code, _) => Err(format!("YouTube Music answered HTTP {code}")),
    }
}

fn search(query: &str) -> Result<Vec<Song>, String> {
    let songs_only = "EgWKAQIIAWoKEAkQBRAKEAMQBA==";
    ask("search", json!({ "query": query, "params": songs_only })).map(|v| parse_songs(&v))
}

/// Songs like this one, without itself. Blocking.
pub fn similar(id: &str) -> Result<Vec<Song>, String> {
    let body = json!({ "videoId": id, "playlistId": format!("RDAMVM{id}"), "isAudioOnly": true });
    let mut songs = parse_next(&ask("next", body)?);
    songs.retain(|s| s.id != id);
    Ok(songs)
}

#[tauri::command]
pub async fn similar_songs(id: String) -> Result<Vec<Song>, String> {
    tauri::async_runtime::spawn_blocking(move || similar(&id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn search_songs(query: String) -> Result<Vec<Song>, String> {
    tauri::async_runtime::spawn_blocking(move || search(&query))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_songs() {
        let v =
            serde_json::from_str(include_str!("../tests/fixtures/ytmusic-search.json")).unwrap();
        let songs = parse_songs(&v);
        assert_eq!(songs.len(), 3);
        let s = &songs[0];
        assert_eq!(s.id, "khnokW3Mw24");
        assert_eq!(s.title, "Instant Crush (feat. Julian Casablancas)");
        assert_eq!(s.artist, "Daft Punk & Julian Casablancas");
        assert_eq!(s.seconds, 338);
        assert!(s.art.as_deref().unwrap().starts_with("https://"));
    }

    #[test]
    fn parses_similar_songs() {
        let v = serde_json::from_str(include_str!("../tests/fixtures/ytmusic-next.json")).unwrap();
        let songs = parse_next(&v);
        assert_eq!(songs.len(), 3);
        let s = &songs[1];
        assert_eq!(
            (
                s.id.as_str(),
                s.title.as_str(),
                s.artist.as_str(),
                s.seconds
            ),
            (
                "3_g2un5M350",
                "Starboy (feat. Daft Punk)",
                "The Weeknd",
                231
            )
        );
        assert!(!s.art.as_deref().unwrap().contains("=w544"));
    }

    #[test]
    fn unexpected_json_gives_no_songs() {
        assert!(parse_songs(&json!({})).is_empty());
        assert!(parse_next(&json!({ "playlistPanelVideoRenderer": [1] })).is_empty());
        assert!(
            parse_songs(&json!([{ "musicResponsiveListItemRenderer": { "flexColumns": 3 } }]))
                .is_empty()
        );
    }

    #[test]
    fn durations_with_hours() {
        assert_eq!(seconds("1:02:03"), Some(3723));
        assert_eq!(seconds("5:38"), Some(338));
        assert_eq!(seconds("Homework"), None);
        assert_eq!(seconds("1999"), None);
    }

    #[test]
    #[ignore = "needs the internet"]
    fn live_search() {
        assert!(!search("daft punk around the world").unwrap().is_empty());
        let like = similar("khnokW3Mw24").unwrap();
        assert!(like.len() > 10 && like.iter().all(|s| s.id != "khnokW3Mw24"));
    }
}

//! YouTube Music search, without an account.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Song {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub seconds: u32,
    pub art: Option<String>,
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
    })
}

/// Every song row, wherever YouTube puts it in the answer.
pub fn parse_songs(json: &Value) -> Vec<Song> {
    match json {
        Value::Object(o) => match o.get("musicResponsiveListItemRenderer") {
            Some(row) => song(row).into_iter().collect(),
            None => o.values().flat_map(parse_songs).collect(),
        },
        Value::Array(a) => a.iter().flat_map(parse_songs).collect(),
        _ => Vec::new(),
    }
}

/// Blocking; `search_songs` runs it off the UI thread.
fn search(query: &str) -> Result<Vec<Song>, String> {
    let t = unsafe { windows::Win32::System::SystemInformation::GetSystemTime() };
    let body = serde_json::json!({
        "context": { "client": {
            "clientName": "WEB_REMIX",
            "clientVersion": format!("1.{:04}{:02}{:02}.01.00", t.wYear, t.wMonth, t.wDay),
            "hl": "en",
        }},
        "query": query,
        "params": "EgWKAQIIAWoKEAkQBRAKEAMQBA==", // songs only
    });
    let url = "https://music.youtube.com/youtubei/v1/search?prettyPrint=false";
    match crate::http::post(url, "application/json", &body.to_string())? {
        (200, text) => Ok(parse_songs(
            &serde_json::from_str(&text).unwrap_or_default(),
        )),
        (code, _) => Err(format!("YouTube Music answered HTTP {code}")),
    }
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
    use serde_json::json;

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
    fn unexpected_json_gives_no_songs() {
        assert!(parse_songs(&json!({})).is_empty());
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
    }
}

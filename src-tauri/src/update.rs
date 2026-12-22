//! Tells when a newer version is on GitHub. Asked when the Sheet opens, at most once a day.

use crate::{http, settings, store};
use std::time::{SystemTime, UNIX_EPOCH};

const LATEST: &str = "https://api.github.com/repos/IamQuantum/stip-ple/releases/latest";
const PAGE: &str = "https://github.com/IamQuantum/stip-ple/releases/latest";
const DAY: u64 = 24 * 60 * 60;
/// When it was last asked, and the version it was told.
const KEY: &str = "update";

fn version(tag: &str) -> Option<[u32; 3]> {
    let mut parts = tag.strip_prefix('v').unwrap_or(tag).split('.');
    let v = [parts.next()?, parts.next()?, parts.next()?].map(|p| p.parse().ok());
    (parts.next().is_none()).then_some([v[0]?, v[1]?, v[2]?])
}

fn newer(current: &str, tag: &str) -> bool {
    matches!((version(current), version(tag)), (Some(a), Some(b)) if b > a)
}

/// The version known since less than a day ago. A clock that was set back asks again.
fn known(kept: &str, now: u64) -> Option<&str> {
    let (at, tag) = kept.split_once(' ')?;
    let age = now.checked_sub(at.parse().ok()?)?;
    (age < DAY).then_some(tag)
}

fn ask() -> Option<String> {
    let body = http::get(LATEST, None).ok()?;
    let v: serde_json::Value = serde_json::from_slice(&body).ok()?;
    let tag = v["tag_name"].as_str()?;
    version(tag).map(|_| tag.to_string())
}

/// The newer version, such as "1.2.0". Not being able to ask is not told.
#[tauri::command]
pub async fn update() -> Option<String> {
    if !settings::load().updates {
        return None;
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
    let kept = store::setting(KEY);
    let tag = match known(&kept, now) {
        Some(tag) => tag.to_string(),
        None => {
            let tag = tauri::async_runtime::spawn_blocking(ask).await.ok()??;
            store::set_setting(KEY, &format!("{now} {tag}"));
            tag
        }
    };
    newer(env!("CARGO_PKG_VERSION"), &tag).then(|| tag.trim_start_matches('v').to_string())
}

#[tauri::command]
pub fn update_open() {
    crate::toggles::open_settings(PAGE);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions_by_number() {
        assert!(newer("1.0.9", "v1.0.10"));
        assert!(newer("1.9.0", "2.0.0"));
        assert!(!newer("1.1.0", "v1.1.0"));
        assert!(!newer("1.1.0", "v1.0.9"));
        for odd in ["", "v2", "2.0", "2.0.0-beta", "2.0.0.1", "latest"] {
            assert!(!newer("1.0.0", odd), "{odd}");
        }
    }

    #[test]
    fn asks_once_a_day() {
        assert_eq!(known("1000 v1.1.0", 1000 + DAY - 1), Some("v1.1.0"));
        assert_eq!(known("1000 v1.1.0", 1000 + DAY), None);
        assert_eq!(known("1000 v1.1.0", 999), None);
        assert_eq!(known("", 5), None);
    }

    #[test]
    #[ignore = "needs the internet"]
    fn live_github_names_a_version() {
        assert!(ask().is_some());
    }
}

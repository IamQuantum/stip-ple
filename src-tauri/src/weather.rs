//! Weather for one place the person typed, from Open-Meteo. Asked for only while the Sheet is open.

use crate::{google::encode, store};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::ffi::c_void;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use windows::Win32::Foundation::{E_FAIL, E_INVALIDARG};
use windows::Win32::Networking::WinHttp::*;
use windows::core::{Error, HSTRING, w};

const PLACE: &str = "weather-place";
const FRESH: Duration = Duration::from_secs(30 * 60);
/// Milliseconds for each step of one try.
const TRY: i32 = 6000;
const FAILED: &str = "Can't get the weather";

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Place {
    pub name: String,
    pub region: String,
    pub lat: f64,
    pub lon: f64,
}

#[derive(Clone, Serialize, PartialEq, Debug)]
pub struct Weather {
    pub place: String,
    pub now: i32,
    pub high: i32,
    pub low: i32,
    pub sky: &'static str,
    /// When it was so, in the place's own time.
    pub at: String,
    /// It couldn't be asked for again since.
    pub old: bool,
}

/// The last answer and the place it is for.
static LAST: Mutex<Option<(Place, Instant, Weather)>> = Mutex::new(None);

/// WMO weather codes.
fn sky(code: i64) -> &'static str {
    match code {
        0 => "Clear",
        1 | 2 => "Partly cloudy",
        3 => "Cloudy",
        45..=48 => "Fog",
        51..=57 => "Drizzle",
        61..=67 | 80..=82 => "Rain",
        71..=77 | 85 | 86 => "Snow",
        95..=99 => "Storm",
        _ => "",
    }
}

fn read(place: &Place, body: &[u8]) -> Option<Weather> {
    let v: Value = serde_json::from_slice(body).ok()?;
    let degrees = |v: &Value| v.as_f64().map(|d| d.round() as i32);
    let current = &v["current"];
    Some(Weather {
        place: place.name.clone(),
        now: degrees(&current["temperature_2m"])?,
        high: degrees(&v["daily"]["temperature_2m_max"][0])?,
        low: degrees(&v["daily"]["temperature_2m_min"][0])?,
        sky: sky(current["weather_code"].as_i64().unwrap_or(-1)),
        at: current["time"].as_str()?.get(11..16)?.into(),
        old: false,
    })
}

fn read_places(body: &[u8]) -> Vec<Place> {
    let v: Value = serde_json::from_slice(body).unwrap_or_default();
    let text = |p: &Value, k: &str| p[k].as_str().unwrap_or_default().to_string();
    v["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let parts = [text(p, "admin1"), text(p, "country")];
            Some(Place {
                name: text(p, "name"),
                region: parts
                    .into_iter()
                    .filter(|t| !t.is_empty())
                    .collect::<Vec<_>>()
                    .join(", "),
                lat: p["latitude"].as_f64()?,
                lon: p["longitude"].as_f64()?,
            })
        })
        .collect()
}

fn places_url(name: &str) -> String {
    format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={}&count=5",
        encode(name.trim())
    )
}

fn weather_url(p: &Place) -> String {
    format!(
        "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}\
         &current=temperature_2m,weather_code&daily=temperature_2m_max,temperature_2m_min\
         &forecast_days=1&timezone=auto",
        p.lat, p.lon
    )
}

struct Handle(*mut c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// `http::get` can't be used here: Windows' other client refuses api.open-meteo.com with
/// ERROR_INTERNET_SECURE_FAILURE, without naming a fault in its valid certificate (seen
/// 2026-12-22). The certificate and its revocation are checked here too.
fn get(url: &str) -> windows::core::Result<Vec<u8>> {
    let handle = |h: *mut c_void| {
        if h.is_null() {
            Err(Error::from_thread())
        } else {
            Ok(Handle(h))
        }
    };
    let (host, path) = url
        .strip_prefix("https://")
        .and_then(|u| u.split_at_checked(u.find('/')?))
        .ok_or(Error::from(E_INVALIDARG))?;
    unsafe {
        let session = handle(WinHttpOpen(
            w!("Mozilla/5.0"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            None,
            None,
            0,
        ))?;
        WinHttpSetTimeouts(session.0, TRY, TRY, TRY, TRY)?;
        let host = HSTRING::from(host);
        let server = handle(WinHttpConnect(
            session.0,
            &host,
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        ))?;
        let request = handle(WinHttpOpenRequest(
            server.0,
            w!("GET"),
            &HSTRING::from(path),
            None,
            None,
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        WinHttpSetOption(
            Some(request.0),
            WINHTTP_OPTION_ENABLE_FEATURE,
            Some(&WINHTTP_ENABLE_SSL_REVOCATION.to_ne_bytes()),
        )?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())?;
        let mut body = Vec::new();
        let mut piece = [0u8; 8192];
        loop {
            let mut size = 0;
            WinHttpReadData(
                request.0,
                piece.as_mut_ptr().cast(),
                piece.len() as u32,
                &mut size,
            )?;
            if size == 0 {
                return Ok(body); // an error's text is no weather, so its status isn't needed
            }
            body.extend_from_slice(&piece[..size as usize]);
            if body.len() > 1 << 20 {
                return Err(E_FAIL.into());
            }
        }
    }
}

/// Several short tries: a connection that hangs often works the next time.
fn fetch(url: &str) -> Option<Vec<u8>> {
    (0..3).find_map(|_| get(url).ok())
}

/// None before a place was chosen. When it can't be asked for, the last answer, marked old.
#[tauri::command]
pub async fn weather() -> Result<Option<Weather>, String> {
    let Ok(place) = serde_json::from_str::<Place>(&store::setting(PLACE)) else {
        return Ok(None);
    };
    let last = LAST.lock().unwrap().clone().filter(|l| l.0 == place);
    if let Some((_, at, w)) = &last
        && at.elapsed() < FRESH
    {
        return Ok(Some(w.clone()));
    }
    let new = fetch(&weather_url(&place)).and_then(|body| read(&place, &body));
    match (new, last) {
        (Some(w), _) => {
            *LAST.lock().unwrap() = Some((place, Instant::now(), w.clone()));
            Ok(Some(w))
        }
        (None, Some((_, _, w))) => Ok(Some(Weather { old: true, ..w })),
        (None, None) => Err(FAILED.into()),
    }
}

#[tauri::command]
pub async fn weather_places(name: String) -> Result<Vec<Place>, String> {
    fetch(&places_url(&name))
        .map(|body| read_places(&body))
        .ok_or("Can't look for places now".into())
}

#[tauri::command]
pub async fn weather_set(app: AppHandle, place: Place) {
    store::set_setting(PLACE, &serde_json::to_string(&place).unwrap_or_default());
    let _ = app.emit("weather-place", ()); // the pill can show it too
}

#[cfg(test)]
mod tests {
    use super::*;

    fn london() -> Place {
        Place {
            name: "London".into(),
            region: String::new(),
            lat: 51.5,
            lon: -0.12,
        }
    }

    #[test]
    fn reads_an_answer() {
        let body =
            br#"{"current":{"time":"2026-12-22T06:45","temperature_2m":5.3,"weather_code":2},
            "daily":{"temperature_2m_max":[8.5],"temperature_2m_min":[-0.4]}}"#;
        let w = read(&london(), body).unwrap();
        assert_eq!((w.now, w.high, w.low), (5, 9, 0));
        assert_eq!(
            (w.place.as_str(), w.sky, w.at.as_str()),
            ("London", "Partly cloudy", "06:45")
        );
        assert_eq!(serde_json::to_value(&w).unwrap()["low"].to_string(), "0"); // not -0
        assert!(read(&london(), b"{}").is_none());
        assert!(read(&london(), b"<html>").is_none());
    }

    #[test]
    fn every_code_has_a_word() {
        let groups: [(&[i64], &str); 8] = [
            (&[0], "Clear"),
            (&[1, 2], "Partly cloudy"),
            (&[3], "Cloudy"),
            (&[45, 48], "Fog"),
            (&[51, 53, 55, 56, 57], "Drizzle"),
            (&[61, 63, 65, 66, 67, 80, 81, 82], "Rain"),
            (&[71, 73, 75, 77, 85, 86], "Snow"),
            (&[95, 96, 99], "Storm"),
        ];
        for (codes, word) in groups {
            for c in codes {
                assert_eq!(sky(*c), word, "{c}");
            }
        }
        assert_eq!(sky(-1), "");
    }

    #[test]
    fn place_names_are_escaped() {
        let url = places_url(" São Paulo & co ");
        assert!(
            url.ends_with("?name=S%C3%A3o%20Paulo%20%26%20co&count=5"),
            "{url}"
        );
    }

    #[test]
    fn no_match_is_an_empty_list() {
        assert!(read_places(br#"{"generationtime_ms":0.1}"#).is_empty());
        let one = read_places(
            br#"{"results":[{"name":"London","admin1":"Ontario","country":"Canada","latitude":42.9,"longitude":-81.2},{"name":"broken"}]}"#,
        );
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].region, "Ontario, Canada");
    }

    #[test]
    #[ignore = "asks Open-Meteo"]
    fn live_weather_for_london() {
        let body = fetch(&places_url("London")).unwrap();
        let place = read_places(&body).remove(0);
        let body = fetch(&weather_url(&place)).unwrap();
        assert_eq!(read(&place, &body).unwrap().place, "London");
    }
}

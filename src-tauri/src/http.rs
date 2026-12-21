//! HTTPS requests through Windows' own client. Errors name the host only: links and tokens
//! must never reach a log or the screen.

use std::sync::mpsc;
use std::time::Duration;
use windows::Foundation::Uri;
use windows::Storage::Streams::DataReader;
use windows::Storage::Streams::UnicodeEncoding;
use windows::Web::Http::{HttpClient, HttpMethod, HttpRequestMessage, HttpStringContent};
use windows::core::HSTRING;

const TIMEOUT: Duration = Duration::from_secs(15);

fn send(
    url: &str,
    bearer: Option<&str>,
    body: Option<(&str, &str)>,
    timeout: Duration,
) -> Result<(u16, Vec<u8>), String> {
    let uri = Uri::CreateUri(&HSTRING::from(url)).map_err(|_| "Bad address".to_string())?;
    let host = uri.Host().map(|h| h.to_string()).unwrap_or_default();
    let run = || -> windows::core::Result<Option<(u16, Vec<u8>)>> {
        let method = if body.is_some() {
            HttpMethod::Post()?
        } else {
            HttpMethod::Get()?
        };
        let req = HttpRequestMessage::Create(&method, &uri)?;
        let headers = req.Headers()?;
        headers.TryAppendWithoutValidation(
            &HSTRING::from("User-Agent"),
            &HSTRING::from("Mozilla/5.0"),
        )?;
        if let Some(t) = bearer {
            headers.TryAppendWithoutValidation(
                &HSTRING::from("Authorization"),
                &HSTRING::from(format!("Bearer {t}")),
            )?;
        }
        if let Some((kind, text)) = body {
            req.SetContent(
                &HttpStringContent::CreateFromStringWithEncodingAndMediaType(
                    &HSTRING::from(text),
                    UnicodeEncoding::Utf8,
                    &HSTRING::from(kind),
                )?,
            )?;
        }
        let op = HttpClient::new()?.SendRequestAsync(&req)?;
        let (tx, rx) = mpsc::channel();
        op.when(move |r| {
            let _ = tx.send(r);
        })?;
        let Ok(res) = rx.recv_timeout(timeout) else {
            let _ = op.Cancel();
            return Ok(None);
        };
        let res = res?;
        let buf = res.Content()?.ReadAsBufferAsync()?.join()?;
        let mut bytes = vec![0u8; buf.Length()? as usize];
        DataReader::FromBuffer(&buf)?.ReadBytes(&mut bytes)?;
        Ok(Some((res.StatusCode()?.0 as u16, bytes)))
    };
    match run() {
        Ok(Some(r)) => Ok(r),
        Ok(None) => Err(format!("{host} did not answer in time")),
        Err(_) => Err(format!("Can't reach {host}")),
    }
}

/// The body of a successful answer.
pub fn get(url: &str, bearer: Option<&str>) -> Result<Vec<u8>, String> {
    get_within(url, bearer, TIMEOUT)
}

pub fn get_within(url: &str, bearer: Option<&str>, timeout: Duration) -> Result<Vec<u8>, String> {
    match send(url, bearer, None, timeout)? {
        (200..=299, body) => Ok(body),
        (code, _) => Err(format!("HTTP {code}")),
    }
}

pub fn post(url: &str, content_type: &str, body: &str) -> Result<(u16, String), String> {
    let (code, bytes) = send(url, None, Some((content_type, body)), TIMEOUT)?;
    Ok((code, String::from_utf8_lossy(&bytes).into_owned()))
}

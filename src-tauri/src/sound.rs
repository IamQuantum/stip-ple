//! The click for Pulses and toggles, made here. The page asks for it only when it is wanted.

use crate::settings;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::{AppHandle, Manager};
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
use windows::core::PCWSTR;

const RATE: u32 = 44_100;
/// Silence first: a sound device that was asleep swallows the start.
const LEAD: u32 = RATE * 20 / 1000;
/// Silence last: Windows often stops before the end of a wave, which swallowed the whole Tick.
const TAIL: u32 = RATE * 100 / 1000;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Style {
    Tick,
    Pop,
    #[serde(other)]
    Soft,
}

/// A 16-bit mono WAV file: a short tone that dies away. `volume` is 0 to 100.
fn click_wave(style: Style, volume: u8) -> Vec<u8> {
    // start and end pitch, how fast it dies away, how long it is in ms
    let (from, to, fade, ms) = match style {
        Style::Soft => (1200.0, 1200.0, 50.0, 70),
        Style::Tick => (2200.0, 2200.0, 80.0, 50),
        Style::Pop => (850.0, 320.0, 45.0, 80),
    };
    let length = RATE * ms / 1000;
    // squared: the ear hears that as even steps
    let loud = 0.9 * (volume.min(100) as f32 / 100.0).powi(2);
    let data = (LEAD + length + TAIL) * 2;
    let mut wav = Vec::with_capacity(44 + data as usize);
    wav.extend(b"RIFF");
    wav.extend((36 + data).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes()); // PCM
    wav.extend(1u16.to_le_bytes()); // mono
    wav.extend(RATE.to_le_bytes());
    wav.extend((RATE * 2).to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(data.to_le_bytes());
    wav.resize(wav.len() + LEAD as usize * 2, 0);
    let mut turn = 0f32;
    for i in 0..length {
        let (t, part) = (i as f32 / RATE as f32, i as f32 / length as f32);
        // no jump at either end, which would crackle
        let shape = (t / 0.001).min(1.0) * (1.0 - part) * (-t * fade).exp();
        let v = (turn * std::f32::consts::TAU).sin() * shape * loud;
        turn += (from + (to - from) * part) / RATE as f32;
        wav.extend(((v * i16::MAX as f32) as i16).to_le_bytes());
    }
    wav.resize(wav.len() + TAIL as usize * 2, 0);
    wav
}

/// Silent while the bar is hidden: a full-screen film or game is on.
#[tauri::command]
pub async fn click(app: AppHandle) {
    let seen = app
        .get_webview_window("bar")
        .is_some_and(|b| b.is_visible().unwrap_or(false));
    if !seen || std::env::var_os("STIP_PLE_MUTED").is_some() {
        return;
    }
    let s = settings::load();
    play(click_wave(s.sound_style, s.sound_volume));
}

fn play(wave: Vec<u8>) -> bool {
    // Windows reads it while it plays: the last one stays until the next has taken its place
    static PLAYING: Mutex<Vec<u8>> = Mutex::new(Vec::new());
    let mut playing = PLAYING.lock().unwrap();
    let started = unsafe {
        let _ = PlaySoundW(PCWSTR::null(), None, SND_ASYNC); // stops reading the old one
        PlaySoundW(
            PCWSTR(wave.as_ptr().cast()),
            None,
            SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
        )
    };
    *playing = wave; // moving a Vec leaves its bytes where they are
    started.as_bool()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn samples(style: Style, volume: u8) -> Vec<i16> {
        let wav = click_wave(style, volume);
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(
            u32::from_le_bytes(wav[4..8].try_into().unwrap()) as usize,
            wav.len() - 8
        );
        wav[44..]
            .chunks(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]))
            .collect()
    }
    fn peak(s: &[i16]) -> f32 {
        s.iter().map(|s| s.unsigned_abs()).max().unwrap() as f32 / i16::MAX as f32
    }

    #[test]
    fn every_click_is_short_and_can_be_heard() {
        for style in [Style::Soft, Style::Tick, Style::Pop] {
            let s = samples(style, 80);
            let heard = s.iter().rposition(|v| *v != 0).unwrap();
            assert!(heard as u32 * 1000 / RATE <= 100, "{style:?}");
            // measured: Windows often drops the end of a wave, and so all of a short one
            assert!((s.len() - heard) as u32 * 1000 / RATE >= 100, "{style:?}");
            assert!((0.35..0.6).contains(&peak(&s)), "{style:?} {}", peak(&s));
            assert!(s[0] == 0 && s[heard].abs() < 100, "{style:?}");
        }
    }

    #[test]
    fn the_volume_goes_from_silent_to_full() {
        assert_eq!(peak(&samples(Style::Soft, 0)), 0.0);
        let (low, high) = (samples(Style::Soft, 40), samples(Style::Soft, 100));
        assert!(peak(&low) * 3.0 < peak(&high) && peak(&high) < 1.0);
        assert_eq!(high, samples(Style::Soft, 255));
    }

    #[test]
    #[ignore = "plays the clicks"]
    fn live_windows_takes_the_wave() {
        for style in [Style::Soft, Style::Tick, Style::Pop] {
            assert!(play(click_wave(style, 80)));
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
    }
}

//! Reads songs with Media Foundation, so that their sound can be shaped before Windows' player
//! gets it.

use crate::dsp::{Meter, SHAPE, Shaper};
use std::path::Path;
use std::sync::{Arc, Mutex, Once};
use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Media::Core::{
    AudioStreamDescriptor, MediaSource, MediaStreamSample, MediaStreamSource,
    MediaStreamSourceErrorStatus, MediaStreamSourceSampleRequestedEventArgs,
    MediaStreamSourceStartingEventArgs,
};
use windows::Media::MediaProperties::AudioEncodingProperties;
use windows::Storage::Streams::DataWriter;
use windows::Win32::Media::MediaFoundation::{
    IMFSourceReader, MF_API_VERSION, MF_MT_AUDIO_NUM_CHANNELS, MF_MT_AUDIO_SAMPLES_PER_SECOND,
    MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_PD_DURATION, MF_SDK_VERSION,
    MF_SOURCE_READER_FIRST_AUDIO_STREAM, MF_SOURCE_READER_MEDIASOURCE, MFAudioFormat_Float,
    MFCreateMediaType, MFCreateSourceReaderFromURL, MFMediaType_Audio, MFSTARTUP_LITE, MFStartup,
};
use windows::core::{GUID, HSTRING, Ref, Result, h};

const AUDIO: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
/// Silence after a song: Windows drops the last 45 ms of a source like ours (measured
/// 2026-12-28), and the shaper is 5 ms late.
const TAIL_MS: usize = 55;

struct Reader {
    from: IMFSourceReader,
    rate: u32,
    channels: usize,
}

// Media Foundation's readers may be used from any thread, one at a time
unsafe impl Send for Reader {}

/// A piece of the song and when it starts, in 100 ns.
type Piece = (Vec<f32>, i64);

impl Reader {
    fn open(path: &Path) -> Result<Self> {
        static START: Once = Once::new();
        let version = (MF_SDK_VERSION << 16) | MF_API_VERSION;
        START.call_once(|| {
            let _ = unsafe { MFStartup(version, MFSTARTUP_LITE) };
        });
        unsafe {
            let from = MFCreateSourceReaderFromURL(&HSTRING::from(path), None)?;
            let kind = MFCreateMediaType()?;
            kind.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            kind.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Float)?;
            from.SetCurrentMediaType(AUDIO, None, &kind)?;
            let kind = from.GetCurrentMediaType(AUDIO)?;
            Ok(Reader {
                rate: kind.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)?,
                channels: kind.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)?.max(1) as usize,
                from,
            })
        }
    }

    fn length(&self) -> Result<i64> {
        let source = MF_SOURCE_READER_MEDIASOURCE.0 as u32;
        let length = unsafe {
            self.from
                .GetPresentationAttribute(source, &MF_PD_DURATION)?
        };
        Ok(u64::try_from(&length)? as i64)
    }

    fn go(&self, to: i64) -> Result<()> {
        unsafe { self.from.SetCurrentPosition(&GUID::zeroed(), &to.into()) }
    }

    /// None at the end.
    fn next(&self) -> Result<Option<Piece>> {
        let (mut flags, mut at, mut sample) = (0, 0, None);
        unsafe {
            self.from.ReadSample(
                AUDIO,
                0,
                None,
                Some(&mut flags),
                Some(&mut at),
                Some(&mut sample),
            )?;
            let Some(sample) = sample else {
                return Ok(None);
            };
            let buffer = sample.ConvertToContiguousBuffer()?;
            let (mut start, mut bytes) = (std::ptr::null_mut(), 0);
            buffer.Lock(&mut start, None, Some(&mut bytes))?;
            let sound = std::slice::from_raw_parts(start as *const f32, bytes as usize / 4);
            let sound = sound.to_vec();
            buffer.Unlock()?;
            Ok(Some((sound, at)))
        }
    }
}

/// How much louder or quieter the song should be, in dB. Reads all of it: about a second.
pub fn level(path: &Path) -> Result<f64> {
    let reader = Reader::open(path)?;
    let mut meter = Meter::new(reader.rate, reader.channels);
    while let Some((sound, _)) = reader.next()? {
        meter.hear(&sound);
    }
    Ok(meter.level())
}

struct Song {
    reader: Reader,
    shaper: Shaper,
    /// Where the next piece starts, in 100 ns.
    at: i64,
    /// Nothing was read since the start or a jump.
    fresh: bool,
    over: bool,
}

impl Song {
    fn sample(&mut self) -> Result<Option<MediaStreamSample>> {
        let (rate, channels) = (self.reader.rate, self.reader.channels);
        let mut sound = Vec::new();
        while sound.is_empty() {
            let piece = match self.reader.next()? {
                Some((piece, at)) => {
                    if std::mem::take(&mut self.fresh) {
                        self.at = at;
                    }
                    piece
                }
                None if self.over => return Ok(None),
                None => {
                    self.over = true;
                    vec![0.0; rate as usize * TAIL_MS / 1000 * channels]
                }
            };
            sound = self.shaper.run(&piece, *SHAPE.lock().unwrap());
        }
        let bytes: Vec<u8> = sound.iter().flat_map(|x| x.to_le_bytes()).collect();
        let writer = DataWriter::new()?;
        writer.WriteBytes(&bytes)?;
        let time = |t| TimeSpan { Duration: t };
        let sample = MediaStreamSample::CreateFromBuffer(&writer.DetachBuffer()?, time(self.at))?;
        let length = (sound.len() / channels) as i64 * 10_000_000 / rate as i64;
        sample.SetDuration(time(length))?;
        self.at += length;
        Ok(Some(sample))
    }
}

/// The song for Windows' player. `level`: what `level` found.
pub fn source(path: &Path, level: f64) -> Result<MediaSource> {
    let reader = Reader::open(path)?;
    let (rate, channels) = (reader.rate, reader.channels);
    let kind = AudioEncodingProperties::new()?;
    kind.SetSubtype(h!("Float"))?;
    kind.SetSampleRate(rate)?;
    kind.SetChannelCount(channels as u32)?;
    kind.SetBitsPerSample(32)?;
    kind.SetBitrate(rate * channels as u32 * 32)?;
    let stream = AudioStreamDescriptor::Create(&kind)?;
    let source = MediaStreamSource::CreateFromDescriptor(&stream)?;
    source.SetCanSeek(true)?;
    source.SetDuration(TimeSpan {
        Duration: reader.length()?,
    })?;
    // or a change of the equalizer is heard late
    source.SetBufferTime(TimeSpan {
        Duration: 1_000_000,
    })?;
    let song = Arc::new(Mutex::new(Song {
        shaper: Shaper::new(rate, channels, level),
        reader,
        at: 0,
        fresh: true,
        over: false,
    }));
    let moved = song.clone();
    source.Starting(&TypedEventHandler::new(
        move |_, a: Ref<MediaStreamSourceStartingEventArgs>| {
            let request = a.ok()?.Request()?;
            // no position: it goes on where it was
            if let Ok(to) = request.StartPosition().and_then(|p| p.Value()) {
                let mut song = moved.lock().unwrap();
                song.reader.go(to.Duration)?;
                song.shaper.reset();
                song.fresh = true;
                song.over = false;
                request.SetActualStartPosition(to)?;
            }
            Ok(())
        },
    ))?;
    source.SampleRequested(&TypedEventHandler::new(
        move |s: Ref<MediaStreamSource>, a: Ref<MediaStreamSourceSampleRequestedEventArgs>| {
            match song.lock().unwrap().sample() {
                Ok(Some(sample)) => a.ok()?.Request()?.SetSample(&sample),
                Ok(None) => Ok(()),
                // the player then sees a song that failed, not one that ended early
                Err(_) => s
                    .ok()?
                    .NotifyError(MediaStreamSourceErrorStatus::DecodeError),
            }
        },
    ))?;
    MediaSource::CreateFromMediaStreamSource(&source)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_song_from_any_place_and_measures_it() {
        // one second of 16-bit sound, 8000 a second, at a tenth of full scale
        let path = std::env::temp_dir().join(format!("stip-ple-{}.wav", std::process::id()));
        let sound =
            (0..8000).flat_map(|i| (((i as f64 * 0.7).sin() * 3277.0) as i16).to_le_bytes());
        let mut wav = b"RIFF".to_vec();
        for n in [
            16036u32, 0x45564157, 0x20746d66, 16, 0x00010001, 8000, 16000, 0x00100002,
        ] {
            wav.extend(n.to_le_bytes());
        }
        wav.extend(b"data");
        wav.extend(16000u32.to_le_bytes());
        wav.extend(sound);
        std::fs::write(&path, wav).unwrap();
        let reader = Reader::open(&path).unwrap();
        assert_eq!((reader.rate, reader.channels), (8000, 1));
        assert_eq!(reader.length().unwrap(), 10_000_000);
        reader.go(5_000_000).unwrap();
        let mut heard = 0;
        while let Some((sound, _)) = reader.next().unwrap() {
            heard += sound.len();
        }
        assert!((3500..=4500).contains(&heard), "{heard}");
        drop(reader);
        assert_eq!(level(&path).unwrap(), 6.0);
        std::fs::remove_file(&path).unwrap();
        assert!(level(&path).is_err());
    }
}

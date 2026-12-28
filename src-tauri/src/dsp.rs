//! What is done to the sound of a song: the equalizer, one loudness for all songs, and a limiter
//! that turns down only the short peaks that would distort.

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::f64::consts::TAU;
use std::sync::Mutex;

/// The middle of each band, in Hz.
const BANDS: [f64; 7] = [60.0, 150.0, 400.0, 1000.0, 2400.0, 6000.0, 12000.0];
/// How much of a song's loudness is around each band, as the ear counts it.
const SHARE: [f64; 7] = [0.17, 0.2, 0.2, 0.18, 0.13, 0.08, 0.04];
const MOST: i8 = 12;
/// Where all songs are brought to, in LUFS: about where today's loud ones are (measured
/// 2026-12-28: -7 to -14), so that they lose little.
const TARGET: f64 = -9.0;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(default)]
pub struct Shape {
    /// dB per band
    pub bands: [i8; 7],
    /// Every song about as loud as the others.
    pub even: bool,
}

impl Default for Shape {
    fn default() -> Self {
        Shape {
            bands: [0; 7],
            even: true,
        }
    }
}

impl Shape {
    pub fn checked(mut self) -> Self {
        self.bands = self.bands.map(|b| b.clamp(-MOST, MOST));
        self
    }
}

/// What the person chose; the song that plays looks at it all the time.
pub static SHAPE: Mutex<Shape> = Mutex::new(Shape {
    bands: [0; 7],
    even: true,
});

fn ratio(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// One filter; the formulas are from the "Audio EQ Cookbook".
#[derive(Clone, Copy)]
struct Biquad([f64; 5]);

impl Biquad {
    fn new(b: [f64; 3], a: [f64; 3]) -> Self {
        Biquad([
            b[0] / a[0],
            b[1] / a[0],
            b[2] / a[0],
            a[1] / a[0],
            a[2] / a[0],
        ])
    }

    fn peak(rate: f64, hz: f64, q: f64, db: f64) -> Self {
        let (sin, cos) = (TAU * hz / rate).sin_cos();
        let (alpha, a) = (sin / (2.0 * q), ratio(db / 2.0));
        Self::new(
            [1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a],
            [1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a],
        )
    }

    /// The first filter of BS.1770: what the head does to high tones. The standard gives numbers
    /// for 48000 Hz only; this is the formula behind them.
    fn head(rate: f64) -> Self {
        let k = (TAU / 2.0 * 1681.974450955533 / rate).tan();
        let (kq, high) = (k / 0.7071752369554196, ratio(3.999843853973347));
        let middle = high.powf(0.4996667741545416);
        Self::new(
            [
                high + middle * kq + k * k,
                2.0 * (k * k - high),
                high - middle * kq + k * k,
            ],
            [1.0 + kq + k * k, 2.0 * (k * k - 1.0), 1.0 - kq + k * k],
        )
    }

    fn high_pass(rate: f64, hz: f64, q: f64) -> Self {
        let (sin, cos) = (TAU * hz / rate).sin_cos();
        let alpha = sin / (2.0 * q);
        let b = 1.0 + cos;
        Self::new(
            [b / 2.0, -b, b / 2.0],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        )
    }

    /// How much a tone of this many Hz grows, as power.
    fn power(&self, rate: f64, hz: f64) -> f64 {
        let [b0, b1, b2, a1, a2] = self.0;
        let (sin, cos) = (TAU * hz / rate).sin_cos();
        let (sin2, cos2) = (2.0 * TAU * hz / rate).sin_cos();
        let size = |n: f64, x: f64, y: f64| {
            (n + x * cos + y * cos2).powi(2) + (x * sin + y * sin2).powi(2)
        };
        size(b0, b1, b2) / size(1.0, a1, a2)
    }

    fn run(&self, kept: &mut [f64; 2], x: f64) -> f64 {
        let [b0, b1, b2, a1, a2] = self.0;
        let y = b0 * x + kept[0];
        *kept = [b1 * x - a1 * y + kept[1], b2 * x - a2 * y];
        y
    }
}

/// The equalizer at one setting.
#[derive(Clone)]
struct Setting {
    shape: Shape,
    /// None while flat.
    filters: Option<[Biquad; 7]>,
    /// What the filters remember, for each channel.
    kept: Vec<[[f64; 2]; 7]>,
    gain: f64,
}

impl Setting {
    fn run(&mut self, channel: usize, x: f32) -> f64 {
        let mut y = x as f64;
        for (f, kept) in self.filters.iter().flatten().zip(&mut self.kept[channel]) {
            y = f.run(kept, y);
        }
        y * self.gain
    }
}

/// Looks 5 ms ahead and turns the sound down before a peak that is too high, so none is cut off.
struct Limiter {
    channels: usize,
    ahead: usize,
    /// How fast the sound comes back, per moment.
    back: f64,
    waiting: VecDeque<f64>,
    /// The lowest gains asked for lately, and when.
    low: VecDeque<(usize, f64)>,
    gain: f64,
    recent: VecDeque<f64>,
    sum: f64,
    moment: usize,
}

impl Limiter {
    fn new(rate: u32, channels: usize) -> Self {
        Limiter {
            channels,
            ahead: rate as usize / 200,
            back: 1.0 - (-1.0 / (0.12 * rate as f64)).exp(),
            waiting: VecDeque::new(),
            low: VecDeque::new(),
            gain: 1.0,
            recent: VecDeque::new(),
            sum: 0.0,
            moment: 0,
        }
    }

    fn run(&mut self, moment: &[f64], out: &mut Vec<f32>) {
        let peak = moment.iter().fold(1f64, |m, x| m.max(x.abs()));
        let want = 1.0 / peak;
        while self.low.back().is_some_and(|l| l.1 >= want) {
            self.low.pop_back();
        }
        self.low.push_back((self.moment, want));
        self.low.pop_front_if(|l| l.0 + self.ahead <= self.moment);
        self.moment += 1;
        self.gain += (1.0 - self.gain) * self.back;
        self.gain = self.gain.min(self.low[0].1);
        // the mean goes down gently and is there when the peak comes out
        self.recent.push_back(self.gain);
        self.sum += self.gain;
        self.waiting.extend(moment);
        if self.recent.len() < self.ahead {
            return;
        }
        let gain = self.sum / self.ahead as f64;
        self.sum -= self.recent.pop_front().unwrap_or(0.0);
        let ready = self.waiting.drain(..self.channels);
        out.extend(ready.map(|x| (x * gain).clamp(-1.0, 1.0) as f32));
    }
}

/// Shapes one song as it plays.
pub struct Shaper {
    rate: f64,
    channels: usize,
    /// dB that bring this song to the common loudness
    level: f64,
    now: Option<Setting>,
    limiter: Limiter,
}

impl Shaper {
    pub fn new(rate: u32, channels: usize, level: f64) -> Self {
        Shaper {
            rate: rate.into(),
            channels,
            level,
            now: None,
            limiter: Limiter::new(rate, channels),
        }
    }

    /// The song goes on from another place.
    pub fn reset(&mut self) {
        *self = Shaper::new(self.rate as u32, self.channels, self.level);
    }

    fn setting(&self, shape: Shape) -> Setting {
        let level = if shape.even { self.level } else { 0.0 };
        let band = |i: usize| Biquad::peak(self.rate, BANDS[i], 1.1, shape.bands[i].into());
        let filters: [Biquad; 7] = std::array::from_fn(band);
        let at = |hz: f64| {
            filters
                .iter()
                .map(|f| f.power(self.rate, hz))
                .product::<f64>()
        };
        let grown: f64 = BANDS.iter().zip(SHARE).map(|(hz, s)| at(*hz) * s).sum();
        let grown = 10.0 * grown.log10();
        // Louder: keep most of it, the limiter takes the peaks. Quieter: bring it all back.
        let back = if grown > 0.0 { 0.35 * grown } else { grown };
        let old = self.now.as_ref().filter(|s| s.filters.is_some());
        Setting {
            shape,
            filters: (shape.bands != [0; 7]).then_some(filters),
            kept: old.map_or_else(|| vec![[[0.0; 2]; 7]; self.channels], |s| s.kept.clone()),
            gain: ratio(level - back),
        }
    }

    /// `sound`: the channels of each moment side by side. It comes out 5 ms late: the first piece
    /// is shorter, and silence at the end brings out the rest.
    pub fn run(&mut self, sound: &[f32], shape: Shape) -> Vec<f32> {
        let changed = self.now.as_ref().is_none_or(|s| s.shape != shape);
        // a change goes over from one setting to the other, or it would click
        let mut old = None;
        if changed {
            let new = self.setting(shape);
            old = self.now.replace(new);
        }
        let mut out = Vec::with_capacity(sound.len());
        let Some(now) = &mut self.now else {
            return out;
        };
        let mut shaped = vec![0.0; self.channels];
        let moments = (sound.len() / self.channels).max(1) as f64;
        for (moment, sound) in sound.chunks_exact(self.channels).enumerate() {
            for (channel, (x, y)) in sound.iter().zip(&mut shaped).enumerate() {
                *y = now.run(channel, *x);
                if let Some(old) = &mut old {
                    let part = moment as f64 / moments;
                    *y = *y * part + old.run(channel, *x) * (1.0 - part);
                }
            }
            self.limiter.run(&shaped, &mut out);
        }
        out
    }
}

/// Measures how loud a whole song is, after ITU-R BS.1770.
pub struct Meter {
    channels: usize,
    filters: [Biquad; 2],
    kept: Vec<[[f64; 2]; 2]>,
    /// Power of each tenth of a second.
    tenths: Vec<f64>,
    sum: f64,
    seen: usize,
    tenth: usize,
}

impl Meter {
    pub fn new(rate: u32, channels: usize) -> Self {
        let r = rate.into();
        Meter {
            channels,
            filters: [Biquad::head(r), Biquad::high_pass(r, 38.1, 0.5)],
            kept: vec![[[0.0; 2]; 2]; channels],
            tenths: Vec::new(),
            sum: 0.0,
            seen: 0,
            tenth: rate as usize / 10,
        }
    }

    pub fn hear(&mut self, sound: &[f32]) {
        for moment in sound.chunks_exact(self.channels) {
            for (x, kept) in moment.iter().zip(&mut self.kept) {
                let y = self.filters[0].run(&mut kept[0], *x as f64);
                self.sum += self.filters[1].run(&mut kept[1], y).powi(2);
            }
            self.seen += 1;
            if self.seen == self.tenth {
                self.tenths.push(self.sum / self.tenth as f64);
                (self.sum, self.seen) = (0.0, 0);
            }
        }
    }

    /// LUFS; None for silence, and for less than 0.4 s.
    fn loudness(&self) -> Option<f64> {
        let lufs = |power: f64| -0.691 + 10.0 * power.log10();
        let blocks = self.tenths.windows(4).map(|w| w.iter().sum::<f64>() / 4.0);
        let mean = |above: f64| {
            let loud: Vec<f64> = blocks.clone().filter(|b| lufs(*b) > above).collect();
            (!loud.is_empty()).then(|| lufs(loud.iter().sum::<f64>() / loud.len() as f64))
        };
        mean(mean(-70.0)? - 10.0)
    }

    /// dB that bring the song to the common loudness.
    pub fn level(&self) -> f64 {
        self.loudness()
            .map_or(0.0, |l| (TARGET - l).clamp(-12.0, 6.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48000;

    fn tone(hz: f64, loud: f64, seconds: usize) -> Vec<f32> {
        let at = |i: usize| (loud * (i as f64 * hz / RATE as f64 * TAU).sin()) as f32;
        (0..RATE as usize * seconds)
            .flat_map(|i| [at(i); 2])
            .collect()
    }
    fn peak(sound: &[f32]) -> f64 {
        // the first half second is the filter settling
        sound[RATE as usize..]
            .iter()
            .fold(0f32, |m, x| m.max(x.abs())) as f64
    }
    /// In pieces, as a song comes.
    fn play(sound: &[f32], shaper: &mut Shaper, shape: impl Fn(usize) -> Shape) -> Vec<f32> {
        let pieces = sound.chunks(1920).enumerate();
        pieces.flat_map(|(i, p)| shaper.run(p, shape(i))).collect()
    }
    /// How a quiet tone comes out, in dB.
    fn shaped(hz: f64, bands: [i8; 7], level: f64, even: bool) -> f64 {
        let mut shaper = Shaper::new(RATE, 2, level);
        let s = play(&tone(hz, 0.05, 2), &mut shaper, |_| Shape { bands, even });
        20.0 * (peak(&s) / 0.05).log10()
    }
    fn near(a: f64, b: f64, by: f64) {
        assert!((a - b).abs() < by, "{a} is not {b}");
    }

    const FLAT: Shape = Shape {
        bands: [0; 7],
        even: false,
    };
    const BASS: [i8; 7] = [8, 8, 4, 0, 0, 0, 0];

    #[test]
    fn a_flat_equalizer_changes_nothing_and_loses_nothing() {
        let mut s = tone(440.0, 1.0, 1);
        let whole = s.len();
        s.extend(vec![0.0; 4800]); // the silence after a song
        let out = play(&s, &mut Shaper::new(RATE, 2, -9.0), |_| FLAT);
        assert!(out.len() >= whole && out[..whole] == s[..whole]);
    }

    #[test]
    fn more_bass_is_more_bass_and_the_voices_stay() {
        assert!(shaped(60.0, BASS, 0.0, false) > 5.0);
        assert!(shaped(150.0, BASS, 0.0, false) > 5.0);
        let voices = shaped(2000.0, BASS, 0.0, false);
        assert!((-3.5..0.0).contains(&voices), "{voices}");
        // less of everything is not quieter
        assert!(shaped(1000.0, [-8; 7], 0.0, false).abs() < 1.0);
    }

    #[test]
    fn even_loudness_moves_the_whole_song() {
        near(shaped(1000.0, [0; 7], -5.0, true), -5.0, 0.05);
        near(shaped(1000.0, [0; 7], -5.0, false), 0.0, 0.05);
    }

    #[test]
    fn a_loud_song_with_more_bass_is_turned_down_not_cut_off() {
        let s: Vec<f32> = tone(60.0, 0.6, 2)
            .iter()
            .zip(tone(1000.0, 0.4, 2))
            .map(|(a, b)| a + b)
            .collect();
        let shape = |_| Shape {
            bands: BASS,
            even: false,
        };
        let out = play(&s, &mut Shaper::new(RATE, 2, 0.0), shape);
        let most = peak(&out);
        assert!(most <= 1.0 && most > 0.9, "{most}");
        // a cut-off wave stays at the top for several moments
        let top = |w: &[f32]| w.iter().step_by(2).all(|x| x.abs() > 0.9999);
        assert!(!out.windows(8).any(top));
    }

    #[test]
    fn a_change_does_not_click() {
        let s = tone(100.0, 1.0, 2);
        let all = Shape {
            bands: [12; 7],
            even: true,
        };
        let shape = |i| if i % 9 > 4 { all } else { Shape::default() };
        let mut last = 0f32;
        for x in play(&s, &mut Shaper::new(RATE, 2, 6.0), shape)
            .iter()
            .step_by(2)
        {
            assert!(x.abs() <= 1.0 && x.is_finite());
            assert!((x - last).abs() < 0.05, "a jump from {last} to {x}");
            last = *x;
        }
    }

    fn level(sound: &[f32]) -> (f64, f64) {
        let mut m = Meter::new(RATE, 2);
        sound.chunks(1920).for_each(|p| m.hear(p));
        (m.loudness().unwrap_or(-99.0), m.level())
    }

    #[test]
    fn loudness_is_measured_as_the_standard_says() {
        // 997 Hz at -20 dB on both sides is -20 LUFS
        let (loud, up) = level(&tone(997.0, 0.1, 3));
        near(loud, -20.0, 0.2);
        near(up, 6.0, 0.01);
        near(level(&tone(997.0, 0.5, 3)).1, TARGET + 6.0, 0.2);
        // a long silence doesn't count
        let mut s = tone(997.0, 0.1, 3);
        s.extend(vec![0.0; RATE as usize * 20]);
        near(level(&s).0, -20.0, 0.3);
    }

    #[test]
    fn silence_is_left_alone() {
        assert_eq!(level(&vec![0.0; 96000]).1, 0.0);
        assert_eq!(level(&[]).1, 0.0);
    }

    #[test]
    fn bands_from_outside_are_limited() {
        let s = Shape {
            bands: [100, -100, 0, 0, 0, 0, 3],
            even: false,
        };
        assert_eq!(s.checked().bands, [12, -12, 0, 0, 0, 0, 3]);
    }
}

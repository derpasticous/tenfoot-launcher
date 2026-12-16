//! What music looks like in numbers, for the visualizer: sound in, 32 bands
//! from bass to treble, how strong the bass, the middle and the highs are,
//! and a pulse on each beat. Pure code, no devices: the daemon feeds it what
//! the PC plays, a film tool a WAV file ([`levels_of`]), the tests sine waves.
//!
//! The loudest of the last seconds counts as full, so quiet and loud players
//! fill the picture alike; silence stays still. A band jumps up at once and
//! sinks slowly, which is what the eye takes for "in time".

use crate::protocol::MusicLevels;

pub const BANDS: usize = 32;
/// The bands, evenly spaced to the ear from the first frequency to the last.
pub const LOWEST_HZ: f32 = 40.0;
pub const HIGHEST_HZ: f32 = 16_000.0;
/// Sound looked at for one picture: 85 ms at 48 kHz.
const WINDOW: usize = 4096;
/// The range shown under the loudest, in decibels.
const RANGE_DB: f32 = 42.0;
/// Highs are weaker in music: this much is added for each octave over 1 kHz,
/// and taken away for each one under it.
const TILT_DB: f32 = 2.2;
/// Under this it is silence (a full sine wave is 0 dB).
const SILENCE_DB: f32 = -66.0;
/// The loudest is never taken to be quieter than this, so hiss stays small.
const QUIETEST_TOP_DB: f32 = -42.0;
/// How fast the loudest is forgotten, in decibels a second.
const FORGET_DB: f32 = 1.5;
/// How long a band takes to rise and to sink (time constants, in seconds).
const RISE: f32 = 0.012;
const SINK: f32 = 0.16;
/// The pulse of a beat fades this fast.
const PULSE: f32 = 0.18;
/// A beat: the bass this much stronger than it was on average.
const BEAT_OVER: f32 = 1.35;
const BEAT_LEAST: f32 = 0.25;
/// Two beats are at least this far apart (240 a minute).
const BEAT_GAP: f32 = 0.25;
/// How long the average of the bass looks back.
const AVERAGE: f32 = 0.8;

/// One moment of the music; everything from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Levels {
    pub bands: [f32; BANDS],
    pub bass: f32,
    pub mid: f32,
    pub high: f32,
    /// 1 on a beat, then fading.
    pub beat: f32,
}

fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

impl From<&Levels> for MusicLevels {
    fn from(l: &Levels) -> MusicLevels {
        MusicLevels {
            bands: l.bands.map(byte),
            bass: byte(l.bass),
            mid: byte(l.mid),
            high: byte(l.high),
            beat: byte(l.beat),
        }
    }
}

impl From<&MusicLevels> for Levels {
    fn from(m: &MusicLevels) -> Levels {
        let part = |b: u8| f32::from(b) / 255.0;
        Levels {
            bands: m.bands.map(part),
            bass: part(m.bass),
            mid: part(m.mid),
            high: part(m.high),
            beat: part(m.beat),
        }
    }
}

/// The frequency at the lower edge of band `i` (`BANDS`: the end of the last).
pub fn band_edge(i: usize) -> f32 {
    LOWEST_HZ * (HIGHEST_HZ / LOWEST_HZ).powf(i as f32 / BANDS as f32)
}

/// Turns sound into [`Levels`]: push samples as they come, ask for a frame
/// as often as the picture is drawn.
pub struct Analyser {
    rate: f32,
    /// The last `WINDOW` samples, a ring.
    heard: Vec<f32>,
    at: usize,
    window: Vec<f32>,
    /// The spectrum's bins of each band, from and to (whole and part bins).
    spans: [(f32, f32); BANDS],
    levels: Levels,
    /// The loudest of the last seconds.
    top_db: f32,
    bass_average: f32,
    bass_before: f32,
    since_beat: f32,
    re: Vec<f32>,
    im: Vec<f32>,
}

impl Analyser {
    /// For mono sound at `rate` samples a second.
    pub fn new(rate: u32) -> Analyser {
        let rate = rate.max(8_000) as f32;
        let last_bin = (WINDOW / 2 - 1) as f32;
        let bin = |hz: f32| (hz * WINDOW as f32 / rate).min(last_bin);
        let hann = |i: usize| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / WINDOW as f32).cos();
        Analyser {
            rate,
            heard: vec![0.0; WINDOW],
            at: 0,
            window: (0..WINDOW).map(hann).collect(),
            spans: std::array::from_fn(|i| (bin(band_edge(i)), bin(band_edge(i + 1)))),
            levels: Levels::default(),
            top_db: QUIETEST_TOP_DB,
            bass_average: 0.0,
            bass_before: 0.0,
            since_beat: BEAT_GAP,
            re: vec![0.0; WINDOW],
            im: vec![0.0; WINDOW],
        }
    }

    pub fn push(&mut self, mono: &[f32]) {
        // Only the end of a long piece is looked at.
        for &s in &mono[mono.len().saturating_sub(WINDOW)..] {
            self.heard[self.at] = if s.is_finite() { s } else { 0.0 };
            self.at = (self.at + 1) % WINDOW;
        }
    }

    /// `seconds` without any sound (nothing plays: Windows then says nothing).
    pub fn push_silence(&mut self, seconds: f32) {
        let n = ((seconds * self.rate) as usize).min(WINDOW);
        for _ in 0..n {
            self.heard[self.at] = 0.0;
            self.at = (self.at + 1) % WINDOW;
        }
    }

    /// The levels now, `seconds` after the last frame.
    pub fn frame(&mut self, seconds: f32) -> Levels {
        let dt = seconds.clamp(0.001, 0.5);
        for i in 0..WINDOW {
            self.re[i] = self.heard[(self.at + i) % WINDOW] * self.window[i];
            self.im[i] = 0.0;
        }
        fft(&mut self.re, &mut self.im);

        let mut db = [0.0_f32; BANDS];
        for (i, out) in db.iter_mut().enumerate() {
            let octave = (band_edge(i) * band_edge(i + 1)).sqrt().log2() - 1_000.0_f32.log2();
            let tilt = TILT_DB * octave.clamp(-3.0, 4.0);
            *out = 20.0 * self.strength(self.spans[i]).max(1e-6).log10() + tilt;
        }
        let loudest = db.iter().copied().fold(f32::MIN, f32::max);
        self.top_db = (self.top_db - FORGET_DB * dt).max(loudest).max(QUIETEST_TOP_DB);

        let rise = 1.0 - (-dt / RISE).exp();
        let sink = 1.0 - (-dt / SINK).exp();
        for (level, db) in self.levels.bands.iter_mut().zip(db) {
            let to = if db < SILENCE_DB { 0.0 } else { (1.0 + (db - self.top_db) / RANGE_DB).clamp(0.0, 1.0) };
            // Differences between loud bands show, not only loud and quiet.
            let to = to.powf(1.35);
            *level += (to - *level) * if to > *level { rise } else { sink };
        }
        // Up to 160 Hz, 160 Hz to 2 kHz, the rest.
        let part = |from: usize, to: usize| {
            let part = &self.levels.bands[from..to];
            let loudest = part.iter().copied().fold(0.0, f32::max);
            0.5 * loudest + 0.5 * part.iter().sum::<f32>() / part.len() as f32
        };
        (self.levels.bass, self.levels.mid, self.levels.high) = (part(0, 7), part(7, 21), part(21, BANDS));
        self.beat(dt);
        self.levels
    }

    fn beat(&mut self, dt: f32) {
        let bass = self.levels.bass;
        self.since_beat += dt;
        self.levels.beat *= (-dt / PULSE).exp();
        // Only while it grows: the end of a long note is no beat.
        let grows = bass > std::mem::replace(&mut self.bass_before, bass);
        if grows && bass > BEAT_LEAST && bass > BEAT_OVER * self.bass_average && self.since_beat >= BEAT_GAP {
            self.levels.beat = 1.0;
            self.since_beat = 0.0;
        }
        self.bass_average += (bass - self.bass_average) * (1.0 - (-dt / AVERAGE).exp());
    }

    /// The strongest part of the spectrum between two places, which may lie
    /// inside one bin (the low bands are narrower than a bin).
    fn strength(&self, (from, to): (f32, f32)) -> f32 {
        // A full sine wave through the Hann window peaks at WINDOW / 4.
        let full = WINDOW as f32 / 4.0;
        let at = |bin: usize| self.re[bin].hypot(self.im[bin]) / full;
        let between = |place: f32| {
            let low = (place.floor() as usize).min(WINDOW / 2 - 2);
            let part = place - low as f32;
            at(low) * (1.0 - part) + at(low + 1) * part
        };
        let ends = between(from).max(between(to)).max(between((from + to) / 2.0));
        (from.ceil() as usize..=to.floor() as usize).map(at).fold(ends, f32::max)
    }
}

/// Fourier transform in place (radix 2; the length is a power of two).
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let half = len / 2;
        let step = -std::f32::consts::TAU / len as f32;
        for k in 0..half {
            let (sin, cos) = (step * k as f32).sin_cos();
            for a in (k..n).step_by(len) {
                let b = a + half;
                let (x, y) = (re[b] * cos - im[b] * sin, re[b] * sin + im[b] * cos);
                (re[b], im[b]) = (re[a] - x, im[a] - y);
                re[a] += x;
                im[a] += y;
            }
        }
        len *= 2;
    }
}

/// A whole piece of music (mono) as one [`Levels`] for each drawn frame, for
/// a film: frame `i` is the picture at `i / frames_a_second` seconds.
pub fn levels_of(mono: &[f32], rate: u32, frames_a_second: u32) -> Vec<Levels> {
    let fps = frames_a_second.max(1) as usize;
    let mut analyser = Analyser::new(rate);
    let frames = mono.len() * fps / rate.max(1) as usize;
    let place = |frame: usize| (frame * rate as usize / fps).min(mono.len());
    // The picture shows the middle of what it looks at, not its end.
    let ahead = WINDOW / 4;
    analyser.push(&mono[..ahead.min(mono.len())]);
    (0..frames)
        .map(|i| {
            let (from, to) = (place(i) + ahead, place(i + 1) + ahead);
            analyser.push(&mono[from.min(mono.len())..to.min(mono.len())]);
            if to > mono.len() {
                analyser.push_silence((to - from.max(mono.len())) as f32 / rate as f32);
            }
            analyser.frame(1.0 / fps as f32)
        })
        .collect()
}

/// Made-up music for the picture without a daemon (`--sample`, tests): a
/// steady beat at 122 a minute with a bass line and a slow melody.
pub fn sample(seconds: f32) -> Levels {
    let beat = seconds * 122.0 / 60.0;
    let since = beat.fract();
    let kick = (-since * 5.0).exp();
    let snare = if beat as i64 % 2 == 1 { (-since * 6.0).exp() } else { 0.0 };
    let hat = (-(beat * 2.0).fract() * 5.0).exp();
    let swell = 0.75 + 0.25 * (beat / 16.0 * std::f32::consts::TAU).sin();
    let hill = |x: f32, centre: f32, width: f32| (-((x - centre) / width).powi(2)).exp();
    let bands = std::array::from_fn(|i| {
        let x = i as f32 / (BANDS - 1) as f32;
        let voice = 0.46 + 0.18 * (beat * 0.39).sin();
        let shake = 0.5 + 0.5 * (seconds * (5.0 + 2.3 * i as f32 % 7.0) + i as f32 * 1.7).sin();
        let level = 0.95 * kick * hill(x, 0.07, 0.14)
            + 0.55 * hill(x, 0.17 + 0.06 * (beat * 0.25).floor().sin(), 0.10)
            + 0.62 * swell * hill(x, voice, 0.16) * (0.55 + 0.45 * shake)
            + 0.45 * snare * hill(x, 0.62, 0.22)
            + 0.50 * hat * hill(x, 0.90, 0.16) * (0.6 + 0.4 * shake)
            + 0.10 * shake;
        level.min(1.0)
    });
    Levels {
        bands,
        bass: (0.25 + 0.75 * kick).min(1.0),
        mid: (0.35 * swell + 0.2 + 0.3 * snare).min(1.0),
        high: 0.2 + 0.5 * hat,
        beat: (-since * 60.0 / 122.0 / PULSE).exp(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn sine(hz: f32, loud: f32, seconds: f32) -> Vec<f32> {
        let n = (seconds * RATE as f32) as usize;
        (0..n).map(|i| loud * (std::f32::consts::TAU * hz * i as f32 / RATE as f32).sin()).collect()
    }

    fn heard(sound: &[f32]) -> Levels {
        *levels_of(sound, RATE, 30).last().expect("a frame")
    }

    fn strongest(l: &Levels) -> usize {
        (0..BANDS).max_by(|a, b| l.bands[*a].total_cmp(&l.bands[*b])).expect("a band")
    }

    #[test]
    fn a_tone_lights_its_own_band() {
        for hz in [55.0, 110.0, 440.0, 1_000.0, 3_000.0, 9_000.0] {
            let l = heard(&sine(hz, 0.5, 1.0));
            let band = strongest(&l);
            // A low band is narrower than what the window can tell apart.
            let near = if hz < 150.0 { 1 } else { 0 };
            let (from, to) = (band_edge(band.saturating_sub(near)), band_edge(band + 1 + near));
            assert!((from..=to).contains(&hz), "{hz} Hz lit band {band} ({from}..{to})");
            assert!(l.bands[band] > 0.9, "{hz} Hz: {}", l.bands[band]);
        }
    }

    #[test]
    fn bass_middle_and_highs_are_told_apart() {
        let parts = |hz| {
            let l = heard(&sine(hz, 0.5, 1.0));
            (l.bass, l.mid, l.high)
        };
        let (b, m, h) = parts(70.0);
        assert!(b > 0.5 && b > 2.0 * m && b > 2.0 * h, "{b} {m} {h}");
        let (b, m, h) = parts(700.0);
        assert!(m > 0.5 && m > 2.0 * b && m > 2.0 * h, "{b} {m} {h}");
        let (b, m, h) = parts(7_000.0);
        assert!(h > 0.5 && h > 2.0 * b && h > 2.0 * m, "{b} {m} {h}");
    }

    #[test]
    fn silence_is_still_and_quiet_music_fills_the_picture() {
        assert_eq!(heard(&vec![0.0; RATE as usize]), Levels::default());
        let (loud, quiet) = (heard(&sine(440.0, 0.8, 1.0)), heard(&sine(440.0, 0.08, 1.0)));
        assert!((loud.bands[strongest(&loud)] - quiet.bands[strongest(&quiet)]).abs() < 0.05);
        // Hiss far under any music does not.
        assert!(heard(&sine(440.0, 0.0003, 1.0)).bands.iter().all(|b| *b < 0.1));
    }

    #[test]
    fn levels_jump_up_and_sink_slowly() {
        let mut a = Analyser::new(RATE);
        a.push(&sine(440.0, 0.5, 0.2));
        let dt = 1.0 / 30.0;
        let up = a.frame(dt);
        let band = strongest(&up);
        assert!(up.bands[band] > 0.8, "{}", up.bands[band]);
        a.push_silence(1.0);
        let first = a.frame(dt).bands[band];
        assert!(first > 0.6 * up.bands[band], "sinks, does not drop: {first}");
        let mut last = first;
        for _ in 0..60 {
            let now = a.frame(dt).bands[band];
            assert!(now <= last);
            last = now;
        }
        assert!(last < 0.01, "gone after two seconds: {last}");
    }

    #[test]
    fn each_thump_is_one_beat() {
        // Four seconds at 120 a minute: eight thumps.
        let mut sound = vec![0.0; 4 * RATE as usize];
        for k in 0..8 {
            for (i, s) in sine(60.0, 0.9, 0.15).iter().enumerate() {
                sound[k * RATE as usize / 2 + i] = s * (1.0 - i as f32 / (0.15 * RATE as f32));
            }
        }
        let frames = levels_of(&sound, RATE, 60);
        assert_eq!(frames.iter().filter(|l| l.beat == 1.0).count(), 8);
        // A steady tone has one, where it starts.
        let steady = levels_of(&sine(60.0, 0.9, 4.0), RATE, 60);
        assert_eq!(steady.iter().filter(|l| l.beat == 1.0).count(), 1);
    }

    #[test]
    fn every_level_is_from_0_to_1_whatever_comes_in() {
        let mut a = Analyser::new(0);
        a.push(&[f32::NAN, f32::INFINITY, 1e30, -1e30]);
        a.push(&vec![9.0; 10_000]);
        let l = a.frame(0.0);
        let all = l.bands.iter().chain([&l.bass, &l.mid, &l.high, &l.beat]).copied().collect::<Vec<_>>();
        assert!(all.iter().all(|v| (0.0..=1.0).contains(v)), "{all:?}");
        for i in 0..400 {
            let l = sample(i as f32 * 0.037);
            assert!(l.bands.iter().chain([&l.bass, &l.mid, &l.high, &l.beat]).all(|v| (0.0..=1.0).contains(v)));
        }
    }

    #[test]
    fn the_message_keeps_the_levels() {
        let l = sample(1.3);
        let back = Levels::from(&MusicLevels::from(&l));
        assert!(l.bands.iter().zip(back.bands).all(|(a, b)| (a - b).abs() < 0.005));
    }

    #[test]
    fn a_film_has_a_frame_for_each_moment() {
        assert_eq!(levels_of(&vec![0.0; 2 * RATE as usize], RATE, 60).len(), 120);
        assert!(levels_of(&[], RATE, 60).is_empty());
    }
}

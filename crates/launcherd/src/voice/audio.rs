//! Sound as the recognizer wants it: mono, 16 kHz, `f32` in -1..1. A
//! microphone gives whatever rate and channels it has, the voice test's WAV
//! files 22 050 Hz; both go through [`resample`]. Pure code, no devices.

/// The recognizer's sample rate.
pub const RATE: u32 = 16_000;

/// One recording: mono samples at `rate`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Recording {
    pub rate: u32,
    pub samples: Vec<f32>,
}

impl Recording {
    pub fn seconds(&self) -> f32 {
        if self.rate == 0 { 0.0 } else { self.samples.len() as f32 / self.rate as f32 }
    }
}

/// Interleaved frames of `channels` to mono (the average of the channels).
pub fn to_mono(interleaved: &[f32], channels: usize) -> Vec<f32> {
    if channels <= 1 {
        return interleaved.to_vec();
    }
    interleaved.chunks_exact(channels).map(|frame| frame.iter().sum::<f32>() / channels as f32).collect()
}

/// Half the length of the resampling filter, in input samples.
const TAPS: i64 = 16;

/// Band-limited resampling (a Hann-windowed sinc). Going down, the filter
/// cuts just below the new Nyquist frequency, so nothing folds back.
pub fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || from == 0 || to == 0 || input.is_empty() {
        return input.to_vec();
    }
    let ratio = f64::from(to) / f64::from(from);
    let cutoff = ratio.min(1.0) * 0.95;
    // The filter is stretched by 1/cutoff when going down.
    let half = (TAPS as f64 / cutoff.min(1.0)).ceil() as i64;
    let out_len = (input.len() as f64 * ratio).floor() as usize;
    let pi = std::f64::consts::PI;
    (0..out_len)
        .map(|j| {
            let t = j as f64 / ratio;
            let centre = t.floor() as i64;
            let mut acc = 0.0;
            for k in (centre - half + 1)..=(centre + half) {
                let Ok(index) = usize::try_from(k) else { continue };
                let Some(&x) = input.get(index) else { continue };
                let d = t - k as f64;
                let sinc = if d.abs() < 1e-9 { cutoff } else { (pi * cutoff * d).sin() / (pi * d) };
                let window = 0.5 + 0.5 * (pi * d / half as f64).cos();
                acc += f64::from(x) * sinc * window;
            }
            acc as f32
        })
        .collect()
}

/// A recording at the recognizer's rate.
pub fn for_recognizer(recording: &Recording) -> Vec<f32> {
    resample(&recording.samples, recording.rate, RATE)
}

/// Reads a PCM WAV file (8, 16, 24 or 32-bit integer, or 32-bit float; any
/// channels) as mono. The voice test's samples; never used on what a
/// microphone hears.
pub fn read_wav(bytes: &[u8]) -> Result<Recording, String> {
    let u16_at = |i: usize| bytes.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |i: usize| bytes.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    if bytes.get(0..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
        return Err("not a WAV file".into());
    }
    let mut format = None;
    let mut i = 12;
    while let (Some(id), Some(len)) = (bytes.get(i..i + 4), u32_at(i + 4)) {
        let len = len as usize;
        let body = i + 8;
        if id == b"fmt " {
            let tag = u16_at(body).ok_or("short fmt chunk")?;
            let channels = u16_at(body + 2).ok_or("short fmt chunk")? as usize;
            let rate = u32_at(body + 4).ok_or("short fmt chunk")?;
            let bits = u16_at(body + 14).ok_or("short fmt chunk")?;
            format = Some((tag, channels.max(1), rate, bits));
        } else if id == b"data" {
            let (tag, channels, rate, bits) = format.ok_or("data before fmt")?;
            let data = &bytes[body..(body + len).min(bytes.len())];
            let samples: Vec<f32> = match (tag, bits) {
                (1, 8) => data.iter().map(|&b| (f32::from(b) - 128.0) / 128.0).collect(),
                (1, 16) => {
                    data.as_chunks::<2>().0.iter().map(|c| f32::from(i16::from_le_bytes(*c)) / 32768.0).collect()
                }
                (1, 24) => data
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|c| (i32::from_le_bytes([0, c[0], c[1], c[2]]) >> 8) as f32 / 8_388_608.0)
                    .collect(),
                (1, 32) => {
                    data.as_chunks::<4>().0.iter().map(|c| i32::from_le_bytes(*c) as f32 / 2_147_483_648.0).collect()
                }
                (3, 32) => data.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect(),
                _ => return Err(format!("WAV format {tag} with {bits} bits is not read")),
            };
            return Ok(Recording { rate, samples: to_mono(&samples, channels) });
        }
        i = body + len + (len & 1);
    }
    Err("no sound in the WAV file".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(freq: f32, rate: u32, seconds: f32) -> Vec<f32> {
        let n = (rate as f32 * seconds) as usize;
        (0..n).map(|i| 0.5 * (2.0 * std::f32::consts::PI * freq * i as f32 / rate as f32).sin()).collect()
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
    }

    /// Zero crossings per second / 2 = the frequency.
    fn frequency(x: &[f32], rate: u32) -> f32 {
        let crossings = x.windows(2).filter(|w| (w[0] < 0.0) != (w[1] < 0.0)).count();
        crossings as f32 / 2.0 / (x.len() as f32 / rate as f32)
    }

    #[test]
    fn a_tone_keeps_its_pitch_and_loudness() {
        for from in [22_050, 44_100, 48_000, 8_000, 16_000] {
            let out = resample(&tone(440.0, from, 1.0), from, RATE);
            assert!((out.len() as i64 - 16_000).abs() <= 1, "{from}: {}", out.len());
            let middle = &out[1000..15_000];
            assert!((frequency(middle, RATE) - 440.0).abs() < 3.0, "{from}");
            assert!((rms(middle) - 0.5 / 2f32.sqrt()).abs() < 0.01, "{from}");
        }
    }

    #[test]
    fn going_down_removes_what_cannot_be_kept() {
        // 12 kHz cannot exist at 16 kHz: it must not fold back as 4 kHz.
        let out = resample(&tone(12_000.0, 48_000, 0.5), 48_000, RATE);
        assert!(rms(&out[500..7500]) < 0.02, "{}", rms(&out[500..7500]));
    }

    #[test]
    fn stereo_becomes_mono() {
        assert_eq!(to_mono(&[1.0, 0.0, 0.5, 0.5], 2), vec![0.5, 0.5]);
        assert_eq!(to_mono(&[0.25], 1), vec![0.25]);
    }

    fn wav(channels: u16, rate: u32, bits: u16, tag: u16, data: &[u8]) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&tag.to_le_bytes());
        b.extend_from_slice(&channels.to_le_bytes());
        b.extend_from_slice(&rate.to_le_bytes());
        b.extend_from_slice(&(rate * u32::from(channels * bits / 8)).to_le_bytes());
        b.extend_from_slice(&(channels * bits / 8).to_le_bytes());
        b.extend_from_slice(&bits.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&(data.len() as u32).to_le_bytes());
        b.extend_from_slice(data);
        b
    }

    #[test]
    fn wav_files_read_as_mono() {
        let data: Vec<u8> = [16384i16, -16384, 0, 32767].iter().flat_map(|s| s.to_le_bytes()).collect();
        let r = read_wav(&wav(2, 22_050, 16, 1, &data)).unwrap();
        assert_eq!(r.rate, 22_050);
        assert_eq!(r.samples.len(), 2);
        assert!(r.samples[0].abs() < 1e-6 && (r.samples[1] - 0.5).abs() < 1e-3);
        let floats: Vec<u8> = [0.25f32].iter().flat_map(|s| s.to_le_bytes()).collect();
        assert_eq!(read_wav(&wav(1, 16_000, 32, 3, &floats)).unwrap().samples, vec![0.25]);
        assert!(read_wav(b"not a wav").is_err());
        assert!(read_wav(&wav(1, 8000, 12, 1, &[0, 0])).is_err());
        assert!((Recording { rate: 16_000, samples: vec![0.0; 8000] }.seconds() - 0.5).abs() < 1e-6);
    }
}

//! The recognizer: whisper.cpp (MIT) through whisper-rs, built into launcherd
//! with the cargo feature `voice` (needs CMake and libclang at build time; see
//! docs/STATUS.md "Voice to text"). The model is loaded for one recording and
//! dropped afterwards (nothing stays in memory between uses).
//!
//! Built for any x86-64 CPU with AVX (no AVX2 or FMA: the Wyse's Jaguar
//! cores), set by the `GGML_*` variables in `.cargo/config.toml` (optimised by `voice-msvc.cmake`).

use std::path::Path;
use std::sync::Once;

use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState};

use super::Recognizer;

pub struct Whisper;

/// Threads for the recognizer: every core but one, at least one, at most 4
/// (the Wyse has four; the daemon's run loop keeps one).
fn threads() -> i32 {
    let cores = std::thread::available_parallelism().map(usize::from).unwrap_or(2);
    i32::try_from(cores.saturating_sub(1).clamp(1, 4)).unwrap_or(1)
}

/// The encoder's window for `seconds` of sound, in whisper's 20 ms steps:
/// the sound and a margin of about 2.5 s. The full 30 s window is about 15
/// times slower for a TV phrase and only a little more accurate (STATUS.md,
/// "Voice to text"); a short window makes whisper repeat itself, which
/// `collapse_repeats` undoes.
pub fn audio_ctx(seconds: f32) -> i32 {
    ((seconds * 50.0) as i32 + 128).min(1500)
}

/// At most this many tokens for `seconds` of sound (a TV phrase is short;
/// the limit also stops a repeating answer).
pub fn max_tokens(seconds: f32) -> i32 {
    (seconds * 6.0) as i32 + 8
}

impl Recognizer for Whisper {
    fn available(&self) -> bool {
        true
    }

    fn transcribe(&self, model: &Path, audio: &[f32], hint: &str) -> Result<String, String> {
        static QUIET: Once = Once::new();
        // whisper.cpp's own log goes nowhere (it would print on every use).
        QUIET.call_once(whisper_rs::install_logging_hooks);
        let path = model.to_str().ok_or("The speech model's folder name cannot be read.")?;
        let context = WhisperContext::new_with_params(path, WhisperContextParameters::default())
            .map_err(|e| format!("The speech model could not be loaded ({e}). Download it again in Settings."))?;
        let mut state = context.create_state().map_err(|e| format!("The recognizer could not start ({e})."))?;
        let seconds = audio.len() as f32 / super::audio::RATE as f32;
        // whisper wants at least a second of sound.
        let mut padded;
        let audio = if audio.len() < super::audio::RATE as usize {
            padded = audio.to_vec();
            padded.resize(super::audio::RATE as usize + 1600, 0.0);
            &padded[..]
        } else {
            audio
        };
        let heard = run(&mut state, audio, audio_ctx(seconds), seconds, hint)?;
        Ok(launcher_core::voice::collapse_repeats(&heard))
    }
}

/// One pass of the recognizer over `audio`, cleaned of whisper's markers.
fn run(state: &mut WhisperState, audio: &[f32], window: i32, seconds: f32, hint: &str) -> Result<String, String> {
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_n_threads(threads());
    params.set_language(Some("en"));
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);
    params.set_print_special(false);
    params.set_single_segment(true);
    params.set_no_context(true);
    params.set_no_timestamps(true);
    params.set_suppress_blank(true);
    params.set_temperature_inc(0.0);
    params.set_audio_ctx(window);
    params.set_max_tokens(max_tokens(seconds));
    params.set_initial_prompt(hint);
    state.full(params, audio).map_err(|e| format!("The words could not be worked out ({e})."))?;
    let mut text = String::new();
    for segment in state.as_iter() {
        if let Ok(words) = segment.to_str_lossy() {
            text.push_str(&words);
        }
    }
    Ok(clean(&text))
}

/// whisper's text without its markers ("[BLANK_AUDIO]", "(music)") and spaces.
pub fn clean(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut depth = 0u32;
    for c in text.chars() {
        match c {
            '[' | '(' => depth += 1,
            ']' | ')' => depth = depth.saturating_sub(1),
            c if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markers_and_spaces_go() {
        assert_eq!(clean(" [BLANK_AUDIO] "), "");
        assert_eq!(clean(" Open YouTube. (music)"), "Open YouTube.");
        assert_eq!(audio_ctx(2.0), 228);
        assert_eq!(audio_ctx(60.0), 1500);
        assert_eq!(max_tokens(2.0), 20);
        assert!((1..=4).contains(&threads()));
    }
}

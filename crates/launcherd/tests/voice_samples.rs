//! Speech recognition fed WAV files (docs/plan-amendments.md, "Testing voice
//! to text with generated speech").
//!
//! The samples come from `scripts/make_voice_samples.py` (generated speech for
//! `tests/voice/phrases.txt`, at two speeds, with and without TV noise) and are
//! never committed. The test reads `<samples>/index.tsv`, recognizes every
//! file with the daemon's recognizer and the downloaded model, and reports
//! the word accuracy and how often the right command came out, per voice,
//! speed and noise.
//!
//! It skips, with a plain message, when this build has no recognizer
//! (`launcherd` feature `voice`), or when the samples or the model are
//! missing. Where things are, all optional:
//! - `TENFOOT_VOICE_SAMPLES`: the samples (default `target/voice-samples`);
//! - `TENFOOT_VOICE_MODEL`: the model file (default
//!   `target/voice-models/<the pinned file>`);
//! - `TENFOOT_VOICE_STEP`: test every Nth file only (default 1, all).
//!
//! Run it with `cargo test -p launcherd --features voice --release --test
//! voice_samples -- --nocapture` (see launcher/slint/README.md for the build).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use launcher_core::voice::{MODEL, VoiceCommand, interpret, words};
use launcherd::voice::audio::{for_recognizer, read_wav};
use launcherd::voice::{default_recognizer, hint};

/// The least share of phrases that must do the right thing (all voices,
/// speeds and noise together); the table shows the detail. A guard against
/// getting worse, set under what this build reached (docs/STATUS.md, "Voice
/// to text"): the generated voices are hard, and one of them is understood
/// by no recognizer tried.
const LEAST_COMMANDS_RIGHT: f64 = 0.5;

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn from_env_or(name: &str, default: PathBuf) -> PathBuf {
    std::env::var_os(name).map_or(default, PathBuf::from)
}

fn tiles() -> Vec<(String, String)> {
    let text = std::fs::read_to_string(workspace().join("tests/voice/tiles.txt")).expect("tests/voice/tiles.txt");
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .filter_map(|l| l.split_once('|'))
        .map(|(id, name)| (id.trim().to_string(), name.trim().to_string()))
        .collect()
}

/// The command in the phrase list's words ("open youtube", "home", "unknown"...).
fn action_of(command: &VoiceCommand) -> String {
    match command {
        VoiceCommand::Open(id) => format!("open {id}"),
        VoiceCommand::Home => "home".into(),
        VoiceCommand::Settings => "settings".into(),
        VoiceCommand::Search(w) => format!("search {}", words(w).join(" ")).trim_end().to_string(),
        VoiceCommand::NoSuchApp(_) | VoiceCommand::Unknown => "unknown".into(),
    }
}

/// Word-level edit distance between what was said and what was heard.
fn word_errors(said: &[String], heard: &[String]) -> usize {
    let mut row: Vec<usize> = (0..=heard.len()).collect();
    for (i, s) in said.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, h) in heard.iter().enumerate() {
            let next = (diagonal + usize::from(s != h)).min(row[j] + 1).min(row[j + 1] + 1);
            diagonal = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[heard.len()]
}

#[derive(Default)]
struct Tally {
    files: usize,
    words: usize,
    errors: usize,
    right: usize,
    millis: u128,
}

impl Tally {
    fn add(&mut self, other: &Tally) {
        self.files += other.files;
        self.words += other.words;
        self.errors += other.errors;
        self.right += other.right;
        self.millis += other.millis;
    }

    fn row(&self, name: &str) -> String {
        let accuracy = 100.0 * (1.0 - self.errors as f64 / self.words.max(1) as f64);
        let commands = 100.0 * self.right as f64 / self.files.max(1) as f64;
        let mean = self.millis / self.files.max(1) as u128;
        format!("| {name:<32} | {:>5} | {accuracy:>6.1} % | {commands:>6.1} % | {mean:>6} ms |", self.files)
    }
}

#[test]
fn recognizes_the_generated_samples() {
    let recognizer = default_recognizer();
    if !recognizer.available() {
        eprintln!("SKIPPED: this build has no speech recognizer. Build with `--features voice` to run it.");
        return;
    }
    let samples = from_env_or("TENFOOT_VOICE_SAMPLES", workspace().join("target/voice-samples"));
    let index = samples.join("index.tsv");
    let Ok(list) = std::fs::read_to_string(&index) else {
        eprintln!("SKIPPED: no voice samples at {}. Make them with scripts/make_voice_samples.py.", samples.display());
        return;
    };
    let model = from_env_or("TENFOOT_VOICE_MODEL", workspace().join("target/voice-models").join(MODEL.file));
    if !model.is_file() {
        eprintln!("SKIPPED: no speech model at {}. Download {} (TENFOOT_VOICE_MODEL).", model.display(), MODEL.url);
        return;
    }
    let step: usize = std::env::var("TENFOOT_VOICE_STEP").ok().and_then(|s| s.parse().ok()).unwrap_or(1).max(1);
    let tiles = tiles();
    let names: Vec<String> = tiles.iter().filter(|(id, _)| id != "add-app").map(|(_, n)| n.clone()).collect();
    let prompt = hint(&names);

    let mut groups: BTreeMap<String, Tally> = BTreeMap::new();
    let mut misses = Vec::new();
    for line in list.lines().skip(1).step_by(step) {
        let cols: Vec<&str> = line.split('\t').collect();
        let [file, voice, speed, noise, phrase, action] = cols[..] else { continue };
        let bytes = std::fs::read(samples.join(file)).expect("a sample in index.tsv");
        let audio = for_recognizer(&read_wav(&bytes).expect("a readable WAV"));
        let started = Instant::now();
        let heard = recognizer.transcribe(&model, &audio, &prompt).expect("recognition");
        let millis = started.elapsed().as_millis();
        let said = words(phrase);
        let got = action_of(&interpret(&heard, &tiles));
        let right = got == action;
        if !right {
            misses.push(format!("{file}: said “{phrase}”, heard “{heard}” -> {got} (wanted {action})"));
        }
        let t = groups.entry(format!("{voice} {speed} {noise}")).or_default();
        t.files += 1;
        t.words += said.len();
        t.errors += word_errors(&said, &words(&heard));
        t.right += usize::from(right);
        t.millis += millis;
    }

    let mut total = Tally::default();
    let mut by_kind: BTreeMap<String, Tally> = BTreeMap::new();
    println!("\nVoice samples: {} (model {})", samples.display(), model.display());
    println!("| {:<32} | {:>5} | {:>8} | {:>8} | {:>9} |", "voice speed noise", "files", "words", "commands", "mean");
    println!("|{:-<34}|{:-<7}|{:-<10}|{:-<10}|{:-<11}|", "", "", "", "", "");
    for (name, t) in &groups {
        println!("{}", t.row(name));
        total.add(t);
        let mut parts = name.split(' ').skip(1);
        let (speed, noise) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        by_kind.entry(format!("all {speed} {noise}")).or_default().add(t);
    }
    for (name, t) in &by_kind {
        println!("{}", t.row(name));
    }
    println!("{}", total.row("all"));
    println!("\nWrong commands ({}):", misses.len());
    for m in &misses {
        println!("  {m}");
    }

    assert!(total.files > 0, "index.tsv lists no samples");
    let share = total.right as f64 / total.files as f64;
    assert!(share >= LEAST_COMMANDS_RIGHT, "only {:.0} % of the commands came out right", share * 100.0);
}

#[test]
fn word_errors_count_edits() {
    let w = |s: &str| words(s);
    assert_eq!(word_errors(&w("open you tube"), &w("open you tube")), 0);
    assert_eq!(word_errors(&w("open youtube"), &w("open you tube")), 2);
    assert_eq!(word_errors(&w("go home"), &w("")), 2);
    assert_eq!(word_errors(&w(""), &w("hello")), 1);
}

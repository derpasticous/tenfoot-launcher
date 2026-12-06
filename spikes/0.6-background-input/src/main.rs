//! Spike 0.6: background input (plan §8.1, §4.6).
//!
//! Prints and records every key, remote report and gamepad button that reaches
//! this program while another program (a browser) is in front, and marks each
//! Home action: a Home key, a remote's Home button, or the gamepad Back+Start
//! chord held for half a second. Nothing is blocked, so the app in front still
//! receives every key; the tester checks that by hand.
//!
//! Usage: spike-background-input [--seconds 600] [--home-key 0x24]... [--results dir]

mod platform;

use phase0_common::{Args, Csv, unix_time};
use platform::{Action, GAMEPAD_BACK, GAMEPAD_START, InputEvent, Source};
use std::collections::HashMap;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

const CHORD_HOLD: Duration = Duration::from_millis(500);

/// Tracks the Back+Start chord on each gamepad.
#[derive(Default)]
struct ChordTracker {
    held: HashMap<String, u32>,
    since: HashMap<String, Instant>,
    fired: HashMap<String, bool>,
}

impl ChordTracker {
    /// Updates the button state; returns the device name when a chord completes.
    fn update(&mut self, event: Option<&InputEvent>, now: Instant) -> Option<String> {
        if let Some(e) = event.filter(|e| e.source == Source::Gamepad) {
            let held = self.held.entry(e.device.clone()).or_default();
            match e.action {
                Action::Down => *held |= e.code,
                Action::Up => *held &= !e.code,
                Action::Report => {}
            }
            let both = *held & (GAMEPAD_BACK | GAMEPAD_START) == GAMEPAD_BACK | GAMEPAD_START;
            if both {
                self.since.entry(e.device.clone()).or_insert(now);
            } else {
                self.since.remove(&e.device);
                self.fired.remove(&e.device);
            }
        }
        let ready = self
            .since
            .iter()
            .find(|(device, start)| {
                now.duration_since(**start) >= CHORD_HOLD && !self.fired.get(*device).copied().unwrap_or(false)
            })
            .map(|(device, _)| device.clone());
        if let Some(device) = &ready {
            self.fired.insert(device.clone(), true);
        }
        ready
    }
}

fn parse_key(text: &str) -> Option<u32> {
    let t = text.trim();
    match t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => t.parse().ok(),
    }
}

fn main() {
    let args = Args::from_env();
    if let Err(message) = run(&args) {
        eprintln!("spike 0.6 stopped: {message}");
        std::process::exit(1);
    }
}

fn run(args: &Args) -> Result<(), String> {
    let seconds: u64 = args.number("--seconds", 600);
    let extra_home: Vec<u32> = args.values("--home-key").iter().filter_map(|k| parse_key(k)).collect();
    let mut csv = Csv::create(
        &args.results_dir(),
        "spike-0.6-background-input.csv",
        &["time", "elapsed_ms", "source", "device", "action", "code", "label", "home"],
    )
    .map_err(|e| format!("cannot write results: {e}"))?;

    let (tx, rx) = channel::<InputEvent>();
    platform::start(tx, extra_home)?;

    println!("Spike 0.6 is listening for {seconds} s. Results: {}", csv.path.display());
    println!("Now bring a browser to the front and press keys, remote buttons and gamepad buttons.");
    println!("Home actions are marked  >>> HOME <<<. Press Ctrl+C to stop early.");
    println!();

    let start = Instant::now();
    let mut chords = ChordTracker::default();
    let mut homes = 0u32;
    while start.elapsed() < Duration::from_secs(seconds) {
        let event = match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(e) => Some(e),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return Err("the input readers stopped".into()),
        };
        let elapsed = start.elapsed().as_millis();
        if let Some(e) = &event {
            let home = e.is_home_button && e.action != Action::Up;
            homes += u32::from(home);
            let action = match e.action {
                Action::Down => "down",
                Action::Up => "up",
                Action::Report => "report",
            };
            println!(
                "{:>8} ms  {:<8} {:<6} {:<40} {}{}",
                elapsed,
                e.source.name(),
                action,
                e.label,
                e.device,
                if home { "   >>> HOME <<<" } else { "" }
            );
            write(&mut csv, elapsed, e.source.name(), &e.device, action, e.code, &e.label, home)?;
        }
        if let Some(device) = chords.update(event.as_ref(), Instant::now()) {
            homes += 1;
            println!("{:>8} ms  gamepad  chord  Back+Start held 0.5 s{:<18} {device}   >>> HOME <<<", elapsed, "");
            write(&mut csv, elapsed, "gamepad", &device, "chord", 0, "Back+Start held 0.5 s", true)?;
        }
    }
    println!();
    println!("Done. {homes} Home action(s) seen. Fill in spike 0.6 in the results sheet.");
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn write(
    csv: &mut Csv,
    elapsed: u128,
    source: &str,
    device: &str,
    action: &str,
    code: u32,
    label: &str,
    home: bool,
) -> Result<(), String> {
    csv.row(&[
        unix_time().to_string(),
        elapsed.to_string(),
        source.into(),
        device.into(),
        action.into(),
        format!("0x{code:X}"),
        label.into(),
        if home { "yes" } else { "no" }.into(),
    ])
    .map_err(|e| format!("cannot write results: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pad(action: Action, code: u32) -> InputEvent {
        InputEvent {
            source: Source::Gamepad,
            device: "pad".into(),
            action,
            code,
            label: String::new(),
            is_home_button: false,
        }
    }

    #[test]
    fn chord_fires_once_after_half_a_second() {
        let mut t = ChordTracker::default();
        let t0 = Instant::now();
        assert_eq!(t.update(Some(&pad(Action::Down, GAMEPAD_BACK)), t0), None);
        assert_eq!(t.update(Some(&pad(Action::Down, GAMEPAD_START)), t0), None);
        assert_eq!(t.update(None, t0 + Duration::from_millis(300)), None);
        assert_eq!(t.update(None, t0 + Duration::from_millis(520)), Some("pad".to_string()));
        assert_eq!(t.update(None, t0 + Duration::from_millis(900)), None, "fires only once per hold");
        t.update(Some(&pad(Action::Up, GAMEPAD_START)), t0 + Duration::from_millis(950));
        t.update(Some(&pad(Action::Down, GAMEPAD_START)), t0 + Duration::from_millis(1000));
        assert_eq!(t.update(None, t0 + Duration::from_millis(1600)), Some("pad".to_string()), "a new hold fires again");
    }

    #[test]
    fn short_chord_does_not_fire() {
        let mut t = ChordTracker::default();
        let t0 = Instant::now();
        t.update(Some(&pad(Action::Down, GAMEPAD_BACK)), t0);
        t.update(Some(&pad(Action::Down, GAMEPAD_START)), t0);
        t.update(Some(&pad(Action::Up, GAMEPAD_BACK)), t0 + Duration::from_millis(200));
        assert_eq!(t.update(None, t0 + Duration::from_millis(700)), None);
    }

    #[test]
    fn parses_key_codes() {
        assert_eq!(parse_key("0x24"), Some(0x24));
        assert_eq!(parse_key("36"), Some(36));
        assert_eq!(parse_key("home"), None);
    }
}

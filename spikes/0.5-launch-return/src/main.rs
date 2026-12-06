//! Spike 0.5: launch and return (plan §8.1).
//!
//! Starts each app, waits for its window, ends it by a normal close, a crash or
//! a forced kill, and measures how long the stand-in home window takes to come
//! back to the front. Passes when home is in front within two seconds every time.
//!
//! Usage:
//! The extra ending `background` keeps the app running while home is shown,
//! then resumes it (the "keep open in the background" option), then closes it.
//!
//! Usage:
//!   spike-launch-return [--runs 20] [--endings close,crash,kill,background]
//!                       [--app "name=program arg arg"]... [--results dir]
//!                       [--settle 3] [--grace 3] [--window-timeout 20]
//! Without --app, the built-in dummy app is used.
//! Internal modes: --home (the home window), --dummy-app.

mod platform;

use phase0_common::{Args, Csv, unix_time};
use platform::{Ending, RaiseStep};
use std::time::{Duration, Instant};

const PASS_LIMIT: Duration = Duration::from_secs(2);

struct App {
    name: String,
    command: Vec<String>,
}

fn parse_app(spec: &str) -> Option<App> {
    let (name, command) = spec.split_once('=')?;
    let command = split_command(command);
    if name.trim().is_empty() || command.is_empty() {
        return None;
    }
    Some(App { name: name.trim().to_string(), command })
}

/// Splits a command line on spaces, keeping "double-quoted parts" together.
fn split_command(line: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            ' ' if !quoted => {
                if !current.is_empty() {
                    parts.push(std::mem::take(&mut current));
                }
            }
            _ => current.push(c),
        }
    }
    if !current.is_empty() {
        parts.push(current);
    }
    parts
}

fn main() {
    let args = Args::from_env();
    if args.flag("--home") {
        platform::home_main();
        return;
    }
    if args.flag("--dummy-app") {
        platform::dummy_app_main();
        return;
    }
    if let Err(message) = run(&args) {
        eprintln!("spike 0.5 stopped: {message}");
        std::process::exit(1);
    }
}

fn run(args: &Args) -> Result<(), String> {
    let runs: u32 = args.number("--runs", 20);
    let settle = Duration::from_secs_f32(args.number("--settle", 3.0));
    let grace = Duration::from_secs_f32(args.number("--grace", 3.0));
    let window_timeout = Duration::from_secs_f32(args.number("--window-timeout", 20.0));
    let endings: Vec<Ending> = args
        .value("--endings")
        .unwrap_or_else(|| "close,crash,kill,background".into())
        .split(',')
        .filter_map(Ending::parse)
        .collect();
    let mut apps: Vec<App> = args.values("--app").iter().filter_map(|s| parse_app(s)).collect();
    if apps.is_empty() {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        apps.push(App { name: "dummy".into(), command: vec![exe.display().to_string(), "--dummy-app".into()] });
    }
    if args.flag("--dry-run") {
        // Shows how the apps were understood, without starting anything.
        for app in &apps {
            println!("{}: {}", app.name, app.command.iter().map(|p| format!("[{p}]")).collect::<Vec<_>>().join(" "));
        }
        return Ok(());
    }

    let mut desktop = platform::desktop()?;
    let mut csv = Csv::create(
        &args.results_dir(),
        "spike-0.5-launch-return.csv",
        &[
            "time",
            "app",
            "ending",
            "run",
            "window_ms",
            "window_in_tree",
            "window_title",
            "forced",
            "leftover",
            "return_step",
            "return_ms",
            "resume_ms",
            "pass",
        ],
    )
    .map_err(|e| format!("cannot write results: {e}"))?;

    println!(
        "Spike 0.5: {} app(s) x {} ending(s) x {runs} runs. Results: {}",
        apps.len(),
        endings.len(),
        csv.path.display()
    );
    println!("Do not touch the keyboard or mouse while it runs; that would change the foreground rules being tested.");
    desktop.start_home()?;
    std::thread::sleep(Duration::from_secs(1));

    let mut summary: Vec<(String, &'static str, u32, u32)> = Vec::new();
    for app in &apps {
        for &ending in &endings {
            let mut passes = 0;
            for run in 1..=runs {
                let pass = one_run(desktop.as_mut(), &mut csv, app, ending, run, settle, grace, window_timeout)?;
                passes += u32::from(pass);
                std::thread::sleep(Duration::from_millis(800));
            }
            println!("  {:<12} {:<6} {passes}/{runs} passed", app.name, ending.name());
            summary.push((app.name.clone(), ending.name(), passes, runs));
        }
    }
    desktop.stop_home();

    let all = summary.iter().all(|(_, _, p, r)| p == r);
    println!();
    println!(
        "Result: {}",
        if all { "PASS (home in front within 2 s every time)" } else { "FAIL (see the rows with pass=no)" }
    );
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn one_run(
    desktop: &mut dyn platform::Desktop,
    csv: &mut Csv,
    app: &App,
    ending: Ending,
    run: u32,
    settle: Duration,
    grace: Duration,
    window_timeout: Duration,
) -> Result<bool, String> {
    let launched = Instant::now();
    desktop.launch(&app.command)?;
    let window = desktop.wait_for_app_window(window_timeout);
    let window_ms = launched.elapsed().as_millis();
    if window.is_some() {
        desktop.hide_home();
        std::thread::sleep(settle);
    }
    let how = if window.is_some() { ending } else { Ending::Kill };
    let budget = PASS_LIMIT + Duration::from_secs(3);
    let (ended, step, return_ms, resume_ms) = if how == Ending::Background {
        // Keep the app running, go home, then resume it and finally close it.
        desktop.background_app();
        let returned = Instant::now();
        let step = desktop.return_home(budget);
        let return_ms = returned.elapsed().as_millis();
        std::thread::sleep(Duration::from_secs(1));
        let resumed_at = Instant::now();
        let resumed = desktop.resume_app(budget);
        let resume_ms = if resumed { resumed_at.elapsed().as_millis().to_string() } else { "failed".into() };
        std::thread::sleep(Duration::from_secs(1));
        let ended = desktop.end_app(Ending::Close, grace);
        desktop.return_home(budget);
        (ended, step, return_ms, resume_ms)
    } else {
        let ended = desktop.end_app(how, grace);
        let returned = Instant::now();
        let step = desktop.return_home(budget);
        (ended, step, returned.elapsed().as_millis(), String::new())
    };
    let limit_ms = PASS_LIMIT.as_millis() + 50;
    let resume_ok = resume_ms.is_empty() || resume_ms.parse::<u128>().is_ok_and(|ms| ms <= limit_ms);
    let pass = window.is_some() && step != RaiseStep::Failed && return_ms <= limit_ms && resume_ok;
    let (in_tree, title) = match &window {
        Some(w) => (if w.in_tree { "yes" } else { "no" }, w.title.clone()),
        None => ("none", "(no window within the time limit)".to_string()),
    };
    csv.row(&[
        unix_time().to_string(),
        app.name.clone(),
        ending.name().into(),
        run.to_string(),
        window_ms.to_string(),
        in_tree.into(),
        title,
        yes_no(ended.forced),
        yes_no(ended.leftover),
        step.name().into(),
        return_ms.to_string(),
        resume_ms,
        yes_no(pass),
    ])
    .map_err(|e| format!("cannot write results: {e}"))?;
    Ok(pass)
}

fn yes_no(value: bool) -> String {
    if value { "yes" } else { "no" }.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_quoted_commands() {
        assert_eq!(
            split_command(r#""C:\Program Files\App\app.exe" --app=https://x.test  --flag"#),
            vec![r"C:\Program Files\App\app.exe", "--app=https://x.test", "--flag"]
        );
    }

    #[test]
    fn parses_app_specs() {
        let app = parse_app("chrome=chrome.exe --app=https://x.test").expect("valid");
        assert_eq!(app.name, "chrome");
        assert_eq!(app.command.len(), 2);
        assert!(parse_app("noequals").is_none());
        assert!(parse_app("=cmd").is_none());
    }
}

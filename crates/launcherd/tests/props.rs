//! Property tests of the session state machine and the watchdog
//! (docs/contracts.md §7): random events at random times, random window
//! lists, and the rules checked after every step. Failures shrink to a
//! minimal sequence and print it.
//!
//! The runs are seeded: the same seed gives the same cases. Another seed:
//! `TENFOOT_SEED=12345 cargo test -p launcherd --test props`.
//!
//!   cargo test -p launcherd --test props

use std::collections::BTreeSet;

use launcher_core::protocol::SessionState;
use launcherd::state::{
    BOOT_TIMEOUT, CLOSE_GRACE, DEFAULT_BACKGROUND_LIMIT, Effect, Event, LAUNCH_TIMEOUT, Millis, SAFE_MODE_AFTER,
    Session, State,
};
use launcherd::watchdog::{Action, DEFAULT_EXCEPTIONS, Phase, Snapshot, UiProcess, Watchdog, Window};
use proptest::prelude::*;
use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};

/// A runner with a fixed seed (or `TENFOOT_SEED`), printed so a failure can be replayed.
fn runner(cases: u32) -> TestRunner {
    let seed: u64 = std::env::var("TENFOOT_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(20_261_207);
    println!("seed {seed} (replay with TENFOOT_SEED={seed})");
    let mut bytes = [0u8; 32];
    bytes[..8].copy_from_slice(&seed.to_le_bytes());
    let config = Config { cases, failure_persistence: None, ..Config::default() };
    TestRunner::new_with_rng(config, TestRng::from_seed(RngAlgorithm::ChaCha, &bytes))
}

// ----- The session -----

const APPS: [&str; 3] = ["youtube", "stremio", "game"];

fn app() -> impl Strategy<Value = String> {
    prop::sample::select(APPS.to_vec()).prop_map(str::to_owned)
}

fn event() -> impl Strategy<Value = Event> {
    prop_oneof![
        4 => Just(Event::Tick),
        2 => Just(Event::UiReady),
        1 => Just(Event::UiFailed),
        3 => app().prop_map(Event::LaunchRequested),
        3 => app().prop_map(Event::AppWindowAppeared),
        2 => Just(Event::HomePressed),
        1 => Just(Event::HidePressed),
        1 => Just(Event::ClosePressed),
        2 => app().prop_map(Event::AppExited),
        2 => Just(Event::AppsGone),
        1 => app().prop_map(Event::CloseBackground),
        1 => app().prop_map(Event::BackgroundGone),
    ]
}

/// Events with the time passed before each (up to a little over the longest timeout).
fn session_steps() -> impl Strategy<Value = Vec<(Event, Millis)>> {
    prop::collection::vec((event(), prop_oneof![3 => 0..2_000u64, 1 => 0..25_000u64]), 1..120)
}

fn same_kind(a: &State, b: &State) -> bool {
    match (a, b) {
        (State::Booting { .. }, State::Booting { .. }) | (State::Home, State::Home) => true,
        (State::Launching { app: x, .. }, State::Launching { app: y, .. }) => x == y,
        (State::App { apps: x }, State::App { apps: y }) => x == y,
        (State::Returning { apps: x, since: s, .. }, State::Returning { apps: y, since: t, .. }) => x == y && s == t,
        _ => false,
    }
}

fn apps_of(state: &State) -> Vec<String> {
    match state {
        State::Launching { app, .. } => vec![app.clone()],
        State::App { apps } | State::Returning { apps, .. } => apps.clone(),
        State::Booting { .. } | State::Home => Vec::new(),
    }
}

/// Every rule of §7 that one step must keep.
fn check_step(before: &Session, event: &Event, now: Millis, after: &Session, fx: &[Effect]) -> Result<(), String> {
    let (prev, next) = (before.state(), after.state());
    let spawns: Vec<&String> =
        fx.iter().filter_map(|e| if let Effect::Spawn(a) = e { Some(a) } else { None }).collect();

    // One app at a time: a start only from Home, for the app asked for.
    match (spawns.as_slice(), event) {
        ([], _) => {}
        ([app], Event::LaunchRequested(asked)) if *prev == State::Home && *app == asked => {}
        _ => return Err(format!("spawned {spawns:?} on {event:?} in {prev:?}")),
    }
    if let State::App { apps } = next
        && apps.len() != 1
    {
        return Err(format!("{} apps in front at once: {apps:?}", apps.len()));
    }
    if *prev != State::Home && matches!(event, Event::LaunchRequested(_)) && !fx.is_empty() {
        return Err(format!("a launch in {prev:?} did something: {fx:?}"));
    }

    // The UI is shown exactly at Home.
    if after.ui_should_be_visible() != (*next == State::Home) {
        return Err(format!("ui_should_be_visible {} in {next:?}", after.ui_should_be_visible()));
    }
    let shown = fx.contains(&Effect::ShowUi);
    if shown && *next != State::Home {
        return Err(format!("ShowUi but the state is {next:?}"));
    }
    if !same_kind(prev, next) && *next == State::Home && !shown {
        return Err(format!("home from {prev:?} without ShowUi: {fx:?}"));
    }
    if fx.contains(&Effect::HideUi) && !matches!(next, State::App { .. }) {
        return Err(format!("HideUi but the state is {next:?}"));
    }

    // The UI hears every change, and the last word is the current state.
    let notified: Vec<&SessionState> =
        fx.iter().filter_map(|e| if let Effect::Notify(s) = e { Some(s) } else { None }).collect();
    if !same_kind(prev, next) && notified.is_empty() {
        return Err(format!("{prev:?} -> {next:?} without telling the UI"));
    }
    if let Some(last) = notified.last()
        && **last != after.public_state()
    {
        return Err(format!("told the UI {last:?}, the state is {:?}", after.public_state()));
    }

    // Backoff and safe theme.
    for e in fx {
        if let Effect::RestartUi { after_ms, safe_theme } = e {
            let n = after.ui_failures();
            if *after_ms != Session::backoff(n) || *safe_theme != (n >= SAFE_MODE_AFTER) {
                return Err(format!("{e:?} after {n} failures"));
            }
        }
    }
    // A restart is never overtaken by the boot timeout that waits for it.
    for e in fx {
        if let (Effect::RestartUi { after_ms, .. }, State::Booting { since }) = (e, next)
            && *since < now + after_ms
        {
            return Err(format!("{e:?} at {now}, but the boot timeout counts from {since}"));
        }
    }
    let reset = fx.contains(&Effect::ThemeReset);
    let reached = after.ui_failures() == SAFE_MODE_AFTER && before.ui_failures() == SAFE_MODE_AFTER - 1;
    if reset != reached {
        return Err(format!("ThemeReset {reset}, failures {} -> {}", before.ui_failures(), after.ui_failures()));
    }

    // Closing and failures name only the apps of this session.
    let hidden: BTreeSet<String> =
        before.background().iter().cloned().chain(before.closing().map(str::to_owned)).collect();
    let front: BTreeSet<String> = apps_of(prev).into_iter().chain(apps_of(next)).collect();
    let mine: BTreeSet<String> = front.union(&hidden).cloned().collect();
    for e in fx {
        let named = match e {
            Effect::RequestClose(a) | Effect::KillTree(a) | Effect::HideApps(a) | Effect::ShowApps(a) => a.clone(),
            Effect::LaunchFailed { app, .. } => vec![app.clone()],
            _ => continue,
        };
        if named.iter().any(|a| !mine.contains(a)) {
            return Err(format!("{e:?} names an app that is not open (was {prev:?})"));
        }
        if matches!(e, Effect::LaunchFailed { .. }) && !matches!(prev, State::Launching { .. }) {
            return Err(format!("{e:?} while {prev:?}"));
        }
    }

    // Timeouts.
    if *event == Event::Tick {
        match next {
            State::Launching { since, .. } if now.saturating_sub(*since) >= LAUNCH_TIMEOUT => {
                return Err(format!("still launching {} ms after the start", now - since));
            }
            State::Booting { since } if now.saturating_sub(*since) >= BOOT_TIMEOUT => {
                return Err(format!("still booting {} ms after the start", now - since));
            }
            State::Returning { since, killed: false, .. } if now.saturating_sub(*since) >= CLOSE_GRACE => {
                return Err("the close grace passed without ending the apps".into());
            }
            _ => {}
        }
    }
    let killed: Vec<&String> =
        fx.iter().filter_map(|e| if let Effect::KillTree(a) = e { Some(a) } else { None }).flatten().collect();
    if killed.iter().collect::<BTreeSet<_>>().len() != killed.len() {
        return Err(format!("ended twice in one step: {killed:?}"));
    }
    check_background(before, event, after, fx)
}

/// Apps kept open: each in one place at a time, never over the limit, and
/// one that is open or closing there is never started a second time.
fn check_background(before: &Session, event: &Event, after: &Session, fx: &[Effect]) -> Result<(), String> {
    let places: Vec<String> = apps_of(after.state())
        .into_iter()
        .chain(after.background().iter().cloned())
        .chain(after.closing().map(str::to_owned))
        .collect();
    if places.iter().collect::<BTreeSet<_>>().len() != places.len() {
        return Err(format!("an app is in two places after {event:?}: {places:?}"));
    }
    if after.background().len() > DEFAULT_BACKGROUND_LIMIT {
        return Err(format!("{:?} over the limit", after.background()));
    }
    let open = |app: &String| before.background().contains(app) || before.closing().any(|c| c == app);
    for e in fx {
        match e {
            Effect::Spawn(app) if open(app) => return Err(format!("{app} started while it was still open")),
            Effect::ShowApps(apps) if !apps.iter().all(|a| before.background().contains(a)) => {
                return Err(format!("{e:?} was not in the background"));
            }
            Effect::HideApps(apps) if apps_of(before.state()) != *apps => {
                return Err(format!("{e:?} was not in front"));
            }
            _ => {}
        }
    }
    Ok(())
}

/// From anywhere, the way home works: Home then nothing left (or a ready UI).
fn check_way_home(session: &Session, now: Millis) -> Result<(), String> {
    let mut s = session.clone();
    if matches!(s.state(), State::Booting { .. }) {
        s.handle(Event::UiReady, now);
    } else {
        s.handle(Event::HomePressed, now);
        s.handle(Event::AppsGone, now);
    }
    if *s.state() != State::Home {
        return Err(format!("from {:?}, Home then AppsGone ends in {:?}", session.state(), s.state()));
    }
    Ok(())
}

#[test]
fn session_keeps_the_rules_under_random_events() {
    let mut runner = runner(1_500);
    let result = runner.run(&session_steps(), |steps| {
        let (mut session, _) = Session::start(0);
        let mut now = 0;
        for (i, (event, gap)) in steps.into_iter().enumerate() {
            now += gap;
            let before = session.clone();
            let fx = session.handle(event.clone(), now);
            check_step(&before, &event, now, &session, &fx)
                .and_then(|()| check_way_home(&session, now))
                .map_err(|e| TestCaseError::fail(format!("step {i} ({event:?} at {now}): {e}")))?;
        }
        Ok(())
    });
    if let Err(e) = result {
        panic!("{e}");
    }
}

// ----- The watchdog -----

const UI: u32 = 100;
const PIDS: [u32; 7] = [100, 101, 102, 200, 201, 300, 301];
const PROCESSES: [&str; 6] = ["tenfoot.exe", "app.exe", "intruder.exe", "taskmgr.exe", "osk.exe", "consent.exe"];

fn window() -> impl Strategy<Value = Window> {
    (prop::sample::select(PIDS.to_vec()), prop::sample::select(PROCESSES.to_vec())).prop_map(|(pid, process)| {
        // The UI's own pids always run the UI program.
        let process = if pid < 200 { "tenfoot.exe" } else { process };
        Window { id: 0, pid, process: process.into(), title: format!("{process} {pid}") }
    })
}

fn phase() -> impl Strategy<Value = Phase> {
    prop::sample::select(vec![Phase::Starting, Phase::Home, Phase::Busy, Phase::App])
}

#[derive(Clone, Debug)]
struct Frame {
    gap: Millis,
    uis: Vec<(u32, Millis)>,
    windows: Vec<Window>,
    foreground: Option<usize>,
    app_pids: Vec<u32>,
    heartbeat_age: Option<Millis>,
    phase: Phase,
    restart: Option<Millis>,
}

fn frame() -> impl Strategy<Value = Frame> {
    (
        (0..3_000u64),
        prop::collection::vec((prop::sample::select(vec![UI, 101, 102]), 0..5_000u64), 0..3),
        prop::collection::vec(window(), 0..6),
        prop::option::of(0..6usize),
        prop::collection::vec(prop::sample::select(vec![200u32, 201, 300]), 0..3),
        prop::option::of(0..10_000u64),
        phase(),
        prop::option::weighted(0.1, 0..5_000u64),
    )
        .prop_map(|(gap, uis, windows, foreground, app_pids, heartbeat_age, phase, restart)| Frame {
            gap,
            uis,
            windows,
            foreground,
            app_pids,
            heartbeat_age,
            phase,
            restart,
        })
}

fn snapshot(f: &Frame, now: Millis) -> Snapshot {
    let mut uis: Vec<UiProcess> = Vec::new();
    for (pid, started_at) in &f.uis {
        if !uis.iter().any(|u| u.pid == *pid) {
            uis.push(UiProcess { pid: *pid, started_at: *started_at });
        }
    }
    let windows: Vec<Window> =
        f.windows.iter().enumerate().map(|(i, w)| Window { id: i as u64 + 1, ..w.clone() }).collect();
    let foreground = f.foreground.filter(|i| *i < windows.len()).map(|i| i as u64 + 1);
    Snapshot {
        now,
        ui_processes: uis,
        windows,
        foreground,
        app_pids: f.app_pids.iter().copied().collect(),
        last_heartbeat: f.heartbeat_age.map(|age| now.saturating_sub(age)),
    }
}

fn check_watchdog(snap: &Snapshot, phase: Phase, restarting: bool, actions: &[Action]) -> Result<(), String> {
    let oldest = snap.ui_processes.iter().min_by_key(|u| (u.started_at, u.pid)).map(|u| u.pid);
    let window = |id: u64| snap.windows.iter().find(|w| w.id == id);
    for a in actions {
        match a {
            Action::Close(id) | Action::Minimize(id) => {
                let Some(w) = window(*id) else { return Err(format!("{a:?}: no such window")) };
                if DEFAULT_EXCEPTIONS.contains(&w.process.as_str()) {
                    return Err(format!("{a:?} touches {} (an exception)", w.process));
                }
                if Some(w.pid) == oldest {
                    return Err(format!("{a:?} touches the launcher's own window"));
                }
                if phase == Phase::App && snap.app_pids.contains(&w.pid) {
                    return Err(format!("{a:?} touches the app in front"));
                }
                if !matches!(phase, Phase::Home | Phase::App) {
                    return Err(format!("{a:?} in {phase:?}"));
                }
            }
            Action::EndUi(pid) => {
                if Some(*pid) == oldest || !snap.ui_processes.iter().any(|u| u.pid == *pid) {
                    return Err(format!("{a:?} (oldest UI {oldest:?})"));
                }
            }
            Action::RaiseUi if phase != Phase::Home => return Err(format!("RaiseUi in {phase:?}")),
            Action::UiFailed(_) if restarting => return Err(format!("{a:?} while a restart is under way")),
            Action::UiFailed(_) if phase == Phase::Starting => return Err(format!("{a:?} while starting")),
            _ => {}
        }
    }
    Ok(())
}

#[test]
fn watchdog_never_touches_exceptions_or_the_app_in_front() {
    let mut runner = runner(800);
    let result = runner.run(&prop::collection::vec(frame(), 1..60), |frames| {
        let mut dog = Watchdog::default();
        let mut now = 10_000;
        let mut restart_until = 0;
        for (i, f) in frames.iter().enumerate() {
            now += f.gap;
            if let Some(after) = f.restart {
                restart_until = now + after;
                dog.ui_restart_scheduled(restart_until);
            }
            let snap = snapshot(f, now);
            let actions = dog.check(&snap, f.phase);
            check_watchdog(&snap, f.phase, now < restart_until, &actions)
                .map_err(|e| TestCaseError::fail(format!("frame {i}: {e}\n  {snap:?}")))?;
        }
        Ok(())
    });
    if let Err(e) = result {
        panic!("{e}");
    }
}

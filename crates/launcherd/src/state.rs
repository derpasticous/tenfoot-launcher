//! The session state machine (plan §3.4).
//!
//! Pure logic: no clock, no windows, no processes. Every input is an [`Event`]
//! with the current time, every output an [`Effect`] the daemon carries out.
//! That makes each row of the plan's table a unit test (below).
//!
//! Frozen contract: `docs/contracts.md` §7.

use launcher_core::protocol::SessionState;

/// Milliseconds on the daemon's monotonic clock.
pub type Millis = u64;

/// Plan §3.4: the UI must send `ready` within this time.
pub const BOOT_TIMEOUT: Millis = 15_000;
/// Plan §3.4: an app's first window must appear within this time.
pub const LAUNCH_TIMEOUT: Millis = 20_000;
/// Plan §3.6: graceful close first, the whole tree is ended after this.
pub const CLOSE_GRACE: Millis = 3_000;
/// Plan §3.5 rule 6 / T8: this many UI failures in a row start safe theme mode.
pub const SAFE_MODE_AFTER: u32 = 3;
/// A UI that stays ready this long resets the failure count.
pub const HEALTHY_AFTER: Millis = 60_000;
/// Plan §3.5 rule 5: restart delays double from 1 s up to 60 s.
pub const BACKOFF_MAX: Millis = 60_000;
/// Apps kept open in the background until the daemon says otherwise
/// (`config.json` `maxBackgroundApps`).
pub const DEFAULT_BACKGROUND_LIMIT: usize = 2;
/// A background app that is still there this long after it was asked to close
/// is forgotten (a window outside its tree that will not go).
pub const FORGET_AFTER: Millis = CLOSE_GRACE + 5_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// Waiting for the UI's `ready`. `since` is when the UI is started: after
    /// a failure that is the end of its backoff, so the boot timeout never
    /// runs out before the restart it waits for has happened.
    Booting {
        since: Millis,
    },
    Home,
    Launching {
        app: String,
        since: Millis,
    },
    App {
        apps: Vec<String>,
    },
    Returning {
        apps: Vec<String>,
        since: Millis,
        killed: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// Time passed; checks the timeouts.
    Tick,
    UiReady,
    /// The watchdog found the UI missing, frozen or without a heartbeat.
    UiFailed,
    LaunchRequested(String),
    /// A top-level window of the app's tree appeared.
    AppWindowAppeared(String),
    /// Home on the remote, the gamepad chord or the UI's `home` message.
    HomePressed,
    /// Home while the app in front is a `keepOpen` app: hide it, keep it
    /// running in the background, show the launcher. An app that is still
    /// starting is closed, as `HomePressed` does.
    HidePressed,
    /// Long-press Home, the gamepad's long chord, or `closeApp` for the app in
    /// front: always close, also a `keepOpen` app.
    ClosePressed,
    /// The app's main process ended on its own (crash or normal exit).
    AppExited(String),
    /// Nothing of the app in front (starting, open or closing) remains.
    AppsGone,
    /// Close an app kept in the background for good.
    CloseBackground(String),
    /// Nothing of a background app remains: it ended by itself, or it has
    /// closed.
    BackgroundGone(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Start the UI after `after_ms` (backoff), in safe theme mode if asked.
    RestartUi {
        after_ms: Millis,
        safe_theme: bool,
    },
    /// Tell the UI the theme was reset (T8).
    ThemeReset,
    Spawn(String),
    HideUi,
    ShowUi,
    /// Bring the UI to the front using the §4.3 ladder.
    RaiseUi,
    /// Ask the apps' windows to close.
    RequestClose(Vec<String>),
    /// End the apps' whole process trees.
    KillTree(Vec<String>),
    /// Minimise the apps' windows and keep their processes: they are in the
    /// `background` list from now on.
    HideApps(Vec<String>),
    /// Bring background apps' windows back in front; nothing is started.
    ShowApps(Vec<String>),
    /// Send `state` to the UI.
    Notify(SessionState),
    LaunchFailed {
        app: String,
        message: String,
    },
}

#[derive(Clone, Debug)]
pub struct Session {
    state: State,
    ui_failures: u32,
    ui_ready_at: Option<Millis>,
    /// Apps kept open behind the launcher, the least recently used first.
    /// Never the app in front, and never one that is closing.
    background: Vec<String>,
    background_limit: usize,
    /// How long the app being started may take to show a window.
    launch_limit: Millis,
    /// Background apps that were asked to close and are not gone yet.
    closing: Vec<Closing>,
}

#[derive(Clone, Debug)]
struct Closing {
    app: String,
    since: Millis,
    killed: bool,
}

impl Session {
    /// The daemon has started and is starting the UI.
    pub fn start(now: Millis) -> (Session, Vec<Effect>) {
        let session = Session {
            state: State::Booting { since: now },
            ui_failures: 0,
            ui_ready_at: None,
            background: Vec::new(),
            background_limit: DEFAULT_BACKGROUND_LIMIT,
            launch_limit: LAUNCH_TIMEOUT,
            closing: Vec::new(),
        };
        let effects = vec![Effect::RestartUi { after_ms: 0, safe_theme: false }, Effect::Notify(SessionState::Booting)];
        (session, effects)
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn ui_failures(&self) -> u32 {
        self.ui_failures
    }

    /// The apps kept open behind the launcher, the least recently used first.
    pub fn background(&self) -> &[String] {
        &self.background
    }

    /// The background apps that are closing and not gone yet.
    pub fn closing(&self) -> impl Iterator<Item = &str> {
        self.closing.iter().map(|c| c.app.as_str())
    }

    /// Most apps kept in the background at once; over it, the least recently
    /// used closes (at the next event or tick).
    pub fn set_background_limit(&mut self, limit: usize) {
        self.background_limit = limit;
    }

    /// The wire form of the current state.
    pub fn public_state(&self) -> SessionState {
        match &self.state {
            State::Booting { .. } => SessionState::Booting,
            State::Home => SessionState::Home,
            State::Launching { app, .. } => SessionState::Launching { app_id: app.clone() },
            State::App { apps } => SessionState::App { app_ids: apps.clone() },
            State::Returning { .. } => SessionState::Returning,
        }
    }

    /// True when the UI should be on screen (watchdog rules 2 and 6).
    pub fn ui_should_be_visible(&self) -> bool {
        matches!(self.state, State::Home)
    }

    /// Restart delay for the n-th failure in a row (1-based): 1, 2, 4 ... 60 s.
    pub fn backoff(failure: u32) -> Millis {
        let exp = failure.saturating_sub(1).min(16);
        (1_000u64 << exp).min(BACKOFF_MAX)
    }

    fn go(&mut self, state: State, effects: &mut Vec<Effect>) {
        self.state = state;
        effects.push(Effect::Notify(self.public_state()));
    }

    fn go_home(&mut self, effects: &mut Vec<Effect>) {
        effects.push(Effect::ShowUi);
        effects.push(Effect::RaiseUi);
        self.go(State::Home, effects);
    }

    fn start_returning(&mut self, apps: Vec<String>, now: Millis, effects: &mut Vec<Effect>) {
        effects.push(Effect::RequestClose(apps.clone()));
        self.go(State::Returning { apps, since: now, killed: false }, effects);
    }

    fn close_background(&mut self, app: &str, now: Millis, effects: &mut Vec<Effect>) {
        let Some(at) = self.background.iter().position(|a| a == app) else { return };
        let app = self.background.remove(at);
        effects.push(Effect::RequestClose(vec![app.clone()]));
        self.closing.push(Closing { app, since: now, killed: false });
    }

    /// For the next launch: a game takes longer than an app.
    pub fn set_launch_limit(&mut self, limit: Millis) {
        self.launch_limit = limit;
    }

    /// Closes the least recently used apps over the limit.
    fn keep_the_limit(&mut self, now: Millis, effects: &mut Vec<Effect>) {
        while self.background.len() > self.background_limit {
            // A game goes last: closing it could lose what was not saved.
            let first = self.background.iter().find(|a| !launcher_core::games::is_game(a));
            let oldest = first.unwrap_or(&self.background[0]).clone();
            self.close_background(&oldest, now, effects);
        }
    }

    pub fn handle(&mut self, event: Event, now: Millis) -> Vec<Effect> {
        let mut fx = Vec::new();
        match event {
            Event::Tick => self.tick(now, &mut fx),
            Event::UiReady => {
                self.ui_ready_at = Some(now);
                if matches!(self.state, State::Booting { .. }) {
                    self.go_home(&mut fx);
                }
            }
            Event::UiFailed => {
                self.ui_failures += 1;
                self.ui_ready_at = None;
                let safe_theme = self.ui_failures >= SAFE_MODE_AFTER;
                if self.ui_failures == SAFE_MODE_AFTER {
                    fx.push(Effect::ThemeReset);
                }
                let after_ms = Session::backoff(self.ui_failures);
                fx.push(Effect::RestartUi { after_ms, safe_theme });
                // An app keeps running while the hidden UI restarts.
                if matches!(self.state, State::Home | State::Booting { .. }) {
                    self.go(State::Booting { since: now + after_ms }, &mut fx);
                }
            }
            Event::LaunchRequested(app) => {
                // One app in front at a time; other states ignore launches.
                // So does an app that is closing: it starts once it is gone.
                if self.state != State::Home || self.closing.iter().any(|c| c.app == app) {
                    return fx;
                }
                if let Some(at) = self.background.iter().position(|a| *a == app) {
                    // Still open behind the launcher: its window comes back.
                    self.background.remove(at);
                    fx.push(Effect::ShowApps(vec![app.clone()]));
                    fx.push(Effect::HideUi);
                    self.go(State::App { apps: vec![app] }, &mut fx);
                } else {
                    fx.push(Effect::Spawn(app.clone()));
                    self.go(State::Launching { app, since: now }, &mut fx);
                }
            }
            Event::AppWindowAppeared(app) => {
                if let State::Launching { app: launching, .. } = &self.state
                    && *launching == app
                {
                    fx.push(Effect::HideUi);
                    self.go(State::App { apps: vec![app] }, &mut fx);
                }
            }
            Event::HidePressed if matches!(self.state, State::App { .. }) => {
                let State::App { apps } = std::mem::replace(&mut self.state, State::Home) else { return fx };
                // The launcher comes in front first, so nothing else shows
                // while the app's window goes away.
                fx.push(Effect::ShowUi);
                fx.push(Effect::RaiseUi);
                fx.push(Effect::HideApps(apps.clone()));
                self.background.extend(apps);
                self.keep_the_limit(now, &mut fx);
                self.go(State::Home, &mut fx);
            }
            Event::HomePressed | Event::HidePressed | Event::ClosePressed => match &self.state {
                State::Launching { app, .. } => {
                    let apps = vec![app.clone()];
                    self.start_returning(apps, now, &mut fx);
                }
                State::App { apps } => {
                    let apps = apps.clone();
                    self.start_returning(apps, now, &mut fx);
                }
                // Rule 4 is already under way, or nothing is running: make sure
                // the UI is in front anyway.
                State::Home | State::Returning { .. } => fx.push(Effect::RaiseUi),
                State::Booting { .. } => {}
            },
            Event::AppExited(app) => match &mut self.state {
                State::Launching { app: launching, .. } if *launching == app => {
                    fx.push(Effect::LaunchFailed {
                        app: app.clone(),
                        message: "The app closed before it opened. Try again.".into(),
                    });
                    self.start_returning(vec![app], now, &mut fx);
                }
                State::App { apps } => {
                    apps.retain(|a| *a != app);
                    // Its helpers may still run: close what is left of the tree.
                    if apps.is_empty() {
                        self.start_returning(vec![app], now, &mut fx);
                    }
                }
                _ => {}
            },
            Event::AppsGone => match &self.state {
                State::Returning { .. } | State::App { .. } => self.go_home(&mut fx),
                State::Launching { app, .. } => {
                    fx.push(Effect::LaunchFailed {
                        app: app.clone(),
                        message: "The app closed before it opened. Try again.".into(),
                    });
                    self.go_home(&mut fx);
                }
                _ => {}
            },
            Event::CloseBackground(app) => self.close_background(&app, now, &mut fx),
            Event::BackgroundGone(app) => {
                self.background.retain(|a| *a != app);
                self.closing.retain(|c| c.app != app);
            }
        }
        fx
    }

    fn tick(&mut self, now: Millis, fx: &mut Vec<Effect>) {
        if let Some(ready) = self.ui_ready_at
            && now.saturating_sub(ready) >= HEALTHY_AFTER
        {
            self.ui_failures = 0;
        }
        let expired = |since: Millis, limit: Millis| now.saturating_sub(since) >= limit;
        let launch_limit = self.launch_limit;
        self.keep_the_limit(now, fx);
        for c in self.closing.iter_mut().filter(|c| !c.killed && expired(c.since, CLOSE_GRACE)) {
            c.killed = true;
            fx.push(Effect::KillTree(vec![c.app.clone()]));
        }
        self.closing.retain(|c| !expired(c.since, FORGET_AFTER));
        match &mut self.state {
            State::Booting { since } if expired(*since, BOOT_TIMEOUT) => {
                // Counts as a failure; `UiFailed` restarts with backoff.
                fx.extend(self.handle(Event::UiFailed, now));
            }
            State::Launching { app, since } if expired(*since, launch_limit) => {
                let app = std::mem::take(app);
                fx.push(Effect::LaunchFailed {
                    app: app.clone(),
                    message: "The app did not open. Try again, or ask for help.".into(),
                });
                fx.push(Effect::KillTree(vec![app.clone()]));
                self.go(State::Returning { apps: vec![app], since: now, killed: true }, fx);
            }
            State::Returning { apps, since, killed } if !*killed && expired(*since, CLOSE_GRACE) => {
                *killed = true;
                fx.push(Effect::KillTree(apps.clone()));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home() -> Session {
        let (mut s, _) = Session::start(0);
        s.handle(Event::UiReady, 100);
        assert_eq!(*s.state(), State::Home);
        s
    }

    fn running(app: &str) -> Session {
        let mut s = home();
        s.handle(Event::LaunchRequested(app.into()), 1_000);
        s.handle(Event::AppWindowAppeared(app.into()), 2_000);
        s
    }

    #[test]
    fn booting_starts_the_ui_and_ready_goes_home() {
        let (mut s, fx) = Session::start(0);
        assert!(fx.contains(&Effect::RestartUi { after_ms: 0, safe_theme: false }));
        let fx = s.handle(Event::UiReady, 500);
        assert_eq!(*s.state(), State::Home);
        assert!(fx.contains(&Effect::RaiseUi));
        assert!(fx.contains(&Effect::Notify(SessionState::Home)));
    }

    #[test]
    fn boot_timeout_restarts_with_backoff_then_safe_theme() {
        let (mut s, _) = Session::start(0);
        let fx = s.handle(Event::Tick, BOOT_TIMEOUT - 1);
        assert!(fx.is_empty());
        let fx = s.handle(Event::Tick, BOOT_TIMEOUT);
        assert!(fx.contains(&Effect::RestartUi { after_ms: 1_000, safe_theme: false }));
        // Each restart gets its full boot time, counted from the restart.
        let second = BOOT_TIMEOUT + 1_000 + BOOT_TIMEOUT;
        assert!(s.handle(Event::Tick, second - 1).is_empty());
        let fx = s.handle(Event::Tick, second);
        assert!(fx.contains(&Effect::RestartUi { after_ms: 2_000, safe_theme: false }));
        let third = second + 2_000 + BOOT_TIMEOUT;
        let fx = s.handle(Event::Tick, third);
        assert!(fx.contains(&Effect::ThemeReset), "{fx:?}");
        assert!(fx.contains(&Effect::RestartUi { after_ms: 4_000, safe_theme: true }));
        // The fourth failure stays in safe mode but does not announce it again.
        let fx = s.handle(Event::Tick, third + 4_000 + BOOT_TIMEOUT);
        assert!(!fx.contains(&Effect::ThemeReset));
        assert_eq!(s.ui_failures(), 4);
    }

    /// Found by the stress test (a UI that crashes on every start): once the
    /// backoff was longer than the boot timeout, the timeout fired before the
    /// restart, pushed the restart further out, and the UI never started again.
    #[test]
    fn the_boot_timeout_never_runs_out_before_the_restart_it_waits_for() {
        let (mut s, _) = Session::start(0);
        let mut now = 0;
        for failure in 1..=10 {
            let fx = s.handle(Event::UiFailed, now);
            let after = Session::backoff(failure);
            assert!(fx.contains(&Effect::RestartUi { after_ms: after, safe_theme: failure >= SAFE_MODE_AFTER }));
            // No new failure (and so no later restart) before the restart is due.
            assert!(s.handle(Event::Tick, now + after).is_empty(), "failure {failure}");
            now += after + BOOT_TIMEOUT;
            assert!(s.handle(Event::Tick, now - 1).is_empty());
        }
    }

    #[test]
    fn backoff_doubles_up_to_a_minute() {
        let delays: Vec<Millis> = (1..=9).map(Session::backoff).collect();
        assert_eq!(delays, [1_000, 2_000, 4_000, 8_000, 16_000, 32_000, 60_000, 60_000, 60_000]);
        assert_eq!(Session::backoff(u32::MAX), 60_000);
    }

    #[test]
    fn a_healthy_minute_resets_the_failure_count() {
        let (mut s, _) = Session::start(0);
        s.handle(Event::UiFailed, 10);
        s.handle(Event::UiFailed, 20);
        s.handle(Event::UiReady, 1_000);
        s.handle(Event::Tick, 1_000 + HEALTHY_AFTER - 1);
        assert_eq!(s.ui_failures(), 2);
        s.handle(Event::Tick, 1_000 + HEALTHY_AFTER);
        assert_eq!(s.ui_failures(), 0);
    }

    #[test]
    fn launch_then_window_hides_the_ui() {
        let mut s = home();
        let fx = s.handle(Event::LaunchRequested("youtube".into()), 1_000);
        assert!(fx.contains(&Effect::Spawn("youtube".into())));
        assert!(matches!(s.state(), State::Launching { .. }));
        // A window of some other app does not count.
        assert!(s.handle(Event::AppWindowAppeared("other".into()), 1_500).is_empty());
        let fx = s.handle(Event::AppWindowAppeared("youtube".into()), 2_000);
        assert!(fx.contains(&Effect::HideUi));
        assert_eq!(*s.state(), State::App { apps: vec!["youtube".into()] });
    }

    #[test]
    fn launch_timeout_shows_an_error_and_returns_home() {
        let mut s = home();
        s.handle(Event::LaunchRequested("slow".into()), 1_000);
        let fx = s.handle(Event::Tick, 1_000 + LAUNCH_TIMEOUT);
        assert!(fx.iter().any(|e| matches!(e, Effect::LaunchFailed { app, .. } if app == "slow")));
        assert!(fx.contains(&Effect::KillTree(vec!["slow".into()])));
        // No second kill after the grace time.
        assert!(
            !s.handle(Event::Tick, 1_000 + LAUNCH_TIMEOUT + CLOSE_GRACE)
                .iter()
                .any(|e| matches!(e, Effect::KillTree(_)))
        );
        let fx = s.handle(Event::AppsGone, 30_000);
        assert_eq!(*s.state(), State::Home);
        assert!(fx.contains(&Effect::ShowUi) && fx.contains(&Effect::RaiseUi));
    }

    #[test]
    fn launches_are_ignored_unless_home() {
        let mut s = running("a");
        assert!(s.handle(Event::LaunchRequested("b".into()), 3_000).is_empty());
        let (mut booting, _) = Session::start(0);
        assert!(booting.handle(Event::LaunchRequested("b".into()), 10).is_empty());
    }

    #[test]
    fn home_closes_gracefully_then_by_force() {
        let mut s = running("youtube");
        let fx = s.handle(Event::HomePressed, 10_000);
        assert!(fx.contains(&Effect::RequestClose(vec!["youtube".into()])));
        assert!(fx.contains(&Effect::Notify(SessionState::Returning)));
        assert!(s.handle(Event::Tick, 10_000 + CLOSE_GRACE - 1).is_empty());
        let fx = s.handle(Event::Tick, 10_000 + CLOSE_GRACE);
        assert_eq!(fx, vec![Effect::KillTree(vec!["youtube".into()])]);
        // Pressing Home again while returning only re-raises the UI.
        assert_eq!(s.handle(Event::HomePressed, 13_500), vec![Effect::RaiseUi]);
        s.handle(Event::AppsGone, 14_000);
        assert_eq!(*s.state(), State::Home);
    }

    #[test]
    fn home_while_loading_closes_the_app() {
        // T2: "while a page is still loading".
        let mut s = home();
        s.handle(Event::LaunchRequested("roku".into()), 1_000);
        let fx = s.handle(Event::HomePressed, 1_500);
        assert!(fx.contains(&Effect::RequestClose(vec!["roku".into()])));
        assert!(matches!(s.state(), State::Returning { .. }));
    }

    #[test]
    fn app_exit_returns_home() {
        let mut s = running("game");
        let fx = s.handle(Event::AppExited("game".into()), 5_000);
        assert!(fx.contains(&Effect::RequestClose(vec!["game".into()])));
        s.handle(Event::AppsGone, 5_100);
        assert_eq!(*s.state(), State::Home);
    }

    #[test]
    fn crash_with_no_leftovers_goes_straight_home() {
        let mut s = running("game");
        let fx = s.handle(Event::AppsGone, 5_000);
        assert_eq!(*s.state(), State::Home);
        assert!(fx.contains(&Effect::ShowUi));
    }

    #[test]
    fn early_exit_while_launching_is_reported() {
        let mut s = home();
        s.handle(Event::LaunchRequested("bad".into()), 1_000);
        let fx = s.handle(Event::AppExited("bad".into()), 1_200);
        assert!(fx.iter().any(|e| matches!(e, Effect::LaunchFailed { .. })));
    }

    #[test]
    fn ui_failure_while_an_app_runs_keeps_the_app() {
        let mut s = running("youtube");
        let fx = s.handle(Event::UiFailed, 8_000);
        assert!(fx.iter().any(|e| matches!(e, Effect::RestartUi { .. })));
        assert!(matches!(s.state(), State::App { .. }));
    }

    #[test]
    fn ui_failure_at_home_waits_for_ready_again() {
        let mut s = home();
        s.handle(Event::UiFailed, 8_000);
        assert!(matches!(s.state(), State::Booting { .. }));
        s.handle(Event::UiReady, 9_500);
        assert_eq!(*s.state(), State::Home);
    }

    /// `app` opened and hidden behind the launcher.
    fn hide(s: &mut Session, app: &str, now: Millis) -> Vec<Effect> {
        s.handle(Event::LaunchRequested(app.into()), now);
        s.handle(Event::AppWindowAppeared(app.into()), now + 100);
        s.handle(Event::HidePressed, now + 200)
    }

    #[test]
    fn close_closes_the_app_in_front() {
        let mut s = running("a");
        let fx = s.handle(Event::ClosePressed, 10_000);
        assert!(fx.contains(&Effect::RequestClose(vec!["a".into()])));
        assert!(matches!(s.state(), State::Returning { .. }));
        assert!(s.background().is_empty());
    }

    #[test]
    fn hide_keeps_the_app_and_goes_home_at_once() {
        let mut s = running("a");
        let fx = s.handle(Event::HidePressed, 10_000);
        assert_eq!(
            fx,
            vec![
                Effect::ShowUi,
                Effect::RaiseUi,
                Effect::HideApps(vec!["a".into()]),
                Effect::Notify(SessionState::Home)
            ],
            "the launcher is in front before the app's window goes"
        );
        assert_eq!(*s.state(), State::Home);
        assert_eq!(s.background(), ["a"]);
        // Home again only raises the launcher; the app stays.
        assert_eq!(s.handle(Event::HidePressed, 11_000), vec![Effect::RaiseUi]);
        assert_eq!(s.handle(Event::HomePressed, 11_000), vec![Effect::RaiseUi]);
        assert!(s.handle(Event::Tick, 60_000).is_empty());
        assert_eq!(s.background(), ["a"]);
    }

    #[test]
    fn hide_while_the_app_is_starting_closes_it() {
        let mut s = home();
        s.handle(Event::LaunchRequested("a".into()), 1_000);
        let fx = s.handle(Event::HidePressed, 1_500);
        assert!(fx.contains(&Effect::RequestClose(vec!["a".into()])));
        assert!(matches!(s.state(), State::Returning { .. }));
        assert!(s.background().is_empty());
    }

    #[test]
    fn launching_a_background_app_shows_it_instead_of_starting_it() {
        let mut s = home();
        hide(&mut s, "a", 1_000);
        let fx = s.handle(Event::LaunchRequested("a".into()), 5_000);
        assert_eq!(
            fx,
            vec![
                Effect::ShowApps(vec!["a".into()]),
                Effect::HideUi,
                Effect::Notify(SessionState::App { app_ids: vec!["a".into()] })
            ]
        );
        assert_eq!(*s.state(), State::App { apps: vec!["a".into()] });
        assert!(s.background().is_empty(), "the app in front is not in the background");
        // And it hides again, or closes for good.
        s.handle(Event::HidePressed, 6_000);
        assert_eq!(s.background(), ["a"]);
        s.handle(Event::LaunchRequested("a".into()), 7_000);
        assert!(s.handle(Event::ClosePressed, 8_000).contains(&Effect::RequestClose(vec!["a".into()])));
    }

    #[test]
    fn another_app_opens_and_closes_over_a_background_app() {
        let mut s = home();
        hide(&mut s, "a", 1_000);
        assert!(s.handle(Event::LaunchRequested("b".into()), 5_000).contains(&Effect::Spawn("b".into())));
        s.handle(Event::AppWindowAppeared("b".into()), 5_500);
        s.handle(Event::AppExited("a".into()), 5_600);
        assert_eq!(*s.state(), State::App { apps: vec!["b".into()] }, "a's end says nothing about b");
        s.handle(Event::HomePressed, 6_000);
        s.handle(Event::AppsGone, 6_500);
        assert_eq!(*s.state(), State::Home);
        assert_eq!(s.background(), ["a"]);
    }

    #[test]
    fn over_the_limit_the_least_recently_used_closes() {
        let mut s = home();
        hide(&mut s, "a", 1_000);
        hide(&mut s, "b", 2_000);
        // a was used last: b is the oldest now.
        s.handle(Event::LaunchRequested("a".into()), 3_000);
        s.handle(Event::HidePressed, 3_500);
        assert_eq!(s.background(), ["b", "a"]);
        let fx = hide(&mut s, "c", 4_000);
        assert!(fx.contains(&Effect::RequestClose(vec!["b".into()])), "{fx:?}");
        assert_eq!(s.background(), ["a", "c"]);
        assert_eq!(s.closing().collect::<Vec<_>>(), ["b"]);
        assert_eq!(*s.state(), State::Home, "home does not wait for it");
        // A lower limit counts from the next tick.
        s.set_background_limit(1);
        assert_eq!(s.handle(Event::Tick, 4_500), vec![Effect::RequestClose(vec!["a".into()])]);
        assert_eq!(s.background(), ["c"]);
    }

    #[test]
    fn closing_a_background_app_asks_then_ends_it_then_forgets_it() {
        let mut s = home();
        hide(&mut s, "a", 1_000);
        let close = || Event::CloseBackground("a".into());
        assert_eq!(s.handle(close(), 10_000), vec![Effect::RequestClose(vec!["a".into()])]);
        assert!(s.background().is_empty());
        assert!(s.handle(close(), 10_100).is_empty(), "asked once");
        assert!(s.handle(Event::LaunchRequested("a".into()), 10_200).is_empty(), "not while it closes");
        assert!(s.handle(Event::Tick, 10_000 + CLOSE_GRACE - 1).is_empty());
        assert_eq!(s.handle(Event::Tick, 10_000 + CLOSE_GRACE), vec![Effect::KillTree(vec!["a".into()])]);
        assert!(s.handle(Event::Tick, 10_000 + CLOSE_GRACE + 500).is_empty(), "ended once");
        s.handle(Event::Tick, 10_000 + FORGET_AFTER);
        assert_eq!(s.closing().count(), 0);
        assert!(s.handle(Event::LaunchRequested("a".into()), 20_000).contains(&Effect::Spawn("a".into())));
    }

    #[test]
    fn a_background_app_that_ends_leaves_the_set() {
        let mut s = home();
        hide(&mut s, "a", 1_000);
        assert!(s.handle(Event::BackgroundGone("a".into()), 5_000).is_empty());
        assert!(s.background().is_empty());
        assert!(s.handle(Event::LaunchRequested("a".into()), 6_000).contains(&Effect::Spawn("a".into())));
    }

    #[test]
    fn a_background_app_outlives_a_restart_of_the_launcher() {
        let mut s = home();
        hide(&mut s, "a", 1_000);
        s.handle(Event::UiFailed, 5_000);
        s.handle(Event::UiReady, 7_000);
        assert_eq!(*s.state(), State::Home);
        assert_eq!(s.background(), ["a"]);
    }

    #[test]
    fn ui_visibility_follows_the_state() {
        assert!(home().ui_should_be_visible());
        assert!(!running("a").ui_should_be_visible());
        assert!(!Session::start(0).0.ui_should_be_visible());
    }
}

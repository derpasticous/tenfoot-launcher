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
    /// Home while the app in front is a `keepOpen` app (Wave 2b): hide it,
    /// keep it running in the background, show the launcher. Until Wave 2b
    /// builds the background set this closes the app like `HomePressed`.
    HidePressed,
    /// Long-press Home, the gamepad's long chord, or `closeApp` for the app in
    /// front: always close, also a `keepOpen` app.
    ClosePressed,
    /// The app's main process ended on its own (crash or normal exit).
    AppExited(String),
    /// No process of any app remains.
    AppsGone,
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
    /// Wave 2b: minimise the apps' windows and keep their processes (the
    /// `background` list). Not produced until Wave 2b builds `HidePressed`.
    HideApps(Vec<String>),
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
}

impl Session {
    /// The daemon has started and is starting the UI.
    pub fn start(now: Millis) -> (Session, Vec<Effect>) {
        let session = Session { state: State::Booting { since: now }, ui_failures: 0, ui_ready_at: None };
        let effects = vec![Effect::RestartUi { after_ms: 0, safe_theme: false }, Effect::Notify(SessionState::Booting)];
        (session, effects)
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn ui_failures(&self) -> u32 {
        self.ui_failures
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
                // One app at a time in Phase 1; other states ignore launches.
                if self.state == State::Home {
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
            // Wave 2b gives `HidePressed` its own row; until then all three close.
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
        match &mut self.state {
            State::Booting { since } if expired(*since, BOOT_TIMEOUT) => {
                // Counts as a failure; `UiFailed` restarts with backoff.
                fx.extend(self.handle(Event::UiFailed, now));
            }
            State::Launching { app, since } if expired(*since, LAUNCH_TIMEOUT) => {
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

    /// Until Wave 2b, hiding and closing both close the app in front.
    #[test]
    fn hide_and_close_close_for_now() {
        for event in [Event::HidePressed, Event::ClosePressed] {
            let mut s = running("a");
            let fx = s.handle(event, 10_000);
            assert!(fx.contains(&Effect::RequestClose(vec!["a".into()])));
            assert!(matches!(s.state(), State::Returning { .. }));
        }
    }

    #[test]
    fn ui_visibility_follows_the_state() {
        assert!(home().ui_should_be_visible());
        assert!(!running("a").ui_should_be_visible());
        assert!(!Session::start(0).0.ui_should_be_visible());
    }
}

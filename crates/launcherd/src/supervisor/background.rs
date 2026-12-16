//! Apps kept open in the background (`keepOpen`, docs/contracts.md §7).
//!
//! Home on such an app hides it: its windows are minimised and its processes
//! stay, so its music or video can go on and the now-playing card still shows
//! it. Its tile brings the window back instead of starting it again. Which
//! apps are in the background is the state machine's (`state.rs`); this file
//! holds their windows and carries the rest out:
//!
//! - an app that ends by itself while hidden leaves the set, quietly (no
//!   `appExited`: that is about the app in front);
//! - an app cannot start while its old copy closes, or while another app that
//!   shares its browser profile is open (one browser runs both), so such a
//!   launch closes the old one first and waits for it.

use super::*;

/// A hidden app's windows and what the fullscreen rules know of it.
pub(super) struct Hidden {
    windows: Vec<WindowId>,
    run: fullscreen::Kept,
}

#[derive(Default)]
pub(super) struct BackgroundRun {
    hidden: BTreeMap<String, Hidden>,
    /// A chosen app waiting for another to close.
    pub(super) launch_next: Option<String>,
}

impl<D: Desktop> Daemon<D> {
    /// Home, from the remote or the screen: the app in front closes, or hides
    /// when its tile says "Keep open when I go Home".
    pub(super) fn home_pressed(&mut self, now: Millis) {
        if self.background.launch_next.take().is_some() {
            let state = self.session.public_state();
            self.send(DaemonMessage::State { state });
        }
        let event = if self.keeps_the_app_in_front() { Event::HidePressed } else { Event::HomePressed };
        self.feed(event, now);
    }

    /// An app with no window to bring back later closes as ever.
    fn keeps_the_app_in_front(&self) -> bool {
        let State::App { apps } = self.session.state() else { return false };
        let has_window =
            self.takeover.target().is_some_and(|(app, id)| apps.iter().any(|a| a == app) && self.window_alive(id));
        let kept = |id: &String| self.app(id).is_some_and(|a| a.keep_open || a.start_hidden);
        self.config.max_background_apps > 0 && has_window && apps.iter().all(kept)
    }

    /// `Effect::HideApps`.
    pub(super) fn hide_app(&mut self, app: &str) {
        let windows = self.app_windows(app);
        for &id in &windows {
            self.desk.minimize(id);
        }
        if let Some(run) = self.takeover.set_aside() {
            self.background.hidden.insert(app.to_string(), Hidden { windows, run });
        }
        self.log(format!("{app}: kept open in the background"));
    }

    /// `Effect::ShowApps`: the window comes back, full screen as before.
    pub(super) fn show_app_again(&mut self, app: &str, now: Millis) {
        let Some(hidden) = self.background.hidden.remove(app) else { return };
        self.radio_make_way();
        self.visualiser_end();
        let main = hidden.run.window();
        for id in hidden.windows {
            if Some(id) != main && self.window_alive(id) {
                self.desk.raise(id);
            }
        }
        self.takeover.bring_back(&mut self.desk, hidden.run, now);
        self.launched(app);
        self.log(format!("{app}: brought back from the background"));
    }

    /// The main window of a hidden app, while it exists.
    pub(super) fn hidden_window(&self, app: &str) -> Option<WindowId> {
        let id = self.background.hidden.get(app)?.run.window()?;
        self.window_alive(id).then_some(id)
    }

    /// Whether `id` is a window Home put away. Over another app it is put
    /// away again, never closed.
    pub(super) fn is_hidden_window(&self, id: WindowId) -> bool {
        self.background.hidden.values().any(|h| h.windows.contains(&id))
    }

    /// True while an app is kept in the background, or one is closing there.
    pub(super) fn background_in_use(&self) -> bool {
        !self.session.background().is_empty() || self.session.closing().next().is_some()
    }

    pub(super) fn close_background_apps(&mut self, now: Millis) {
        for app in self.session.background().to_vec() {
            self.feed(Event::CloseBackground(app), now);
        }
    }

    /// Before `app` starts or comes back: true when it has to wait until
    /// another app (or its own old copy) has closed. The tick then starts it.
    pub(super) fn waits_for_a_close(&mut self, app: &str, now: Millis) -> bool {
        let in_background = |d: &Self, id: &str| d.session.background().iter().any(|a| a == id);
        if in_background(self, app) && self.app_windows(app).is_empty() {
            self.log(format!("{app}: has no window to bring back; starting it again"));
            self.feed(Event::CloseBackground(app.into()), now);
            self.desk.kill_tree(app);
        }
        for other in self.session.background().to_vec() {
            if other != app && self.same_browser(app, &other) {
                self.log(format!("{other}: closing, {app} opens in the same browser profile"));
                self.feed(Event::CloseBackground(other), now);
            }
        }
        let waits = self.must_wait(app);
        self.background.launch_next = waits.then(|| app.to_string());
        if waits {
            // The screen says "Opening ..." meanwhile.
            self.send(DaemonMessage::State { state: SessionState::Launching { app_id: app.into() } });
        }
        waits
    }

    fn must_wait(&self, app: &str) -> bool {
        self.session.closing().any(|other| other == app || self.same_browser(app, other))
    }

    /// Whether the two run in one browser process (one profile).
    fn same_browser(&self, a: &str, b: &str) -> bool {
        let profile = |id| self.apps.get(id).and_then(shared_profile);
        profile(a).is_some() && profile(a) == profile(b)
    }

    /// Each tick: which background apps are gone, and the launch that waited
    /// for one. `running` is this tick's one look at the process trees.
    pub(super) fn background_tick(&mut self, running: &[String], now: Millis) {
        let closing: Vec<String> = self.session.closing().map(str::to_string).collect();
        for app in self.session.background().to_vec() {
            let window = self.hidden_window(&app);
            if window.is_none() && !running.contains(&app) {
                self.log(format!("{app}: ended in the background"));
                self.feed(Event::BackgroundGone(app), now);
            } else if self.app(&app).is_none() {
                self.log(format!("{app}: its tile is gone; closing it"));
                self.feed(Event::CloseBackground(app), now);
            } else if window.is_none() && self.desk.exit_code(&app).is_some() && self.app_windows(&app).is_empty() {
                self.log(format!("{app}: ended in the background; closing what it left"));
                self.feed(Event::CloseBackground(app), now);
            }
        }
        for app in closing {
            if self.hidden_window(&app).is_none() && !running.contains(&app) {
                self.feed(Event::BackgroundGone(app), now);
            }
        }
        let known: BTreeSet<&str> =
            self.session.background().iter().map(String::as_str).chain(self.session.closing()).collect();
        self.background.hidden.retain(|app, _| known.contains(app.as_str()));

        if let Some(app) = self.background.launch_next.clone()
            && !self.must_wait(&app)
        {
            self.background.launch_next = None;
            if let Err(message) = self.launch(&app, now) {
                self.send(DaemonMessage::LaunchFailed { app_id: app, message });
            }
        }
    }
}

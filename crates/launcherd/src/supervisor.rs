//! The daemon's run loop (plan §3.3–3.6): starting, closing and ending app
//! process trees, starting and restarting the UI, and tying the state machine
//! (`state.rs`), the watchdog (`watchdog.rs`), feature C (`fullscreen.rs`), the
//! platform layer and IPC together.
//!
//! [`Daemon`] is written against the platform traits and takes the time as an
//! argument, so the tests run it on `FakeDesktop` with a fake clock. Every 500 ms
//! [`Daemon::tick`] takes a snapshot, feeds the state machine and the watchdog,
//! runs the fullscreen rules and carries out what they decide.
//!
//! ## Seams for the other Wave 2 agents
//! - **Pipe servers** (app-shell agent): [`Hooks::start_pipes`] receives the
//!   sender for [`Incoming`] and the receiver of the UI outbox.
//! - **Input** (autolaunch-and-shell agent, `input/`): [`Hooks::start_input`]
//!   receives a sender; send each action with [`send_action`]. Inside the loop
//!   that is [`Daemon::input`].
//! - **Session modes** (autolaunch-and-shell agent, `session.rs`): implement
//!   [`SessionHandler`] and pass it in [`Hooks::session`]; autolaunch and
//!   shell-mode requests from the UI and `launcherctl` go to it, and its
//!   `tick` runs every 500 ms (the 30-second revert).

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use launcher_core::apps::{AppEntry, BrowserChoice, Launch, RowsFile};
use launcher_core::browsers::{BrowserKind, WebLaunch, backend};
use launcher_core::config::{Config, ConfigPaths, write_json};
use launcher_core::protocol::{
    Action, AutolaunchMethod, AutolaunchRequest, AutolaunchStatus, ConfigFile, CtlRequest, CtlResponse, DaemonMessage,
    DaemonStatus, PROTOCOL_VERSION, SessionState, ShellModeRequest, ShellModeStatus, ThemeRequest, UiMessage,
};

use crate::fullscreen::{self, AppKind, Scene, Takeover};
use crate::ipc::{Incoming, UiOutbox};
use crate::platform::{AppProcesses, FullscreenControl, WindowSystem};
use crate::state::{CLOSE_GRACE, Effect, Event, Millis, Session, State};
use crate::watchdog::{self, Action as WdAction, DEFAULT_EXCEPTIONS, Phase, Snapshot, UiProcess, Watchdog, WindowId};

/// The process-tree key of the launcher UI in `AppProcesses` (not a valid app ID).
pub const UI_KEY: &str = "@ui";
/// Passed to the UI when it must start with the safe theme (T8).
pub const SAFE_THEME_FLAG: &str = "--safe-theme";
/// The UI's executable, next to `launcherd.exe` unless `TV_LAUNCHER_UI` says otherwise.
pub const UI_EXE: &str = "tv-launcher.exe";
/// Store apps are spawned as this prefix plus their app user model ID; the
/// Windows `AppProcesses` activates them instead of running a program.
pub const STORE_APP_PREFIX: &str = "shell:AppsFolder\\";
/// If apps still have not gone this long after the graceful close started,
/// the daemon goes home anyway (rule 4: Home always ends in `Home`).
pub const FORCE_HOME_AFTER: Millis = CLOSE_GRACE + 5_000;
/// Time a restarted UI gets before rules 1 and 6 look at it again.
pub const UI_START_ALLOWANCE: Millis = 3_000;
const LOG_LINES: usize = 500;

/// Everything all three platform traits offer: what the run loop needs.
pub trait Desktop: WindowSystem + FullscreenControl + AppProcesses {}
impl<T: WindowSystem + FullscreenControl + AppProcesses> Desktop for T {}

/// How to start the launcher UI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UiCommand {
    pub program: PathBuf,
    pub args: Vec<String>,
}

/// What the daemon needs to know about this computer.
#[derive(Clone, Debug)]
pub struct Options {
    pub paths: ConfigPaths,
    /// `%LOCALAPPDATA%\tv-launcher\profiles` (plan §3.8).
    pub profiles_root: PathBuf,
    pub ui: UiCommand,
    /// Installed browsers and their executables.
    pub browsers: HashMap<BrowserKind, PathBuf>,
    /// Print log lines to stderr as well.
    pub echo_log: bool,
}

/// Feature B and D requests, answered by the autolaunch-and-shell agent's code.
pub trait SessionHandler {
    /// Answers one autolaunch request with the messages for the UI.
    fn autolaunch(&mut self, request: AutolaunchRequest, now: Millis) -> Result<Vec<DaemonMessage>, String>;
    /// Answers one shell-mode request with the messages for the UI.
    fn shell_mode(&mut self, request: ShellModeRequest, now: Millis) -> Result<Vec<DaemonMessage>, String>;
    /// Every 500 ms (for example the 30-second "keep these changes?" countdown).
    fn tick(&mut self, now: Millis) -> Vec<DaemonMessage>;
    fn autolaunch_status(&self) -> AutolaunchStatus;
    fn shell_mode_status(&self) -> ShellModeStatus;
}

/// Stands in until `session.rs` is built.
pub struct NoSession;

impl SessionHandler for NoSession {
    fn autolaunch(&mut self, _: AutolaunchRequest, _: Millis) -> Result<Vec<DaemonMessage>, String> {
        Err("autolaunch is not built into this daemon yet".into())
    }
    fn shell_mode(&mut self, _: ShellModeRequest, _: Millis) -> Result<Vec<DaemonMessage>, String> {
        Err("shell mode is not built into this daemon yet".into())
    }
    fn tick(&mut self, _: Millis) -> Vec<DaemonMessage> {
        Vec::new()
    }
    fn autolaunch_status(&self) -> AutolaunchStatus {
        AutolaunchStatus { enabled: false, method: AutolaunchMethod::None, auto_sign_in: None }
    }
    fn shell_mode_status(&self) -> ShellModeStatus {
        ShellModeStatus::Off
    }
}

/// Sends a remote, keyboard or gamepad action into the run loop (the input
/// layer's seam). It travels as a control-pipe `inject`, whose answer is dropped.
pub fn send_action(incoming: &Sender<Incoming>, action: Action) -> bool {
    let (reply, _) = channel();
    incoming.send(Incoming::Ctl { request: CtlRequest::Inject { action }, reply }).is_ok()
}

/// The launcher UI process the daemon started.
#[derive(Clone, Copy, Debug)]
struct UiRun {
    pid: u32,
    started_at: Millis,
}

pub struct Daemon<D: Desktop> {
    desk: D,
    opts: Options,
    session: Session,
    watchdog: Watchdog,
    takeover: Takeover,
    handler: Box<dyn SessionHandler>,
    outbox: UiOutbox,
    config: Config,
    apps: BTreeMap<String, AppEntry>,
    ui: Option<UiRun>,
    /// A UI start waiting for its backoff: (when, safe theme).
    ui_pending: Option<(Millis, bool)>,
    ui_window: Option<WindowId>,
    safe_theme: bool,
    last_heartbeat: Option<Millis>,
    /// Foreign copies of the UI program and when they were first seen.
    foreign_ui: BTreeMap<u32, Millis>,
    /// Apps whose exit has been passed on, so it is passed on once.
    exit_reported: BTreeSet<String>,
    /// The launch that failed before its process started, with the message
    /// already sent (so the state machine's generic message is not sent too).
    quiet_failure: Option<String>,
    exit_requested: bool,
    log: VecDeque<String>,
}

fn phase_of(state: &State) -> Phase {
    match state {
        State::Booting { .. } => Phase::Starting,
        State::Home => Phase::Home,
        State::Launching { .. } | State::Returning { .. } => Phase::Busy,
        State::App { .. } => Phase::App,
    }
}

fn apps_of(state: &State) -> Vec<String> {
    match state {
        State::Launching { app, .. } => vec![app.clone()],
        State::App { apps } | State::Returning { apps, .. } => apps.clone(),
        State::Booting { .. } | State::Home => Vec::new(),
    }
}

impl<D: Desktop> Daemon<D> {
    /// Starts the session: loads the config folder and starts the UI.
    pub fn new(desk: D, opts: Options, outbox: UiOutbox, handler: Box<dyn SessionHandler>, now: Millis) -> Daemon<D> {
        let (session, effects) = Session::start(now);
        let mut d = Daemon {
            desk,
            opts,
            session,
            watchdog: Watchdog::default(),
            takeover: Takeover::new(),
            handler,
            outbox,
            config: Config::default(),
            apps: BTreeMap::new(),
            ui: None,
            ui_pending: None,
            ui_window: None,
            safe_theme: false,
            last_heartbeat: None,
            foreign_ui: BTreeMap::new(),
            exit_reported: BTreeSet::new(),
            quiet_failure: None,
            exit_requested: false,
            log: VecDeque::new(),
        };
        d.reload();
        d.apply(effects, now);
        d
    }

    pub fn desktop(&self) -> &D {
        &self.desk
    }

    pub fn desktop_mut(&mut self) -> &mut D {
        &mut self.desk
    }

    pub fn state(&self) -> &State {
        self.session.state()
    }

    pub fn takeover(&self) -> &Takeover {
        &self.takeover
    }

    /// The most recent log lines, oldest first.
    pub fn log_lines(&self) -> impl Iterator<Item = &str> {
        self.log.iter().map(String::as_str)
    }

    /// True after `exitToDesktop`: the loop ends and the desktop comes back.
    pub fn exit_requested(&self) -> bool {
        self.exit_requested
    }

    fn log(&mut self, line: impl Into<String>) {
        let line = line.into();
        if self.opts.echo_log {
            eprintln!("launcherd: {line}");
        }
        if self.log.len() == LOG_LINES {
            self.log.pop_front();
        }
        self.log.push_back(line);
    }

    fn send(&mut self, message: DaemonMessage) {
        // No UI connected is normal (starting, restarting); the state is sent
        // again when it connects.
        let _ = self.outbox.send(message);
    }

    /// Re-reads `config.json` and the app files. Broken files are logged, never fatal.
    pub fn reload(&mut self) {
        match self.opts.paths.load_config() {
            Ok(c) => self.config = c,
            Err(e) => self.log(format!("config.json could not be read, using defaults: {e}")),
        }
        match self.opts.paths.load_apps() {
            Ok((apps, broken)) => {
                self.apps = apps.into_iter().map(|a| (a.id.clone(), a)).collect();
                for b in broken {
                    self.log(format!("app file skipped: {b}"));
                }
            }
            Err(e) => self.log(format!("the apps folder could not be read: {e}")),
        }
    }

    fn feed(&mut self, event: Event, now: Millis) {
        let effects = self.session.handle(event, now);
        self.apply(effects, now);
    }

    fn apply(&mut self, effects: Vec<Effect>, now: Millis) {
        let mut spawn_failures = Vec::new();
        for effect in effects {
            match effect {
                Effect::RestartUi { after_ms, safe_theme } => self.schedule_ui(now, after_ms, safe_theme),
                Effect::ThemeReset => {
                    self.log("the launcher screen failed three times in a row; starting it with the safe theme");
                    self.send(DaemonMessage::ThemeReset {
                        reason: "The launcher had trouble starting, so it is using the plain theme.".into(),
                    });
                }
                Effect::Spawn(app) => {
                    if let Err(message) = self.spawn_app(&app, now) {
                        spawn_failures.push((app, message));
                    }
                }
                Effect::HideUi => {
                    if let Some(id) = self.ui_window {
                        self.desk.set_visible(id, false);
                    }
                }
                Effect::ShowUi => {
                    if let Some(id) = self.ui_window {
                        self.desk.set_visible(id, true);
                    }
                }
                Effect::RaiseUi => self.raise_ui(),
                Effect::RequestClose(apps) => self.request_close(&apps),
                Effect::KillTree(apps) => {
                    for app in &apps {
                        self.log(format!("{app}: did not close in time; ending all its processes"));
                        self.desk.kill_tree(app);
                    }
                }
                Effect::Notify(state) => {
                    if state == SessionState::Home {
                        self.takeover.home(&mut self.desk);
                        self.exit_reported.clear();
                        // The UI was hidden and silent (plan §6.4 rule 7): its
                        // heartbeat clock starts again now that it is shown.
                        if self.last_heartbeat.is_some() {
                            self.last_heartbeat = Some(now);
                        }
                    }
                    self.send(DaemonMessage::State { state });
                }
                Effect::LaunchFailed { app, message } => {
                    if self.quiet_failure.as_deref() == Some(app.as_str()) {
                        self.quiet_failure = None;
                    } else {
                        self.log(format!("{app}: {message}"));
                        self.send(DaemonMessage::LaunchFailed { app_id: app, message });
                    }
                }
            }
        }
        for (app, message) in spawn_failures {
            self.log(format!("{app}: could not start: {message}"));
            self.send(DaemonMessage::LaunchFailed { app_id: app.clone(), message });
            self.quiet_failure = Some(app);
            self.feed(Event::AppsGone, now);
            self.quiet_failure = None;
        }
    }

    // ----- the UI -------------------------------------------------------------

    fn schedule_ui(&mut self, now: Millis, after_ms: Millis, safe_theme: bool) {
        if self.ui.take().is_some() {
            self.desk.kill_tree(UI_KEY);
        }
        self.ui_window = None;
        self.last_heartbeat = None;
        self.watchdog.ui_restart_scheduled(now + after_ms + UI_START_ALLOWANCE);
        self.ui_pending = Some((now + after_ms, safe_theme));
        if after_ms == 0 {
            self.start_ui_if_due(now);
        }
    }

    fn start_ui_if_due(&mut self, now: Millis) {
        let Some((at, safe_theme)) = self.ui_pending else { return };
        if now < at {
            return;
        }
        self.ui_pending = None;
        let mut args = self.opts.ui.args.clone();
        if safe_theme {
            args.push(SAFE_THEME_FLAG.into());
        }
        let program = self.opts.ui.program.clone();
        match self.desk.spawn(UI_KEY, &program, &args, None) {
            Ok(pid) => {
                self.safe_theme = safe_theme;
                self.ui = Some(UiRun { pid, started_at: now });
            }
            Err(e) => self.log(format!("could not start the launcher screen ({}): {e}", program.display())),
        }
    }

    fn ui_process_name(&self) -> String {
        self.opts.ui.program.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
    }

    /// Plan §4.3 ladder for the UI: show and raise it; if something else holds
    /// the front, minimize that and raise again. Closing the intruder is the
    /// watchdog's last step (rule 2, after three attempts).
    fn raise_ui(&mut self) {
        let Some(ui) = self.ui_window else { return };
        self.desk.set_visible(ui, true);
        if self.desk.raise(ui) {
            return;
        }
        let windows = self.desk.windows();
        let front = self.desk.foreground().and_then(|f| windows.into_iter().find(|w| w.id == f));
        if let Some(w) = front
            && w.id != ui
            && !DEFAULT_EXCEPTIONS.contains(&w.process.as_str())
        {
            self.desk.minimize(w.id);
            if self.desk.raise(ui) {
                return;
            }
        }
        self.log("could not bring the home screen to the front yet; trying again");
    }

    // ----- apps ---------------------------------------------------------------

    /// The browser for a website tile. A missing choice is never a failure:
    /// the first installed of Edge, Brave, Chrome, Firefox stands in.
    fn pick_browser(&mut self, choice: BrowserChoice) -> Result<(BrowserKind, PathBuf), String> {
        let wanted = match choice {
            BrowserChoice::Auto => self.config.default_browser,
            BrowserChoice::Edge => Some(BrowserKind::Edge),
            BrowserChoice::Chrome => Some(BrowserKind::Chrome),
            BrowserChoice::Brave => Some(BrowserKind::Brave),
            BrowserChoice::Firefox => Some(BrowserKind::Firefox),
        };
        if let Some(kind) = wanted {
            if let Some(path) = self.opts.browsers.get(&kind) {
                return Ok((kind, path.clone()));
            }
            self.log(format!("{kind:?} is not installed; using another browser"));
        }
        for kind in [BrowserKind::Edge, BrowserKind::Brave, BrowserKind::Chrome, BrowserKind::Firefox] {
            if let Some(path) = self.opts.browsers.get(&kind) {
                return Ok((kind, path.clone()));
            }
        }
        let line = missing_line("a web browser (Edge, Brave or Chrome)", "install Brave or Chrome, then try again");
        if self.opts.echo_log {
            println!("{line}");
        }
        Err("No web browser is installed. Ask your helper to install one.".into())
    }

    /// The program and arguments for an app (plan §3.6 step 1).
    fn command_for(&mut self, app: &AppEntry) -> Result<(PathBuf, Vec<String>, Option<PathBuf>), String> {
        match &app.launch {
            Launch::Website { url, browser, window_mode, user_agent, profile, installed_app_id } => {
                let (kind, exe) = self.pick_browser(*browser)?;
                let monitor = self.desk.tv_monitor();
                let screen = (monitor.width.max(640) as u32, monitor.height.max(480) as u32);
                let launch = WebLaunch {
                    app_id: &app.id,
                    url,
                    window_mode: *window_mode,
                    fullscreen: app.fullscreen,
                    user_agent,
                    profile,
                    installed_app_id: installed_app_id.as_deref(),
                    profiles_root: &self.opts.profiles_root,
                    screen,
                };
                Ok((exe, backend(kind).args(&launch), None))
            }
            Launch::Program { command, args, working_dir } => {
                let program = PathBuf::from(command);
                if program.is_absolute() && !program.exists() {
                    return Err(format!("The program was not found: {command}"));
                }
                Ok((program, args.clone(), working_dir.as_ref().map(PathBuf::from)))
            }
            Launch::Shortcut { path } => {
                let program = PathBuf::from(path);
                if !program.exists() {
                    return Err(format!("The shortcut was not found: {path}"));
                }
                Ok((program, Vec::new(), None))
            }
            Launch::StoreApp { app_user_model_id } => {
                Ok((PathBuf::from(format!("{STORE_APP_PREFIX}{app_user_model_id}")), Vec::new(), None))
            }
        }
    }

    fn spawn_app(&mut self, id: &str, now: Millis) -> Result<(), String> {
        let app = self.apps.get(id).cloned().ok_or_else(|| format!("There is no app called {id}."))?;
        let (program, args, dir) = self.command_for(&app)?;
        let before = self.desk.windows();
        self.exit_reported.remove(id);
        self.desk.spawn(id, &program, &args, dir.as_deref()).map_err(|e| format!("The app could not start: {e}"))?;
        self.takeover.start(id, app.fullscreen, AppKind::of(&app.launch), &before, now);
        self.log(format!("{id}: started {}", program.display()));
        Ok(())
    }

    /// The app's windows: those of its tree, and its main window when that
    /// belongs to a process outside the tree (shortcuts, Store apps).
    fn app_windows(&self, app: &str) -> Vec<WindowId> {
        let tree = self.desk.pids(app);
        let mut ids: Vec<WindowId> =
            self.desk.windows().into_iter().filter(|w| tree.contains(&w.pid)).map(|w| w.id).collect();
        if let Some((a, id)) = self.takeover.target()
            && a == app
            && !ids.contains(&id)
            && self.window_alive(id)
        {
            ids.push(id);
        }
        ids
    }

    fn window_alive(&self, id: WindowId) -> bool {
        self.desk.window_rect(id).is_some()
    }

    fn request_close(&mut self, apps: &[String]) {
        for app in apps {
            for id in self.app_windows(app) {
                self.desk.close(id);
            }
        }
    }

    /// True while anything of the app is left: a process in its tree, its
    /// main window, or (while launching a shortcut or Store app that hands over
    /// to another process) the chance of a window still to come.
    fn app_alive(&self, app: &str) -> bool {
        if !self.desk.pids(app).is_empty() {
            return true;
        }
        if let Some((a, id)) = self.takeover.target()
            && a == app
            && self.window_alive(id)
        {
            return true;
        }
        let outside = self.apps.get(app).is_some_and(|e| AppKind::of(&e.launch) == AppKind::OutsideTree);
        outside && matches!(self.session.state(), State::Launching { .. })
    }

    // ----- requests -------------------------------------------------------------

    /// Starts an app as if its tile was chosen.
    pub fn launch(&mut self, app_id: &str, now: Millis) -> Result<(), String> {
        if !self.apps.contains_key(app_id) {
            return Err(format!("There is no app called {app_id}."));
        }
        if *self.session.state() != State::Home {
            return Err("Another app is still open or starting.".into());
        }
        self.feed(Event::LaunchRequested(app_id.into()), now);
        Ok(())
    }

    /// One action from the remote, the keyboard or the gamepad (the input seam).
    /// Home always goes to the state machine; at home the UI gets every action.
    pub fn input(&mut self, action: Action, now: Millis) {
        let at_home = *self.session.state() == State::Home;
        if at_home {
            self.send(DaemonMessage::Input { action });
        }
        if action == Action::Home {
            self.feed(Event::HomePressed, now);
        }
    }

    pub fn status(&self) -> DaemonStatus {
        let windows = self.desk.windows();
        let foreground = self
            .desk
            .foreground()
            .and_then(|f| windows.iter().find(|w| w.id == f))
            .map(|w| format!("{} \"{}\"", w.process, w.title));
        DaemonStatus {
            state: self.session.public_state(),
            foreground,
            running: self.desk.running().into_iter().filter(|a| a != UI_KEY).collect(),
            ui_failures: self.session.ui_failures(),
            safe_theme: self.safe_theme,
            autolaunch: self.handler.autolaunch_status(),
            shell_mode: self.handler.shell_mode_status(),
        }
    }

    /// One message from the pipe servers.
    pub fn handle(&mut self, incoming: Incoming, now: Millis) {
        match incoming {
            Incoming::UiConnected => {
                let state = self.session.public_state();
                self.send(DaemonMessage::State { state });
            }
            Incoming::UiDisconnected => self.log("the launcher screen disconnected"),
            Incoming::Ui(message) => self.handle_ui(message, now),
            Incoming::Ctl { request, reply } => {
                let response = self.handle_ctl(request, now);
                let _ = reply.send(response);
            }
        }
    }

    fn handle_ui(&mut self, message: UiMessage, now: Millis) {
        match message {
            UiMessage::Ready { protocol, shell } => {
                if protocol != PROTOCOL_VERSION {
                    self.log(format!(
                        "the launcher screen speaks protocol {protocol}, this daemon {PROTOCOL_VERSION}; reinstall the launcher"
                    ));
                    return;
                }
                self.log(format!("the launcher screen is ready ({shell})"));
                self.last_heartbeat = Some(now);
                self.feed(Event::UiReady, now);
                let running = self.status().running;
                self.send(DaemonMessage::Running { app_ids: running });
            }
            UiMessage::Heartbeat { .. } => self.last_heartbeat = Some(now),
            UiMessage::Launch { app_id } => {
                if let Err(message) = self.launch(&app_id, now) {
                    self.send(DaemonMessage::LaunchFailed { app_id, message });
                }
            }
            UiMessage::Home => self.feed(Event::HomePressed, now),
            UiMessage::Running => {
                let running = self.status().running;
                self.send(DaemonMessage::Running { app_ids: running });
            }
            UiMessage::Theme(request) => self.theme(request),
            UiMessage::SaveApp { app } => match self.opts.paths.save_app(&app) {
                Ok(()) => self.config_changed(ConfigFile::Apps),
                Err(e) => self.log(format!("app {} not saved: {e}", app.id)),
            },
            UiMessage::DeleteApp { app_id } => match remove_app_files(&self.opts.paths, &app_id) {
                Ok(()) => self.config_changed(ConfigFile::Apps),
                Err(e) => self.log(format!("app {app_id} not removed: {e}")),
            },
            UiMessage::SaveRows { rows } => match save_rows(&self.opts.paths, &rows) {
                Ok(()) => self.config_changed(ConfigFile::Rows),
                Err(e) => self.log(format!("rows not saved: {e}")),
            },
            UiMessage::Autolaunch(request) => {
                let result = self.handler.autolaunch(request, now);
                self.forward(result);
            }
            UiMessage::ShellMode(request) => {
                let result = self.handler.shell_mode(request, now);
                self.forward(result);
            }
            UiMessage::Eject { drive } => self.log(format!("eject {drive}: USB drives are not built yet")),
            UiMessage::Update => self.log("updates are not built yet (Phase 2)"),
            UiMessage::ExitToDesktop => {
                self.log("leaving TV mode for this session");
                self.exit_requested = true;
            }
        }
    }

    fn forward(&mut self, result: Result<Vec<DaemonMessage>, String>) {
        match result {
            Ok(messages) => messages.into_iter().for_each(|m| self.send(m)),
            Err(e) => self.log(e),
        }
    }

    fn theme(&mut self, request: ThemeRequest) {
        match request {
            ThemeRequest::Set { skin } => self.config.active_skin = skin,
            ThemeRequest::Lite { on } => self.config.lite = on,
            ThemeRequest::Reset => self.config.active_skin = "default".into(),
        }
        match self.opts.paths.save_config(&self.config) {
            Ok(()) => self.config_changed(ConfigFile::Config),
            Err(e) => self.log(format!("config.json not saved: {e}")),
        }
    }

    fn config_changed(&mut self, what: ConfigFile) {
        self.reload();
        self.send(DaemonMessage::ConfigChanged { what });
    }

    fn handle_ctl(&mut self, request: CtlRequest, now: Millis) -> CtlResponse {
        let ok = |message: Option<String>| CtlResponse { ok: true, message, status: None };
        let fail = |message: String| CtlResponse { ok: false, message: Some(message), status: None };
        match request {
            CtlRequest::Status => CtlResponse { ok: true, message: None, status: Some(self.status()) },
            CtlRequest::Inject { action } => {
                self.input(action, now);
                ok(None)
            }
            CtlRequest::Launch { app_id } => match self.launch(&app_id, now) {
                Ok(()) => ok(Some(format!("starting {app_id}"))),
                Err(e) => fail(e),
            },
            CtlRequest::Reload { what } => {
                self.config_changed(what);
                ok(None)
            }
            CtlRequest::Autolaunch(request) => self.ctl_session(|h| h.autolaunch(request, now)),
            CtlRequest::ShellMode(request) => self.ctl_session(|h| h.shell_mode(request, now)),
        }
    }

    fn ctl_session(
        &mut self,
        call: impl FnOnce(&mut dyn SessionHandler) -> Result<Vec<DaemonMessage>, String>,
    ) -> CtlResponse {
        match call(self.handler.as_mut()) {
            Ok(messages) => {
                let text = messages.iter().map(|m| serde_json::to_string(m).unwrap_or_default()).collect::<Vec<_>>();
                messages.into_iter().for_each(|m| self.send(m));
                CtlResponse { ok: true, message: Some(text.join("\n")), status: None }
            }
            Err(e) => CtlResponse { ok: false, message: Some(e), status: None },
        }
    }

    // ----- the 500 ms step ------------------------------------------------------

    /// One pass of the loop: snapshot, exits, timeouts, watchdog, fullscreen.
    pub fn tick(&mut self, now: Millis) {
        self.start_ui_if_due(now);
        for message in self.handler.tick(now) {
            self.send(message);
        }
        let windows = self.desk.windows();
        let foreground = self.desk.foreground();

        // The UI: our process if it still runs, plus any other copy of it.
        let ui_tree = self.desk.pids(UI_KEY);
        if let Some(run) = self.ui
            && !ui_tree.contains(&run.pid)
        {
            self.log("the launcher screen has ended");
            self.ui = None;
            self.ui_window = None;
        }
        let ui_name = self.ui_process_name();
        let mut ui_processes: Vec<UiProcess> =
            self.ui.iter().map(|r| UiProcess { pid: r.pid, started_at: r.started_at }).collect();
        let mut seen_foreign = BTreeSet::new();
        for w in &windows {
            if w.process == ui_name && !ui_tree.contains(&w.pid) && seen_foreign.insert(w.pid) {
                let first = *self.foreign_ui.entry(w.pid).or_insert(now);
                // Always newer than ours, so the watchdog ends the copy.
                ui_processes.push(UiProcess { pid: w.pid, started_at: first.max(Millis::MAX / 2) });
            }
        }
        self.foreign_ui.retain(|pid, _| seen_foreign.contains(pid));
        if let Some(run) = self.ui
            && let Some(w) = windows.iter().find(|w| w.pid == run.pid)
        {
            self.ui_window = Some(w.id);
        }
        let ui_pids: BTreeSet<u32> = ui_processes.iter().map(|u| u.pid).collect();

        // Apps: exits and the end of the tree.
        let current = apps_of(self.session.state());
        if matches!(self.session.state(), State::Launching { .. } | State::App { .. }) {
            for app in &current {
                let window_left = self.takeover.target().is_some_and(|(a, id)| a == app && self.window_alive(id));
                if let Some(code) = self.desk.exit_code(app)
                    && !window_left
                    && self.exit_reported.insert(app.clone())
                {
                    self.log(format!("{app}: ended by itself (exit code {code})"));
                    self.send(DaemonMessage::AppExited { app_id: app.clone(), code: Some(code) });
                    self.feed(Event::AppExited(app.clone()), now);
                }
            }
        }
        let current = apps_of(self.session.state());
        if !current.is_empty() && !current.iter().any(|a| self.app_alive(a)) {
            self.feed(Event::AppsGone, now);
        } else if let State::Returning { since, .. } = self.session.state()
            && now.saturating_sub(*since) >= FORCE_HOME_AFTER
        {
            self.log("apps did not end in time; going home anyway (a window may be left behind)");
            self.feed(Event::AppsGone, now);
        }

        self.feed(Event::Tick, now);

        // The watchdog.
        let state = self.session.state().clone();
        let mut app_pids = BTreeSet::new();
        for app in apps_of(&state) {
            app_pids.extend(self.desk.pids(&app));
        }
        if let Some((_, id)) = self.takeover.target()
            && let Some(w) = windows.iter().find(|w| w.id == id)
        {
            app_pids.insert(w.pid);
        }
        let snapshot = Snapshot {
            now,
            ui_processes,
            windows: windows.clone(),
            foreground,
            app_pids,
            last_heartbeat: self.last_heartbeat,
        };
        let actions = self.watchdog.check(&snapshot, phase_of(&state));
        for action in actions {
            self.watchdog_action(action, &windows, now);
        }

        // Feature C.
        let state = self.session.state().clone();
        let tree = self.takeover.app().map(|a| self.desk.pids(a)).unwrap_or_default();
        let windows = self.desk.windows();
        let foreground = self.desk.foreground();
        let scene = Scene { now, windows: &windows, foreground, tree: &tree, ui_pids: &ui_pids };
        for event in self.takeover.tick(&mut self.desk, &scene, &state) {
            match event {
                fullscreen::Event::Found { app, .. } => self.feed(Event::AppWindowAppeared(app), now),
                fullscreen::Event::Log(line) => self.log(line),
            }
        }
    }

    fn watchdog_action(&mut self, action: WdAction, windows: &[watchdog::Window], now: Millis) {
        match action {
            WdAction::UiFailed(why) => {
                self.log(format!("restarting the launcher screen: {why}"));
                self.feed(Event::UiFailed, now);
            }
            WdAction::EndUi(pid) => {
                self.log(format!("a second copy of the launcher screen (process {pid}) is being closed"));
                for w in windows.iter().filter(|w| w.pid == pid) {
                    self.desk.close(w.id);
                }
            }
            WdAction::RaiseUi => self.raise_ui(),
            WdAction::Minimize(id) => self.desk.minimize(id),
            WdAction::Close(id) => self.desk.close(id),
            WdAction::Log(line) => self.log(line),
        }
    }

    /// Leaves TV mode: ends the apps and the UI and shows the taskbar.
    pub fn shutdown(&mut self) {
        for app in self.desk.running() {
            self.desk.kill_tree(&app);
        }
        self.takeover.home(&mut self.desk);
    }
}

// ----- registry helpers (also used by `launcherctl apps`) ---------------------

/// Removes an app's file and its place in `rows.json`.
pub fn remove_app_files(paths: &ConfigPaths, id: &str) -> Result<(), String> {
    let file = paths.app_file(id);
    if !file.exists() {
        return Err(format!("there is no app called {id}"));
    }
    std::fs::remove_file(&file).map_err(|e| e.to_string())?;
    if let Ok(Some(mut rows)) = launcher_core::config::read_json::<RowsFile>(&paths.rows_file()) {
        for row in &mut rows.rows {
            row.apps.retain(|a| a != id);
        }
        save_rows(paths, &rows)?;
    }
    Ok(())
}

pub fn save_rows(paths: &ConfigPaths, rows: &RowsFile) -> Result<(), String> {
    rows.validate().map_err(|p| p.join("; "))?;
    write_json(&paths.rows_file(), rows).map_err(|e| e.to_string())
}

// ----- the loop -------------------------------------------------------------------

/// Milliseconds since the loop started.
pub trait Clock {
    fn now(&self) -> Millis;
}

pub struct RealClock(Instant);

impl RealClock {
    pub fn new() -> RealClock {
        RealClock(Instant::now())
    }
}

impl Default for RealClock {
    fn default() -> Self {
        RealClock::new()
    }
}

impl Clock for RealClock {
    fn now(&self) -> Millis {
        self.0.elapsed().as_millis() as Millis
    }
}

/// Runs until every sender of `incoming` is gone or the UI asks to leave TV
/// mode. Ticks every [`watchdog::PERIOD`] and handles messages in between.
pub fn run_loop<D: Desktop>(daemon: &mut Daemon<D>, incoming: &Receiver<Incoming>, clock: &dyn Clock) {
    let mut next_tick = clock.now();
    loop {
        let now = clock.now();
        if now >= next_tick {
            daemon.tick(now);
            next_tick = now + watchdog::PERIOD;
        }
        if daemon.exit_requested() {
            break;
        }
        let wait = next_tick.saturating_sub(clock.now());
        match incoming.recv_timeout(Duration::from_millis(wait)) {
            Ok(message) => daemon.handle(message, clock.now()),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if daemon.exit_requested() {
            break;
        }
    }
    daemon.shutdown();
}

/// What the other Wave 2 parts plug into [`run_daemon_with`].
#[derive(Default)]
pub struct Hooks {
    /// App-shell agent: start the UI and control pipe servers. They send
    /// [`Incoming`] on the sender and write the receiver's messages to the UI.
    #[allow(clippy::type_complexity)]
    pub start_pipes: Option<Box<dyn FnOnce(Sender<Incoming>, Receiver<DaemonMessage>)>>,
    /// Autolaunch-and-shell agent: start the input readers; use [`send_action`].
    #[allow(clippy::type_complexity)]
    pub start_input: Option<Box<dyn FnOnce(Sender<Incoming>)>>,
    /// Autolaunch-and-shell agent: features B and D.
    pub session: Option<Box<dyn SessionHandler>>,
}

/// `MISSING: <what>  How to fix: <how>` (CLAUDE.md).
pub fn missing_line(what: &str, how: &str) -> String {
    format!("MISSING: {what}  How to fix: {how}")
}

/// Browsers in their usual install folders.
pub fn find_browsers() -> HashMap<BrowserKind, PathBuf> {
    let roots: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
        .iter()
        .filter_map(|v| std::env::var_os(v).map(PathBuf::from))
        .collect();
    let candidates: [(BrowserKind, &str); 4] = [
        (BrowserKind::Edge, r"Microsoft\Edge\Application\msedge.exe"),
        (BrowserKind::Brave, r"BraveSoftware\Brave-Browser\Application\brave.exe"),
        (BrowserKind::Chrome, r"Google\Chrome\Application\chrome.exe"),
        (BrowserKind::Firefox, r"Mozilla Firefox\firefox.exe"),
    ];
    let mut found = HashMap::new();
    for (kind, rel) in candidates {
        if let Some(path) = roots.iter().map(|r| r.join(rel)).find(|p| p.exists()) {
            found.insert(kind, path);
        }
    }
    found
}

/// Options from the environment, with a `MISSING:` line for each gap.
pub fn options_from_env() -> Result<(Options, Vec<String>), String> {
    let mut missing = Vec::new();
    let paths = ConfigPaths::from_env().ok_or_else(|| {
        missing_line(
            "the config folder (%APPDATA% is not set)",
            "set TV_LAUNCHER_CONFIG to a folder the TV account can write",
        )
    })?;
    let profiles_root = std::env::var_os("LOCALAPPDATA")
        .map(|d| Path::new(&d).join("tv-launcher").join("profiles"))
        .unwrap_or_else(|| paths.root.join("profiles"));
    let ui_program = std::env::var_os("TV_LAUNCHER_UI").map(PathBuf::from).unwrap_or_else(|| {
        std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join(UI_EXE))).unwrap_or_else(|| UI_EXE.into())
    });
    if !ui_program.exists() {
        missing.push(missing_line(
            &format!("the launcher screen ({})", ui_program.display()),
            "reinstall the launcher, or set TV_LAUNCHER_UI to the launcher's .exe",
        ));
    }
    let browsers = find_browsers();
    if browsers.is_empty() {
        missing.push(missing_line(
            "a web browser (Edge, Brave or Chrome)",
            "install Brave or Chrome; website tiles need one",
        ));
    }
    let opts = Options {
        paths,
        profiles_root,
        ui: UiCommand { program: ui_program, args: Vec::new() },
        browsers,
        echo_log: true,
    };
    Ok((opts, missing))
}

pub const USAGE: &str = "Usage: launcherd [--check]\n\n  (no options)  run the TV launcher session\n  --check       print what is missing and exit";

/// Runs the daemon until the session ends. Returns the process exit code.
pub fn run_daemon(args: Vec<String>) -> i32 {
    run_daemon_with(args, Hooks::default())
}

/// [`run_daemon`] with the other parts plugged in (see [`Hooks`]).
pub fn run_daemon_with(args: Vec<String>, hooks: Hooks) -> i32 {
    let check_only = match args.first().map(String::as_str) {
        None => false,
        Some("--check") => true,
        Some("--help" | "-h") => {
            println!("{USAGE}");
            return 0;
        }
        Some(other) => {
            eprintln!("launcherd: unknown option {other}\n\n{USAGE}");
            return 2;
        }
    };
    let (opts, missing) = match options_from_env() {
        Ok(x) => x,
        Err(line) => {
            println!("{line}");
            return 1;
        }
    };
    for line in &missing {
        println!("{line}");
    }
    if check_only {
        return i32::from(!missing.is_empty());
    }
    platform_main(opts, hooks)
}

#[cfg(windows)]
fn platform_main(opts: Options, hooks: Hooks) -> i32 {
    use crate::platform::windows::{fullscreen::WinFullscreen, processes::WinProcesses, window_list::WinWindows};
    let windows = WinWindows::new();
    let desk = WinDesktop { windows, fullscreen: WinFullscreen::new(), processes: WinProcesses::new() };
    run_with_desktop(desk, opts, hooks)
}

#[cfg(not(windows))]
fn platform_main(_opts: Options, _hooks: Hooks) -> i32 {
    eprintln!("launcherd runs on Windows only for now (CLAUDE.md: Linux comes later).");
    1
}

/// Sets up the channels, starts the hooks and runs the loop on `desk`.
pub fn run_with_desktop<D: Desktop>(desk: D, opts: Options, hooks: Hooks) -> i32 {
    let (incoming_tx, incoming_rx) = channel();
    let (outbox, outbox_rx) = channel();
    if let Some(start) = hooks.start_pipes {
        start(incoming_tx.clone(), outbox_rx);
    } else {
        eprintln!("launcherd: no pipe servers in this build; the launcher screen cannot talk to the daemon yet");
    }
    if let Some(start) = hooks.start_input {
        start(incoming_tx.clone());
    }
    let handler = hooks.session.unwrap_or_else(|| Box::new(NoSession));
    let clock = RealClock::new();
    let mut daemon = Daemon::new(desk, opts, outbox, handler, clock.now());
    // `incoming_tx` stays alive here, so the loop ends only on `exitToDesktop`.
    run_loop(&mut daemon, &incoming_rx, &clock);
    drop(incoming_tx);
    0
}

/// The three Windows platform parts as one `Desktop`.
#[cfg(windows)]
pub struct WinDesktop {
    pub windows: crate::platform::windows::window_list::WinWindows,
    pub fullscreen: crate::platform::windows::fullscreen::WinFullscreen,
    pub processes: crate::platform::windows::processes::WinProcesses,
}

#[cfg(windows)]
impl WindowSystem for WinDesktop {
    fn windows(&self) -> Vec<watchdog::Window> {
        self.windows.windows()
    }
    fn foreground(&self) -> Option<WindowId> {
        self.windows.foreground()
    }
    fn raise(&mut self, id: WindowId) -> bool {
        self.windows.raise(id)
    }
    fn minimize(&mut self, id: WindowId) {
        self.windows.minimize(id)
    }
    fn close(&mut self, id: WindowId) {
        self.windows.close(id)
    }
    fn set_visible(&mut self, id: WindowId, visible: bool) {
        self.windows.set_visible(id, visible)
    }
}

#[cfg(windows)]
impl FullscreenControl for WinDesktop {
    fn tv_monitor(&self) -> crate::platform::Rect {
        self.fullscreen.tv_monitor()
    }
    fn window_rect(&self, id: WindowId) -> Option<crate::platform::Rect> {
        self.fullscreen.window_rect(id)
    }
    fn is_fullscreen(&self, id: WindowId) -> bool {
        self.fullscreen.is_fullscreen(id)
    }
    fn make_borderless_fullscreen(&mut self, id: WindowId, monitor: crate::platform::Rect) -> Result<(), String> {
        self.fullscreen.make_borderless_fullscreen(id, monitor)
    }
    fn maximise(&mut self, id: WindowId) -> Result<(), String> {
        self.fullscreen.maximise(id)
    }
    fn send_f11(&mut self, id: WindowId) -> Result<(), String> {
        // F11 goes to the foreground window: bring it there first.
        self.windows.raise(id);
        self.fullscreen.send_f11(id)
    }
    fn set_taskbar_hidden(&mut self, hidden: bool) {
        self.fullscreen.set_taskbar_hidden(hidden)
    }
}

#[cfg(windows)]
impl AppProcesses for WinDesktop {
    fn spawn(&mut self, app: &str, program: &Path, args: &[String], working_dir: Option<&Path>) -> Result<u32, String> {
        self.processes.spawn(app, program, args, working_dir)
    }
    fn pids(&self, app: &str) -> BTreeSet<u32> {
        self.processes.pids(app)
    }
    fn exit_code(&self, app: &str) -> Option<i32> {
        self.processes.exit_code(app)
    }
    fn kill_tree(&mut self, app: &str) {
        self.processes.kill_tree(app)
    }
    fn running(&self) -> Vec<String> {
        self.processes.running()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_line_format() {
        assert_eq!(missing_line("a", "b"), "MISSING: a  How to fix: b");
    }

    #[test]
    fn send_action_wraps_an_inject() {
        let (tx, rx) = channel();
        assert!(send_action(&tx, Action::Down));
        match rx.recv().unwrap() {
            Incoming::Ctl { request: CtlRequest::Inject { action: Action::Down }, .. } => {}
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn phases_follow_the_state() {
        assert_eq!(phase_of(&State::Home), Phase::Home);
        assert_eq!(phase_of(&State::Booting { since: 0 }), Phase::Starting);
        assert_eq!(phase_of(&State::Launching { app: "a".into(), since: 0 }), Phase::Busy);
        assert_eq!(phase_of(&State::Returning { apps: vec![], since: 0, killed: false }), Phase::Busy);
        assert_eq!(phase_of(&State::App { apps: vec![] }), Phase::App);
    }
}

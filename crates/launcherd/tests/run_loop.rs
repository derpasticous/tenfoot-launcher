//! The daemon's run loop on the fake desktop with a fake clock: the session
//! state machine, the watchdog, feature C and the IPC seam working together.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

use launcher_core::apps::{AppEntry, BrowserChoice, FullscreenMode, Launch, ProfileMode, UserAgent, WindowMode};
use launcher_core::browsers::BrowserKind;
use launcher_core::config::ConfigPaths;
use launcher_core::protocol::{
    Action, CtlRequest, CtlResponse, DaemonMessage, PROTOCOL_VERSION, SessionState, UiMessage,
};
use launcherd::ipc::Incoming;
use launcherd::platform::fake::windows::{Call, FakeDesktop};
use launcherd::platform::{AppProcesses, FullscreenControl, WindowSystem};
use launcherd::state::{CLOSE_GRACE, Millis, State};
use launcherd::supervisor::{
    Clock, Daemon, FORCE_HOME_AFTER, NoSession, Options, SAFE_THEME_FLAG, UI_KEY, UiCommand, run_loop,
};
use launcherd::watchdog::WindowId;

const UI_WIN: WindowId = 1;

struct Rig {
    d: Daemon<FakeDesktop>,
    out: Receiver<DaemonMessage>,
    now: Millis,
    root: PathBuf,
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn program(id: &str, mode: FullscreenMode) -> AppEntry {
    AppEntry {
        schema: 1,
        id: id.into(),
        name: id.into(),
        launch: Launch::Program { command: format!("{id}.exe"), args: vec![], working_dir: None },
        icon: Default::default(),
        tile: Default::default(),
        fullscreen: mode,
    }
}

fn website(id: &str, browser: BrowserChoice) -> AppEntry {
    AppEntry {
        launch: Launch::Website {
            url: "https://www.youtube.com/tv".into(),
            browser,
            window_mode: WindowMode::Fullscreen,
            user_agent: UserAgent::Television,
            profile: ProfileMode::Separate,
            installed_app_id: None,
        },
        ..program(id, FullscreenMode::Auto)
    }
}

impl Rig {
    fn new(name: &str, apps: &[AppEntry], browsers: &[(BrowserKind, &str)]) -> Rig {
        let root = std::env::temp_dir().join(format!("tvl-runloop-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = ConfigPaths::new(&root);
        for app in apps {
            paths.save_app(app).unwrap();
        }
        let opts = Options {
            paths,
            profiles_root: root.join("profiles"),
            ui: UiCommand { program: "tv-launcher.exe".into(), args: vec![] },
            browsers: browsers.iter().map(|(k, p)| (*k, PathBuf::from(p))).collect::<HashMap<_, _>>(),
            echo_log: false,
        };
        let (tx, out) = channel();
        let d = Daemon::new(FakeDesktop::new(), opts, tx, Box::new(NoSession), 0);
        let mut rig = Rig { d, out, now: 0, root };
        rig.ui_appears();
        rig.ui(UiMessage::Ready { protocol: PROTOCOL_VERSION, shell: "living-room".into() });
        // Past the UI's start allowance, so rules 1 and 6 are watching.
        rig.wait(4_000);
        rig.drain();
        rig
    }

    fn ui_pid(&self) -> u32 {
        *self.d.desktop().pids(UI_KEY).iter().next().expect("UI running")
    }

    /// The UI's process draws its window.
    fn ui_appears(&mut self) {
        let pid = self.ui_pid();
        let monitor = self.d.desktop().monitor;
        let desk = self.d.desktop_mut();
        desk.windows.retain(|w| w.window.id != UI_WIN);
        desk.open(UI_WIN, pid, "tv-launcher.exe").rect = monitor;
        self.tick();
    }

    fn ui(&mut self, m: UiMessage) {
        self.d.handle(Incoming::Ui(m), self.now);
    }

    fn ctl(&mut self, request: CtlRequest) -> CtlResponse {
        let (reply, rx) = channel();
        self.d.handle(Incoming::Ctl { request, reply }, self.now);
        rx.recv().unwrap()
    }

    fn tick(&mut self) {
        self.d.tick(self.now);
    }

    /// Advances `ms`, ticking every 500 ms, with a heartbeat every 2 s.
    fn wait(&mut self, ms: Millis) {
        let end = self.now + ms;
        while self.now < end {
            self.now += 500;
            if self.now.is_multiple_of(2_000) && *self.d.state() == State::Home {
                self.ui(UiMessage::Heartbeat { frame_ms: 16.0 });
            }
            self.tick();
        }
    }

    fn drain(&mut self) -> Vec<DaemonMessage> {
        self.out.try_iter().collect()
    }

    fn app_pid(&self, app: &str) -> u32 {
        self.d.desktop().spawned.iter().rev().find(|s| s.app == app).unwrap().pid
    }

    fn calls(&self) -> &[Call] {
        &self.d.desktop().calls
    }
}

fn states(messages: &[DaemonMessage]) -> Vec<SessionState> {
    messages
        .iter()
        .filter_map(|m| match m {
            DaemonMessage::State { state } => Some(state.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn boots_starts_the_ui_and_goes_home() {
    let mut r = Rig::new("boot", &[], &[]);
    assert_eq!(*r.d.state(), State::Home);
    assert_eq!(r.d.desktop().spawned[0].app, UI_KEY);
    assert!(r.calls().contains(&Call::Raise(UI_WIN)));
    // Quiet at home with heartbeats.
    r.wait(30_000);
    assert_eq!(*r.d.state(), State::Home);
    assert_eq!(r.d.desktop().spawned.len(), 1, "no restarts");
    let status = r.ctl(CtlRequest::Status).status.unwrap();
    assert_eq!(status.state, SessionState::Home);
    assert!(status.running.is_empty());
    assert!(!status.safe_theme);
    assert!(status.foreground.unwrap().contains("tv-launcher.exe"));
}

#[test]
fn launch_fullscreen_home_and_back() {
    let mut r = Rig::new("cycle", &[program("game", FullscreenMode::Auto)], &[]);
    r.ui(UiMessage::Launch { app_id: "game".into() });
    assert!(matches!(r.d.state(), State::Launching { .. }));
    let pid = r.app_pid("game");
    r.wait(1_000);
    r.d.desktop_mut().open_sized(50, pid, "game.exe", 1024, 768);
    r.wait(500);
    assert_eq!(*r.d.state(), State::App { apps: vec!["game".into()] });
    assert!(r.calls().contains(&Call::SetVisible(UI_WIN, false)), "UI hidden");
    assert!(r.calls().contains(&Call::Borderless(50)));
    assert!(r.calls().contains(&Call::Taskbar(true)));
    assert_eq!(r.d.desktop().foreground, Some(50));
    let m = r.drain();
    assert!(states(&m).contains(&SessionState::App { app_ids: vec!["game".into()] }), "{m:?}");

    // Home from the remote: graceful close, then the whole tree after 3 s.
    assert!(r.ctl(CtlRequest::Inject { action: Action::Home }).ok);
    assert!(matches!(r.d.state(), State::Returning { .. }));
    assert!(r.calls().contains(&Call::Close(50)));
    r.wait(CLOSE_GRACE + 500);
    assert!(r.calls().contains(&Call::Kill("game".into())));
    r.wait(500);
    assert_eq!(*r.d.state(), State::Home);
    assert!(r.calls().contains(&Call::SetVisible(UI_WIN, true)));
    assert!(r.calls().contains(&Call::Taskbar(false)));
    assert_eq!(r.d.desktop().foreground, Some(UI_WIN));
    assert_eq!(states(&r.drain()).last(), Some(&SessionState::Home));
}

#[test]
fn an_app_that_closes_itself_returns_home() {
    let mut r = Rig::new("selfexit", &[program("game", FullscreenMode::Auto)], &[]);
    r.ctl(CtlRequest::Launch { app_id: "game".into() });
    let pid = r.app_pid("game");
    r.d.desktop_mut().open_sized(50, pid, "game.exe", 1024, 768);
    r.wait(1_000);
    r.d.desktop_mut().end_tree("game", 0);
    r.wait(1_000);
    assert_eq!(*r.d.state(), State::Home);
    let m = r.drain();
    assert!(
        m.iter().any(|x| matches!(x, DaemonMessage::AppExited { app_id, code: Some(0) } if app_id == "game")),
        "{m:?}"
    );
}

#[test]
fn a_launcher_process_that_exits_after_starting_its_game_is_not_an_exit() {
    let mut r = Rig::new("handover", &[program("launcher", FullscreenMode::Auto)], &[]);
    r.ctl(CtlRequest::Launch { app_id: "launcher".into() });
    let pid = r.app_pid("launcher");
    r.d.desktop_mut().trees.get_mut("launcher").unwrap().insert(9_999);
    r.d.desktop_mut().open_sized(50, pid, "launcher.exe", 500, 300);
    r.wait(2_000);
    r.d.desktop_mut().open_sized(51, 9_999, "game.exe", 1280, 720);
    r.wait(500);
    r.d.desktop_mut().end_process("launcher", pid);
    r.wait(3_000);
    assert_eq!(*r.d.state(), State::App { apps: vec!["launcher".into()] });
    assert_eq!(r.d.takeover().target(), Some(("launcher", 51)));
    assert!(r.d.desktop().is_fullscreen(51));
}

#[test]
fn website_uses_the_browser_profile_and_falls_back_when_the_choice_is_missing() {
    let mut r =
        Rig::new("web", &[website("youtube", BrowserChoice::Edge)], &[(BrowserKind::Brave, r"C:\Brave\brave.exe")]);
    r.ctl(CtlRequest::Launch { app_id: "youtube".into() });
    let s = r.d.desktop().spawned.last().unwrap().clone();
    assert_eq!(s.program, PathBuf::from(r"C:\Brave\brave.exe"));
    assert!(s.args.iter().any(|a| a == "--app=https://www.youtube.com/tv"));
    assert!(s.args.iter().any(|a| a == "--start-fullscreen"));
    assert!(s.args.iter().any(|a| a.starts_with("--user-data-dir=") && a.ends_with("youtube-brave")));
    assert!(s.args.iter().any(|a| a == "--window-size=1920,1080"));
    assert!(r.d.log_lines().any(|l| l.contains("Edge is not installed")));
}

#[test]
fn no_browser_means_one_plain_launch_failed_and_home() {
    let mut r = Rig::new("nobrowser", &[website("youtube", BrowserChoice::Auto)], &[]);
    r.ui(UiMessage::Launch { app_id: "youtube".into() });
    assert_eq!(*r.d.state(), State::Home);
    let m = r.drain();
    let failures: Vec<_> = m.iter().filter(|x| matches!(x, DaemonMessage::LaunchFailed { .. })).collect();
    assert_eq!(failures.len(), 1, "{m:?}");
    assert!(matches!(failures[0], DaemonMessage::LaunchFailed { message, .. } if message.contains("browser")));
    assert_eq!(states(&m).last(), Some(&SessionState::Home));
}

#[test]
fn unknown_app_and_second_launch_are_refused() {
    let mut r = Rig::new("refuse", &[program("game", FullscreenMode::Auto)], &[]);
    assert!(!r.ctl(CtlRequest::Launch { app_id: "nope".into() }).ok);
    r.ui(UiMessage::Launch { app_id: "nope".into() });
    assert!(r.drain().iter().any(|x| matches!(x, DaemonMessage::LaunchFailed { .. })));
    assert!(r.ctl(CtlRequest::Launch { app_id: "game".into() }).ok);
    assert!(!r.ctl(CtlRequest::Launch { app_id: "game".into() }).ok);
}

#[test]
fn a_window_that_never_appears_times_out_and_goes_home() {
    let mut r = Rig::new("timeout", &[program("slow", FullscreenMode::Auto)], &[]);
    r.ctl(CtlRequest::Launch { app_id: "slow".into() });
    r.wait(21_000);
    assert!(r.calls().contains(&Call::Kill("slow".into())));
    assert_eq!(*r.d.state(), State::Home);
    assert!(r.drain().iter().any(|x| matches!(x, DaemonMessage::LaunchFailed { .. })));
}

#[test]
fn t23_splash_then_main_window_through_the_whole_daemon() {
    let mut r = Rig::new("t23", &[program("splashy", FullscreenMode::Auto)], &[]);
    r.ctl(CtlRequest::Launch { app_id: "splashy".into() });
    let pid = r.app_pid("splashy");
    r.wait(500);
    r.d.desktop_mut().open_sized(60, pid, "splashy.exe", 480, 270);
    r.wait(3_000);
    r.d.desktop_mut().open_behind(61, pid, "splashy.exe", 1280, 720);
    r.wait(500);
    r.d.desktop_mut().close(60);
    r.wait(1_000);
    assert_eq!(r.d.takeover().target(), Some(("splashy", 61)));
    assert!(r.d.desktop().is_fullscreen(61));
    assert_eq!(r.d.desktop().foreground, Some(61));
    assert!(r.now <= 15_000 + 1_000);
    // Home still closes it.
    r.ctl(CtlRequest::Inject { action: Action::Home });
    assert!(r.calls().contains(&Call::Close(61)));
    r.d.desktop_mut().end_tree("splashy", 0);
    r.wait(500);
    assert_eq!(*r.d.state(), State::Home);
}

#[test]
fn a_store_app_window_outside_the_tree_is_closed_and_home_is_forced_if_it_stays() {
    let store = AppEntry {
        launch: Launch::StoreApp { app_user_model_id: "Contoso.Tv_abc!App".into() },
        ..program("tvapp", FullscreenMode::Auto)
    };
    let mut r = Rig::new("store", &[store], &[]);
    r.ctl(CtlRequest::Launch { app_id: "tvapp".into() });
    assert!(r.d.desktop().spawned.last().unwrap().program.to_string_lossy().starts_with("shell:AppsFolder\\"));
    // The activated process ends at once; the frame window belongs to another process.
    r.d.desktop_mut().trees.remove("tvapp");
    r.d.desktop_mut().open_sized(70, 7_000, "applicationframehost.exe", 1200, 800);
    r.wait(500);
    assert!(matches!(r.d.state(), State::App { .. }), "{:?}", r.d.state());
    // A window that ignores WM_CLOSE: Home still ends in Home.
    r.ctl(CtlRequest::Inject { action: Action::Home });
    assert!(r.calls().contains(&Call::Close(70)));
    // The fake removes closed windows; put it back to model one that refused.
    r.d.desktop_mut().open_sized(70, 7_000, "applicationframehost.exe", 1200, 800);
    r.wait(FORCE_HOME_AFTER + 1_000);
    assert_eq!(*r.d.state(), State::Home);
    assert!(r.d.log_lines().any(|l| l.contains("going home anyway")));
}

#[test]
fn ui_crash_restarts_with_backoff_and_safe_theme_after_three() {
    let mut r = Rig::new("uicrash", &[], &[]);
    for round in 1..=3u32 {
        r.d.desktop_mut().end_tree(UI_KEY, 1);
        r.wait(500);
        let before = r.d.desktop().spawned.len();
        r.wait(1_000u64 << (round - 1));
        assert_eq!(r.d.desktop().spawned.len(), before + 1, "round {round}");
        let last = r.d.desktop().spawned.last().unwrap();
        assert_eq!(last.app, UI_KEY);
        assert_eq!(last.args.iter().any(|a| a == SAFE_THEME_FLAG), round == 3, "round {round}");
        r.ui_appears();
        r.ui(UiMessage::Ready { protocol: PROTOCOL_VERSION, shell: "living-room".into() });
        r.wait(4_000);
    }
    assert!(r.drain().iter().any(|m| matches!(m, DaemonMessage::ThemeReset { .. })));
    let status = r.ctl(CtlRequest::Status).status.unwrap();
    assert!(status.safe_theme);
    assert_eq!(status.ui_failures, 3);
    assert_eq!(*r.d.state(), State::Home);
}

#[test]
fn missing_heartbeat_restarts_the_ui() {
    let mut r = Rig::new("heartbeat", &[], &[]);
    let first = r.ui_pid();
    for _ in 0..16 {
        r.now += 500;
        r.tick();
    }
    assert!(r.d.log_lines().any(|l| l.contains("stopped responding")));
    r.wait(1_500);
    assert_ne!(r.ui_pid(), first);
}

#[test]
fn wrong_protocol_is_not_ready() {
    let mut r = Rig::new("protocol", &[], &[]);
    r.d.desktop_mut().end_tree(UI_KEY, 1);
    r.wait(2_000);
    r.ui_appears();
    r.ui(UiMessage::Ready { protocol: PROTOCOL_VERSION + 1, shell: "x".into() });
    assert!(matches!(r.d.state(), State::Booting { .. }));
}

#[test]
fn input_goes_to_the_ui_only_at_home() {
    let mut r = Rig::new("input", &[program("game", FullscreenMode::Off)], &[]);
    r.ctl(CtlRequest::Inject { action: Action::Down });
    assert!(r.drain().contains(&DaemonMessage::Input { action: Action::Down }));
    r.ctl(CtlRequest::Launch { app_id: "game".into() });
    let pid = r.app_pid("game");
    r.d.desktop_mut().open_sized(50, pid, "game.exe", 800, 600);
    r.wait(500);
    r.drain();
    r.ctl(CtlRequest::Inject { action: Action::Down });
    assert!(!r.drain().iter().any(|m| matches!(m, DaemonMessage::Input { .. })));
}

#[test]
fn intruder_at_home_is_raised_over_then_closed() {
    let mut r = Rig::new("intruder", &[], &[]);
    r.d.desktop_mut().open(90, 900, "updater.exe").refuses_raise = false;
    r.d.desktop_mut().window_mut(UI_WIN).unwrap().refuses_raise = true;
    r.wait(3_000);
    assert!(r.calls().contains(&Call::Minimize(90)), "the ladder minimizes the intruder");
}

#[test]
fn config_requests_are_written_by_the_daemon() {
    let mut r = Rig::new("config", &[program("game", FullscreenMode::Auto)], &[]);
    let mut app = program("game", FullscreenMode::Auto);
    app.fullscreen = FullscreenMode::SendF11;
    r.ui(UiMessage::SaveApp { app: Box::new(app) });
    let saved = launcher_core::config::read_json::<AppEntry>(&r.root.join("apps").join("game.json")).unwrap().unwrap();
    assert_eq!(saved.fullscreen, FullscreenMode::SendF11);
    r.ui(UiMessage::Theme(launcher_core::protocol::ThemeRequest::Lite { on: true }));
    let config = ConfigPaths::new(&r.root).load_config().unwrap();
    assert!(config.lite);
    r.ui(UiMessage::DeleteApp { app_id: "game".into() });
    assert!(!r.root.join("apps").join("game.json").exists());
    let m = r.drain();
    assert_eq!(m.iter().filter(|x| matches!(x, DaemonMessage::ConfigChanged { .. })).count(), 3);
    assert!(!r.ctl(CtlRequest::Launch { app_id: "game".into() }).ok, "reloaded after delete");
    assert!(!r.ctl(CtlRequest::Autolaunch(launcher_core::protocol::AutolaunchRequest::Status)).ok);
}

/// A clock that moves 100 ms each time it is read.
struct Stepping(std::cell::Cell<Millis>);

impl Clock for Stepping {
    fn now(&self) -> Millis {
        let t = self.0.get();
        self.0.set(t + 100);
        t
    }
}

#[test]
fn run_loop_handles_messages_and_ends_when_the_pipes_close() {
    let root = std::env::temp_dir().join(format!("tvl-runloop-loop-{}", std::process::id()));
    let opts = Options {
        paths: ConfigPaths::new(&root),
        profiles_root: root.join("profiles"),
        ui: UiCommand { program: "tv-launcher.exe".into(), args: vec![] },
        browsers: HashMap::new(),
        echo_log: false,
    };
    let (out_tx, out_rx) = channel();
    let mut d = Daemon::new(FakeDesktop::new(), opts, out_tx, Box::new(NoSession), 0);
    let (tx, rx) = channel();
    let (reply, replies) = channel();
    tx.send(Incoming::UiConnected).unwrap();
    tx.send(Incoming::Ui(UiMessage::Ready { protocol: PROTOCOL_VERSION, shell: "living-room".into() })).unwrap();
    tx.send(Incoming::Ctl { request: CtlRequest::Status, reply }).unwrap();
    drop(tx);
    run_loop(&mut d, &rx, &Stepping(std::cell::Cell::new(0)));
    assert_eq!(*d.state(), State::Home);
    assert!(replies.recv().unwrap().status.is_some());
    assert!(out_rx.try_iter().any(|m| m == DaemonMessage::State { state: SessionState::Home }));
    // The loop's end shows the taskbar and ends what it started.
    assert!(d.desktop().calls.contains(&Call::Kill(UI_KEY.into())));
    assert!(d.desktop().running().is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn exit_to_desktop_ends_the_loop() {
    let root = std::env::temp_dir().join(format!("tvl-runloop-exit-{}", std::process::id()));
    let opts = Options {
        paths: ConfigPaths::new(&root),
        profiles_root: root.join("profiles"),
        ui: UiCommand { program: "tv-launcher.exe".into(), args: vec![] },
        browsers: HashMap::new(),
        echo_log: false,
    };
    let (out_tx, _out_rx) = channel();
    let mut d = Daemon::new(FakeDesktop::new(), opts, out_tx, Box::new(NoSession), 0);
    let (tx, rx) = channel();
    tx.send(Incoming::Ui(UiMessage::ExitToDesktop)).unwrap();
    run_loop(&mut d, &rx, &Stepping(std::cell::Cell::new(0)));
    assert!(d.exit_requested());
    assert!(d.desktop().running().is_empty());
    drop(tx);
}

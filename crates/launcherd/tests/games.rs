//! The Games wall's side of the run loop, on a fake desktop with a made-up
//! Steam folder: the list, a game's start, Home, its end, and a start that was
//! called off.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use launcher_core::config::ConfigPaths;
use launcher_core::protocol::{
    DaemonMessage, GameTile, GamesReply, GamesRequest, PROTOCOL_VERSION, SessionState, StoreState, UiMessage,
};
use launcherd::ipc::Incoming;
use launcherd::platform::fake::windows::{Call, FakeDesktop};
use launcherd::state::{CLOSE_GRACE, Millis, State};
use launcherd::supervisor::{
    Daemon, GAME_GONE_AFTER, GAME_LAUNCH_LIMIT, GAME_WINDOWLESS_AFTER, NoSession, Options, Services, UiCommand,
};

const HALF: &str = "@game:steam:70";
const OTHER: &str = "@game:steam:400";

struct Rig {
    d: Daemon<FakeDesktop>,
    out: Receiver<DaemonMessage>,
    paths: ConfigPaths,
    steam: PathBuf,
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.paths.root);
    }
}

impl Rig {
    fn new(name: &str, has_steam: bool) -> Rig {
        let root = std::env::temp_dir().join(format!("tenfoot-games-loop-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let steam = root.join("Steam");
        for (key, title, played) in [("70", "Half of It", 9), ("400", "Another", 5)] {
            let file = steam.join(format!("steamapps/appmanifest_{key}.acf"));
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            let text = format!(
                "\"AppState\"\n{{\n\"appid\" \"{key}\"\n\"name\" \"{title}\"\n\"StateFlags\" \"4\"\n\"installdir\" \"{title}\"\n\"LastPlayed\" \"{played}\"\n}}"
            );
            std::fs::write(file, text).unwrap();
        }
        let cover = steam.join("appcache/librarycache/70/library_600x900.jpg");
        std::fs::create_dir_all(cover.parent().unwrap()).unwrap();
        let red = [200, 40, 40, 255].repeat(600 * 900);
        let picture = launcher_core::icons::RgbaImage::from_raw(600, 900, red).unwrap();
        picture.save(cover.with_extension("png")).unwrap();
        std::fs::rename(cover.with_extension("png"), &cover).unwrap();

        let paths = ConfigPaths::new(&root);
        let opts = Options {
            paths: paths.clone(),
            profiles_root: root.join("profiles"),
            ui: UiCommand { program: "tenfoot.exe".into(), args: vec![] },
            browsers: HashMap::new(),
            too_old: vec![],
            echo_log: false,
        };
        let (tx, out) = channel();
        let mut d = Daemon::new(FakeDesktop::new(), opts, tx, Box::new(NoSession), 0);
        let folder = steam.clone();
        d.set_services(Services { steam: Arc::new(move || has_steam.then(|| folder.clone())), ..Services::default() });
        let mut rig = Rig { d, out, paths, steam };
        rig.ui(UiMessage::Ready { protocol: PROTOCOL_VERSION, shell: "living-room".into() }, 0);
        assert_eq!(*rig.d.state(), State::Home);
        rig
    }

    fn ui(&mut self, message: UiMessage, now: Millis) -> Vec<DaemonMessage> {
        self.d.handle(Incoming::Ui(message), now);
        self.out.try_iter().collect()
    }

    fn tick(&mut self, now: Millis) -> Vec<DaemonMessage> {
        self.d.handle(Incoming::Ui(UiMessage::Heartbeat { frame_ms: 16.0 }), now);
        self.d.tick(now);
        self.out.try_iter().collect()
    }

    fn open(&mut self, id: &str, now: Millis) -> Vec<DaemonMessage> {
        self.ui(UiMessage::Games(GamesRequest::Open { id: id.into() }), now)
    }

    /// One more program from the game's folder; with a window when given one.
    fn game_runs(&mut self, id: &str, pid: u32, window: Option<u64>) {
        let desk = self.d.desktop_mut();
        desk.trees.entry(id.into()).or_default().insert(pid);
        if let Some(window) = window {
            desk.open(window as _, pid, "game.exe");
        }
    }

    fn in_game(&mut self, id: &str, pid: u32, window: u64, now: Millis) {
        self.open(id, now);
        self.game_runs(id, pid, Some(window));
        self.tick(now + 500);
        assert_eq!(*self.d.state(), State::App { apps: vec![id.into()] });
    }
}

fn lists(said: &[DaemonMessage]) -> Vec<(StoreState, Vec<GameTile>)> {
    let list = |m: &DaemonMessage| match m {
        DaemonMessage::Games { reply: GamesReply::List { stores, games } } => Some((stores[0].state, games.clone())),
        _ => None,
    };
    said.iter().filter_map(list).collect()
}

fn failed(said: &[DaemonMessage]) -> bool {
    said.iter().any(|m| matches!(m, DaemonMessage::LaunchFailed { .. }))
}

#[test]
fn the_wall_gets_every_game_then_its_covers() {
    let mut r = Rig::new("list", true);
    let said = lists(&r.ui(UiMessage::Games(GamesRequest::List), 0));
    assert_eq!(said.len(), 2, "the names at once, the covers when they are ready");
    let names: Vec<_> = said[0].1.iter().map(|g| g.name.as_str()).collect();
    assert_eq!((said[0].0, names), (StoreState::Ready, vec!["Half of It", "Another"]), "last played first");
    assert!(said[0].1.iter().all(|g| g.cover.is_none() && g.shown));
    let cover = PathBuf::from(said[1].1[0].cover.as_deref().expect("a cover"));
    assert_eq!(cover.parent(), Some(r.paths.games_cache_dir().as_path()));
    assert_eq!(said[1].1[1].cover, None);
    assert_eq!(lists(&r.ui(UiMessage::Games(GamesRequest::List), 0)).len(), 1, "they are kept");

    // A cover that is no picture is tried once for each look, and the list stands.
    std::fs::write(r.steam.join("appcache/librarycache/70/library_600x900.jpg"), "no").unwrap();
    let said = lists(&r.ui(UiMessage::Games(GamesRequest::List), 0));
    assert_eq!((said.len(), said[1].1[0].cover.clone()), (2, None));
}

#[test]
fn a_pc_without_steam_or_with_a_damaged_list_says_so() {
    let mut r = Rig::new("none", false);
    assert_eq!(lists(&r.ui(UiMessage::Games(GamesRequest::List), 0)), [(StoreState::NotInstalled, vec![])]);
    assert!(failed(&r.open(HALF, 0)));
    let mut r = Rig::new("damaged", true);
    std::fs::write(r.steam.join("steamapps/libraryfolders.vdf"), "\"libraryfolders\" {").unwrap();
    assert_eq!(lists(&r.ui(UiMessage::Games(GamesRequest::List), 0)), [(StoreState::Unreadable, vec![])]);
}

#[test]
fn a_hidden_game_stays_hidden() {
    let mut r = Rig::new("hide", true);
    let said = lists(&r.ui(UiMessage::Games(GamesRequest::Show { id: HALF.into(), on: false }), 0));
    assert_eq!(said[0].1.iter().map(|g| g.shown).collect::<Vec<_>>(), [false, true]);
    assert_eq!(r.paths.load_config().unwrap().hidden_games, [HALF.to_string()].into());
    let said = lists(&r.ui(UiMessage::Games(GamesRequest::Show { id: HALF.into(), on: true }), 0));
    assert!(said[0].1.iter().all(|g| g.shown));
    // Only a game's ID gets into the config.
    r.ui(UiMessage::Games(GamesRequest::Show { id: "netflix".into(), on: false }), 0);
    assert!(r.paths.load_config().unwrap().hidden_games.is_empty());
}

#[test]
fn a_game_starts_through_steam_and_home_keeps_it_open() {
    let mut r = Rig::new("play", true);
    let said = r.open(HALF, 1_000);
    let launching = DaemonMessage::State { state: SessionState::Launching { app_id: HALF.into() } };
    assert!(said.contains(&launching), "{said:?}");
    assert_eq!(r.d.desktop().spawned.last().unwrap().program, PathBuf::from("steam://rungameid/70"));
    // Slower than any app may be.
    r.tick(60_000);
    assert!(matches!(r.d.state(), State::Launching { .. }));
    r.game_runs(HALF, 900, Some(50));
    r.tick(60_500);
    assert_eq!(*r.d.state(), State::App { apps: vec![HALF.into()] });
    assert!(!r.d.desktop().calls.contains(&Call::Borderless(50)), "a game sizes its own window");

    r.ui(UiMessage::Home, 61_000);
    for now in [61_500, 62_000, 90_000] {
        r.tick(now);
    }
    assert_eq!(*r.d.state(), State::Home);
    assert!(r.d.desktop().calls.contains(&Call::Minimize(50)));
    assert!(!r.d.desktop().calls.contains(&Call::Kill(HALF.into())) && !r.d.desktop().calls.contains(&Call::Close(50)));

    // Its picture on the wall brings it back, without another start.
    let starts = r.d.desktop().spawned.len();
    r.open(HALF, 91_000);
    assert_eq!(*r.d.state(), State::App { apps: vec![HALF.into()] });
    assert_eq!(r.d.desktop().spawned.len(), starts);
    assert_eq!(r.paths.load_launches().unwrap().count(HALF), 0, "a game is not a tile: not counted");
}

#[test]
fn a_game_that_restarts_itself_has_not_ended() {
    let mut r = Rig::new("restart", true);
    r.in_game(HALF, 900, 50, 0);
    r.d.desktop_mut().end_process(HALF, 900);
    r.tick(1_000);
    r.tick(1_000 + GAME_GONE_AFTER - 500);
    assert!(matches!(r.d.state(), State::App { .. }), "its launcher closed; the game comes next");
    r.game_runs(HALF, 901, Some(51));
    r.tick(1_000 + GAME_GONE_AFTER);
    r.tick(1_000 + 3 * GAME_GONE_AFTER);
    assert!(matches!(r.d.state(), State::App { .. }));

    // Now it really ends.
    r.d.desktop_mut().end_process(HALF, 901);
    let start = 100_000;
    r.tick(start);
    let said = r.tick(start + GAME_GONE_AFTER);
    assert!(said.contains(&DaemonMessage::AppExited { app_id: HALF.into(), code: None }), "{said:?}");
    r.tick(start + GAME_GONE_AFTER + 500);
    assert_eq!(*r.d.state(), State::Home);
    r.tick(start + GAME_GONE_AFTER + 1_000);
    assert!(!r.d.desktop().trees.contains_key(HALF), "its folder is not looked at any more");
}

#[test]
fn what_a_game_leaves_behind_does_not_keep_the_screen() {
    let mut r = Rig::new("helper", true);
    r.in_game(HALF, 900, 50, 0);
    r.game_runs(HALF, 901, None);
    r.d.desktop_mut().end_process(HALF, 900);
    r.tick(1_000);
    r.tick(1_000 + GAME_WINDOWLESS_AFTER - 500);
    assert!(matches!(r.d.state(), State::App { .. }));
    r.tick(1_000 + GAME_WINDOWLESS_AFTER);
    r.tick(1_500 + GAME_WINDOWLESS_AFTER + CLOSE_GRACE);
    r.tick(2_000 + GAME_WINDOWLESS_AFTER + CLOSE_GRACE);
    assert_eq!(*r.d.state(), State::Home);
}

#[test]
fn a_start_that_was_called_off_never_lands_on_the_home_screen() {
    let mut r = Rig::new("cancel", true);
    r.open(HALF, 0);
    r.ui(UiMessage::Home, 2_000);
    r.tick(2_500);
    assert_eq!(*r.d.state(), State::Home);
    // Steam was already at it.
    r.game_runs(HALF, 900, Some(50));
    r.tick(9_000);
    assert!(r.d.desktop().calls.contains(&Call::Kill(HALF.into())));
    r.tick(9_500);
    assert!(!r.d.desktop().trees.contains_key(HALF));
    assert_eq!(*r.d.state(), State::Home);
}

/// The start is over as soon as the window is there, not a tick later: Home
/// right then keeps the game.
#[test]
fn home_right_after_the_window_came_does_not_close_the_game() {
    let mut r = Rig::new("quick", true);
    r.in_game(HALF, 900, 50, 0);
    r.ui(UiMessage::Home, 501);
    for now in [1_000, 1_500, 5_000] {
        r.tick(now);
    }
    assert_eq!(*r.d.state(), State::Home);
    assert!(!r.d.desktop().calls.contains(&Call::Kill(HALF.into())));
    assert!(!r.d.desktop().trees[HALF].is_empty());
}

#[test]
fn a_game_that_never_shows_up_says_so() {
    let mut r = Rig::new("never", true);
    r.open(HALF, 0);
    r.tick(GAME_LAUNCH_LIMIT - 500);
    assert!(matches!(r.d.state(), State::Launching { .. }));
    assert!(failed(&r.tick(GAME_LAUNCH_LIMIT)));
    r.tick(GAME_LAUNCH_LIMIT + 500);
    assert_eq!(*r.d.state(), State::Home);
}

#[test]
fn close_ends_a_game_that_was_kept_open_and_another_can_run_beside_it() {
    let mut r = Rig::new("close", true);
    r.in_game(HALF, 900, 50, 0);
    r.ui(UiMessage::Home, 1_000);
    r.tick(1_500);
    r.in_game(OTHER, 910, 60, 2_000);
    r.ui(UiMessage::Home, 3_000);
    r.tick(3_500);
    assert!(!r.d.desktop().trees[HALF].is_empty(), "both are kept");
    r.ui(UiMessage::CloseApp { app_id: HALF.into() }, 4_000);
    assert!(r.d.desktop().calls.contains(&Call::Close(50)));
    r.tick(4_000 + CLOSE_GRACE);
    r.tick(4_500 + CLOSE_GRACE);
    r.tick(5_000 + CLOSE_GRACE);
    assert!(!r.d.desktop().trees.contains_key(HALF));
    assert!(!r.d.desktop().trees[OTHER].is_empty());
}

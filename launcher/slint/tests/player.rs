//! The music player over the whole screen, in offline mode (the made-up song;
//! nothing plays).
//!
//!   cargo test -p tenfoot-ui --test player
//!
//! `player_pictures` (ignored) draws it on every home screen's look, with the
//! buttons and calm. Pictures go to shots/slint/player/ or `TENFOOT_SHOTS_DIR`.

mod common;

use std::path::{Path, PathBuf};

use launcher_core::protocol::Action;
use slint::ComponentHandle;
use tenfoot_ui::PlayerState;
use tenfoot_ui::app::AppRc;

const PLAY: &str = "player-play";

fn act(app: &AppRc, action: Action) {
    app.borrow_mut().action(action);
    answered(app);
}

fn answered(app: &AppRc) {
    app.borrow_mut().pump();
    common::settle();
    app.borrow_mut().refresh_focus(false);
}

fn focused(app: &AppRc) -> String {
    app.borrow().focused().unwrap_or_default()
}

fn calm(app: &AppRc) -> bool {
    app.borrow().ui().global::<PlayerState>().get_calm()
}

fn playing(app: &AppRc) -> bool {
    app.borrow().ui().global::<PlayerState>().get_playing()
}

fn set_calm(app: &AppRc) {
    app.borrow().ui().global::<PlayerState>().set_calm(true);
}

fn open(app: &AppRc, shell: &str) {
    app.borrow_mut().set_display(common::display(false, 1.0));
    app.borrow_mut().set_home(shell);
    app.borrow_mut().show_view(shell, "");
    answered(app);
    app.borrow_mut().open("player", "");
    answered(app);
}

#[test]
fn it_opens_on_play_and_back_goes_back_to_music() {
    common::init();
    let app = common::app();
    app.borrow_mut().set_home("living-room");
    app.borrow_mut().open("music", "");
    answered(&app);
    app.borrow_mut().open("player", "");
    answered(&app);
    assert_eq!(app.borrow().current_screen(), "player");
    assert_eq!(focused(&app), PLAY, "the play button first");
    let title = app.borrow().ui().global::<PlayerState>().get_title();
    assert!(!title.is_empty(), "the song shows");
    assert!(!app.borrow().ui().global::<PlayerState>().get_from().is_empty(), "where it plays from");
    act(&app, Action::Back);
    assert_eq!(app.borrow().current_screen(), "music");
}

#[test]
fn calm_shows_only_the_song_and_the_first_button_wakes_it() {
    common::init();
    let app = common::app();
    open(&app, "living-room");
    assert!(playing(&app), "the made-up song plays");
    set_calm(&app);
    answered(&app);
    assert_eq!(focused(&app), "player-wake", "calm, the page is the one item");
    // OK only wakes the page; it does not pause.
    act(&app, Action::Ok);
    assert!(!calm(&app));
    assert_eq!(focused(&app), PLAY);
    assert!(playing(&app), "still playing");
    act(&app, Action::Ok);
    assert!(!playing(&app), "now it pauses");
    // An arrow while calm stays where it is.
    set_calm(&app);
    answered(&app);
    act(&app, Action::Left);
    assert_eq!(focused(&app), PLAY, "an arrow only wakes it too");
    assert!(!calm(&app));
}

fn out_dir() -> PathBuf {
    let dir = std::env::var_os("TENFOOT_SHOTS_DIR")
        .map_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shots/slint/player"), PathBuf::from);
    std::fs::create_dir_all(&dir).expect("the folder");
    dir
}

fn save(app: &AppRc, name: &str) {
    let buf = app.borrow().ui().window().take_snapshot().expect("a snapshot");
    let file = std::fs::File::create(out_dir().join(format!("{name}.png"))).expect("the picture file");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), buf.width(), buf.height());
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().and_then(|mut w| w.write_image_data(buf.as_bytes())).expect("the picture is written");
}

#[test]
#[ignore = "pictures; run on request"]
fn player_pictures() {
    common::init();
    let app = common::app();
    for shell in ["living-room", "crossbar", "nebula", "pop-sticker", "blue-bar", "rainy-window"] {
        open(&app, shell);
        save(&app, shell);
        app.borrow().ui().global::<PlayerState>().set_calm(true);
        common::settle();
        std::thread::sleep(std::time::Duration::from_millis(700));
        common::settle();
        save(&app, &format!("{shell}-calm"));
        act(&app, Action::Back);
    }
}

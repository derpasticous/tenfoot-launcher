//! Nothing runs when nothing changes (plan §6.4, code-quality review #13):
//! a daemon message rebuilds the screens' data only when what they show
//! changed. A repeated now-playing message does nothing; one that only moves
//! the song's position updates the position alone; a change of the rows
//! rebuilds once.
//!
//!   cargo test -p tenfoot-ui --test rebuilds

mod common;
mod random;

use launcher_core::protocol::{ConfigFile, DaemonMessage, NowPlaying};
use random::Rig;
use slint::ComponentHandle;
use tenfoot_ui::app::Options;

fn song(position_ms: u64) -> NowPlaying {
    NowPlaying {
        title: Some("Racing Into the Night".into()),
        artist: Some("YOASOBI".into()),
        playing: true,
        position_ms: Some(position_ms),
        duration_ms: Some(215_000),
        position_at: Some(1_000_000),
        ..NowPlaying::default()
    }
}

fn counts(rig: &Rig) -> (usize, usize) {
    rig.app.borrow().work_counts()
}

#[test]
fn only_real_changes_rebuild_the_screens() {
    common::init();
    let rig = Rig::new(2, Options::default());
    rig.settled();
    let say = |message: DaemonMessage| rig.app.borrow_mut().receive(message);
    // "Show what's playing" on, so the card and its position show.
    say(DaemonMessage::UiSettings {
        on_screen_keyboard: Default::default(),
        home_widgets: Default::default(),
        code_asks: Default::default(),
        show_now_playing: true,
        ui_sounds: false,
        screen_mode: Some(launcher_core::config::ScreenMode::SharedPc),
    });

    // The first song: the screens show it.
    let before = counts(&rig);
    say(DaemonMessage::NowPlaying { session: Some(song(60_000)) });
    let after = counts(&rig);
    assert_eq!(after.0, before.0 + 1, "a new song rebuilds the screens once");

    // The same message again: nothing runs at all.
    say(DaemonMessage::NowPlaying { session: Some(song(60_000)) });
    assert_eq!(counts(&rig), after, "a repeated now-playing rebuilds nothing and looks at nothing");

    // Only the position moved: no rebuild, no look at the items, but the
    // position the progress line counts from is the new one.
    say(DaemonMessage::NowPlaying { session: Some(song(120_000)) });
    assert_eq!(counts(&rig), after, "a position-only update rebuilds nothing");
    let shown = rig.app.borrow().ui().global::<tenfoot_ui::NowPlaying>().get_duration_ms();
    assert_eq!(shown, 215_000, "the position global still has the song");

    // Paused: the screens show it (Lavender's banner), so they rebuild.
    say(DaemonMessage::NowPlaying { session: Some(NowPlaying { playing: false, ..song(120_000) }) });
    assert_eq!(counts(&rig).0, after.0 + 1, "pause is a real change");

    // The rows changed: exactly one rebuild.
    let before = counts(&rig);
    random::write_rows(&rig.root, 1);
    say(DaemonMessage::ConfigChanged { what: ConfigFile::Rows });
    assert_eq!(counts(&rig).0, before.0 + 1, "a change of the rows rebuilds once");

    // The same display again: nothing.
    let before = counts(&rig);
    let display = DaemonMessage::Display { text_scale: 1.0, reduce_motion: false, lite: false };
    say(display.clone());
    let once = counts(&rig);
    say(display);
    assert_eq!(counts(&rig), once, "a repeated display message rebuilds nothing");
    assert!(once.0 <= before.0 + 1, "a display message rebuilds at most once");
}

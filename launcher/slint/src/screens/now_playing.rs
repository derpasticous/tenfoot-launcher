//! The now-playing card's buttons, shared by the home screens that show it
//! (core/now-playing/card.slint on the Living Room and its one-row variant,
//! Lavender's banner). Choosing one sends `media {action}`; the daemon owns
//! the media sessions (rule 1).
//!
//! The views "now-playing" and "now-playing-long" show the card with sample
//! data in offline mode only (the contract test and the screenshots), the
//! second with a long title in three scripts and an emoji.

use launcher_core::protocol::{MediaRequest, NowPlaying, UiMessage};

use super::Ctx;

pub const PREVIOUS: &str = "now-playing-previous";
pub const PLAY_PAUSE: &str = "now-playing-play-pause";
pub const NEXT: &str = "now-playing-next";
/// Opens the visualizer.
pub const VISUALISER: &str = "now-playing-visualiser";

/// The home views that show the card with sample data (offline only).
pub const VIEWS: [&str; 2] = ["now-playing", "now-playing-long"];

/// What a card button asks for.
pub fn request(item: &str) -> Option<MediaRequest> {
    match item {
        PREVIOUS => Some(MediaRequest::Previous),
        PLAY_PAUSE => Some(MediaRequest::PlayPause),
        NEXT => Some(MediaRequest::Next),
        _ => None,
    }
}

/// True for the card's buttons (the header, for the screens that slide rows).
pub fn is_button(item: &str) -> bool {
    request(item).is_some() || item == VISUALISER
}

/// Sends the button's request; false when `item` is not a card button.
pub fn select(ctx: &mut Ctx, item: &str) -> bool {
    if item == VISUALISER {
        ctx.open("visualiser", "");
        return true;
    }
    match request(item) {
        Some(action) => {
            ctx.send(UiMessage::Media(action));
            true
        }
        None => false,
    }
}

/// A home screen's view: in offline mode the views of [`VIEWS`] show the
/// sample card and the plain view shows none. With the daemon, the core
/// shows what really plays (`App::show_now_playing`) and views change nothing.
pub fn enter(ctx: &Ctx, view: &str) {
    if !ctx.shared.offline {
        return;
    }
    let sample = sample(view);
    let real = ctx.shared.now_playing.as_ref().filter(|_| ctx.shared.show_now_playing);
    crate::data::show_now_playing(ctx.ui, sample.as_ref().or(real), None);
}

/// The player as people know it: `Spotify.exe` -> "Spotify", a Store app's
/// `Publisher.App_id!Spotify` -> "Spotify", `msedge` -> "Microsoft Edge".
pub fn source_name(source: &str) -> String {
    let name = source.rsplit('!').next().unwrap_or(source).trim();
    let name = match name.len().checked_sub(4).and_then(|at| name.get(at..).map(|end| (at, end))) {
        Some((at, end)) if end.eq_ignore_ascii_case(".exe") => &name[..at],
        _ => name,
    };
    // A per-user Chromium install is "<Browser>.<install code>" (Helium's is
    // "Helium.QNM4J…"): the browser is the first part, not the code.
    let name = match name.split_once('.') {
        Some((first, code)) if is_install_code(code) => first,
        _ => name.rsplit('.').next().unwrap_or(name),
    };
    match name.to_ascii_lowercase().as_str() {
        "msedge" | "microsoftedge" => "Microsoft Edge".into(),
        "chrome" => "Chrome".into(),
        "firefox" => "Firefox".into(),
        "brave" => "Brave".into(),
        "helium" => "Helium".into(),
        "librewolf" => "LibreWolf".into(),
        "waterfox" => "Waterfox".into(),
        "spotify" => "Spotify".into(),
        _ => name.to_string(),
    }
}

/// The code Chromium adds to a per-user install's app ID: 26 capitals and digits.
fn is_install_code(code: &str) -> bool {
    code.len() == 26 && code.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

/// The sample a view shows (offline only).
pub fn sample(view: &str) -> Option<NowPlaying> {
    let (title, artist) = match view {
        "now-playing" => ("Stillwater Tides", "The Harbour Lights"),
        "now-playing-long" => (
            "夜に駆ける (Racing Into the Night) — Live at the Grand Hall, Extended Version 🎵",
            "YOASOBI · Ayase & ikura with the Северный оркестр",
        ),
        _ => return None,
    };
    Some(NowPlaying {
        source: Some("Spotify.exe".into()),
        title: Some(title.into()),
        artist: Some(artist.into()),
        album: Some("Sample".into()),
        playing: true,
        can_play_pause: true,
        can_next: true,
        can_previous: true,
        can_stop: true,
        can_seek: true,
        // 1 min 1.5 s into 3 min 35 s (no time said: the line starts there).
        position_ms: Some(61_500),
        duration_ms: Some(215_000),
        ..NowPlaying::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buttons_name_their_requests() {
        assert_eq!(request(PREVIOUS), Some(MediaRequest::Previous));
        assert_eq!(request(PLAY_PAUSE), Some(MediaRequest::PlayPause));
        assert_eq!(request(NEXT), Some(MediaRequest::Next));
        assert_eq!(request("tile-0-0"), None);
        assert!(VIEWS.iter().all(|v| sample(v).is_some()));
        assert_eq!(sample(""), None, "the plain home view shows what really plays");
    }

    #[test]
    fn players_are_named_as_people_know_them() {
        assert_eq!(source_name("Spotify.exe"), "Spotify");
        assert_eq!(source_name("SPOTIFY.EXE"), "Spotify");
        assert_eq!(source_name("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"), "Spotify");
        assert_eq!(source_name("Chrome"), "Chrome");
        assert_eq!(source_name("MSEdge"), "Microsoft Edge");
        assert_eq!(source_name("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"), "ZuneMusic");
        assert_eq!(source_name("vlc.exe"), "vlc");
        // Per-user Chromium installs: "<Browser>.<install code>" (Helium's real ID).
        assert_eq!(source_name("Helium.QNM4J2264EHLZR4PSRGUDLFSXA"), "Helium");
        assert_eq!(source_name("Chrome.ABCDEFGHIJKLMNOPQRSTUVWXYZ"), "Chrome");
        assert_eq!(source_name("helium.exe"), "Helium");
        assert_eq!(source_name(""), "");
        assert_eq!(source_name("é.exe"), "é", "no panic on a short name with wide letters");
        assert_eq!(source_name("éé"), "éé");
    }
}

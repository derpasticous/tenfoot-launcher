//! The screen registry and the contract between a screen and the core.
//! Lead-only: a new screen adds one line to `REGISTRY` (and one `if` line and
//! one export line in ui/app.slint). Everything else a screen needs lives in
//! its own folders: `ui/screens/<id>/` and `src/screens/<id_with_underscores>/`.
//!
//! A screen never starts anything itself and never touches another window
//! (CLAUDE.md rule 1): it asks the core through `Ctx` (send a message to the
//! daemon, open or close a screen, focus an item, take Back for a sub-view).

pub mod add_app;
pub mod big_clear;
pub mod buttons;
pub mod icons;
pub mod living_room;
pub mod menu_shell;
pub mod network;
#[cfg(feature = "shell-packs")]
pub mod pack;
pub mod settings;
pub mod setup;
pub mod themes;

use launcher_core::protocol::{Action, DaemonMessage, SetupRequest, UiMessage};
use launcher_core::weather::UiWeather;

pub use crate::core::keyboard::{TextMode, TextRequest};

use crate::AppWindow;
use crate::data::{Row, Tile, TileAction};
use crate::skin::{Display, Look};

/// One entry of the registry.
pub struct ScreenDef {
    /// The id: the folder names, `Nav.screen` in Slint, and what `Ctx::open` takes.
    pub id: &'static str,
    /// A shell's home screen (one of them is the home screen at a time).
    pub home: bool,
    /// The views the contract test and the screenshots visit; the first is
    /// where the screen starts. `enter` receives one of these.
    pub views: &'static [&'static str],
    pub make: fn() -> Box<dyn Screen>,
}

pub const REGISTRY: &[ScreenDef] = &[
    ScreenDef { id: "living-room", home: true, views: &[""], make: living_room::make },
    ScreenDef { id: "big-clear", home: true, views: &[""], make: big_clear::make },
    ScreenDef { id: "reactor", home: true, views: &[""], make: menu_shell::reactor },
    ScreenDef { id: "meadow", home: true, views: &[""], make: menu_shell::meadow },
    ScreenDef { id: "marquee", home: true, views: &[""], make: menu_shell::marquee },
    ScreenDef { id: "settings", home: false, views: settings::VIEWS, make: settings::make },
    ScreenDef { id: "icons", home: false, views: icons::VIEWS, make: icons::make },
    ScreenDef { id: "themes", home: false, views: themes::VIEWS, make: themes::make },
    ScreenDef { id: "setup", home: false, views: setup::VIEWS, make: setup::make },
    ScreenDef { id: "network", home: false, views: network::VIEWS, make: network::make },
    ScreenDef { id: "add-app", home: false, views: add_app::VIEWS, make: add_app::make },
    ScreenDef { id: "buttons", home: false, views: buttons::VIEWS, make: buttons::make },
    // Spike 0.14: a shell pack's home. No views: the contract test visits it
    // through the pack self-check (src/packs/check.rs, tests/packs.rs).
    #[cfg(feature = "shell-packs")]
    ScreenDef { id: "pack", home: true, views: &[], make: pack::make },
];

/// What `Screen::text` receives for Backspace in a text field.
pub const BACKSPACE: &str = "\u{8}";

/// The shell used when the configured one is unknown.
pub const DEFAULT_HOME: &str = "living-room";

pub fn find(id: &str) -> Option<&'static ScreenDef> {
    REGISTRY.iter().find(|d| d.id == id)
}

/// What every screen can read (the React stores of core/data/store.ts).
#[derive(Default)]
pub struct Shared {
    pub rows: Vec<Row>,
    pub weather: Option<UiWeather>,
    pub display: Display,
    pub look: Option<Look>,
    /// The daemon's session state; an app is starting while this is `Launching`.
    pub launching: Option<String>,
    /// The active shell's home screen id.
    pub home: String,
    /// `adminCodeHash` from config.json (`None`: no code set yet, settings opens).
    pub admin_code_hash: Option<String>,
    /// Offline mode (`--sample`, tests, screenshots): no daemon, sample data.
    pub offline: bool,
    pub safe_theme: bool,
    /// The daemon's last `network` message (`None` until the first).
    pub network: Option<launcher_core::protocol::NetworkStatus>,
    /// config.json's `onScreenKeyboard` (the daemon's `uiSettings`).
    pub keyboard: launcher_core::config::OnScreenKeyboard,
    /// config.json's `homeWidgets`: each shell's widgets (`core::widgets`).
    pub home_widgets: launcher_core::config::HomeWidgets,
    /// config.json's `shellOptions`: each shell's own settings (`shell.json`
    /// `options`; the daemon's `shellSettings`). Read them with `shell_option`.
    pub shell_options: launcher_core::config::ShellOptions,
    /// The saved skin each shell comes back with (the daemon's `shellSettings`).
    pub shell_skins: std::collections::BTreeMap<String, launcher_core::skin::SkinV1>,
    /// Voice to text: the daemon's last `voiceStatus` (`None` before the first).
    pub voice: Option<launcher_core::protocol::VoiceStatus>,
    /// "search <words>" said aloud: the app library takes the words when it opens.
    pub voice_search: std::cell::RefCell<Option<String>>,
}

impl Shared {
    pub fn find_tile(&self, id: &str) -> Option<&Tile> {
        self.rows.iter().flat_map(|r| r.tiles.iter()).find(|t| t.id == id)
    }

    /// One of a shell's own settings: what is stored if its `shell.json`
    /// allows it, else the default ("" for an option the shell does not have).
    pub fn shell_option(&self, shell: &str, option: &str) -> String {
        launcher_core::theme::find_shell(shell)
            .map(|info| info.resolve_options(self.shell_options.get(shell)))
            .and_then(|mut all| all.remove(option))
            .unwrap_or_default()
    }
}

/// What a screen asks the core to do; run after the screen returns.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Open {
        screen: String,
        view: String,
    },
    Close,
    Home,
    Focus(String),
    PushBack(String),
    PopBack(String),
    Send(UiMessage),
    Notice(String),
    /// Input capture on or off (see `Ctx::capture_input`).
    Capture(bool),
    /// Text entry (see `Ctx::request_text`).
    RequestText(TextRequest),
}

/// The core, as a screen sees it during one call.
pub struct Ctx<'a> {
    pub ui: &'a AppWindow,
    pub shared: &'a Shared,
    pub(crate) screen: &'static str,
    pub(crate) commands: &'a mut Vec<Command>,
    pub(crate) next_id: &'a mut u64,
}

impl Ctx<'_> {
    /// A message to the daemon.
    pub fn send(&mut self, message: UiMessage) {
        self.commands.push(Command::Send(message));
    }

    /// A setup request; the answer comes back as `setupReply {id}` through
    /// `Screen::message`. Returns the id.
    pub fn setup(&mut self, request: SetupRequest) -> u64 {
        *self.next_id += 1;
        let id = *self.next_id;
        self.send(UiMessage::Setup { id, request });
        id
    }

    /// Opens a screen of the registry on top of this one (Back closes it).
    pub fn open(&mut self, screen: &str, view: &str) {
        self.commands.push(Command::Open { screen: screen.into(), view: view.into() });
    }

    /// Closes this screen (what Back does when no sub-view takes it).
    pub fn close(&mut self) {
        self.commands.push(Command::Close);
    }

    /// Goes home, as the Home button does.
    pub fn home(&mut self) {
        self.commands.push(Command::Home);
    }

    /// Moves the focus to an item (a new view's first choice), once the
    /// screen has been redrawn. Ignored if there is no such item.
    pub fn focus_item(&mut self, id: &str) {
        self.commands.push(Command::Focus(id.into()));
    }

    /// A sub-view takes Back until `pop_back` (most recent first). Back then
    /// calls `Screen::back` with this key. Home is never affected; keep a
    /// visible Back button too, for mouse users.
    pub fn push_back(&mut self, key: &str) {
        self.commands.push(Command::PushBack(key.into()));
    }

    pub fn pop_back(&mut self, key: &str) {
        self.commands.push(Command::PopBack(key.into()));
    }

    /// A short message at the bottom of the screen.
    pub fn notice(&mut self, message: &str) {
        self.commands.push(Command::Notice(message.into()));
    }

    /// While on, the core acts on no key and no daemon `input` but Home: the
    /// screen listens for raw presses (the setup wizard's input test, which
    /// gets them as `setupEvent {rawPress}`). The admin combination is the
    /// daemon's and keeps working. Ends by itself when the screen closes.
    pub fn capture_input(&mut self, on: bool) {
        self.commands.push(Command::Capture(on));
    }

    /// Asks for text (a password, a town, an address). The core decides how
    /// it is typed (`core::keyboard::choice`: Tenfoot's on-screen keyboard,
    /// the system's, or none, when a real keyboard types in place) and gives
    /// it back through `Screen::text_entered` with the request's `key`. A
    /// screen never shows a keyboard itself. Typed in place, every change
    /// arrives as `text_entered` with `done` false, and Enter as done.
    pub fn request_text(&mut self, request: TextRequest) {
        self.commands.push(Command::RequestText(request));
    }

    /// What choosing a tile does (core/actions.ts): an app tile asks the
    /// daemon to start it; an action tile opens a screen.
    pub fn open_tile(&mut self, tile: &Tile) {
        // An app is already starting: a second OK must not start another.
        if self.shared.launching.is_some() {
            return;
        }
        match &tile.action {
            TileAction::App => self.send(UiMessage::Launch { app_id: tile.id.clone() }),
            TileAction::Screen(s) => match s.as_str() {
                "settings" => self.open("settings", ""),
                "themes" | "wallpaper" => self.open("settings", "code-then-themes"),
                "setup" => self.open("setup", ""),
                // Adding apps asks for the settings code when one is set (owner,
                // 7 December 2026: children shouldn't add apps).
                "addApp" => self.open("settings", "code-then-add-app"),
                _ => self.notice("This is not built yet."),
            },
        }
    }

    /// The id of the screen this call is for.
    pub fn screen_id(&self) -> &'static str {
        self.screen
    }
}

/// A screen. Every method has a default, so a screen implements only what it
/// uses. The core calls them on the UI thread, one at a time.
pub trait Screen {
    /// Shown (opened, or back on top after the screen above closed is not a
    /// new `enter`). `view` is one of the registry's views ("" = the start).
    fn enter(&mut self, _ctx: &mut Ctx, _view: &str) {}

    /// Leaving: the screen above it closed it, or Home.
    fn leave(&mut self, _ctx: &mut Ctx) {}

    /// OK or a click on the item with this focus id.
    fn select(&mut self, _ctx: &mut Ctx, _item: &str) {}

    /// The focus moved to this item (by arrows, the mouse or the core).
    fn focus_changed(&mut self, _ctx: &mut Ctx, _item: &str) {}

    /// Back, while this screen's back handler `key` is the most recent.
    fn back(&mut self, _ctx: &mut Ctx, _key: &str) {}

    /// Any other action while the screen is on top (digits, play/pause ...).
    fn action(&mut self, _ctx: &mut Ctx, _action: Action) {}

    /// Home while the screen is on top. Return true to handle it here (the
    /// setup wizard opens its step list and stays open); false (the default)
    /// goes to the home screen's first item and tells the daemon. Not asked
    /// while "Opening ..." shows: Home then always goes home.
    fn home(&mut self, _ctx: &mut Ctx) -> bool {
        false
    }

    /// A printable character typed on a real keyboard (letters, punctuation;
    /// digits arrive as `action`), for an on-screen keyboard's text field.
    /// While a `TextField` (ui/core/focus.slint) is focused, Space arrives here
    /// as " " and Backspace as [`BACKSPACE`] (not as OK and Back).
    fn text(&mut self, _ctx: &mut Ctx, _text: &str) {}

    /// The answer to `Ctx::request_text` with this `key`: `done` after Done
    /// (or Enter when typed in place), false after Back (or Home), which keeps
    /// what was typed so far, and after each change while typed in place.
    fn text_entered(&mut self, _ctx: &mut Ctx, _key: &str, _text: &str, _done: bool) {}

    /// Every message from the daemon, whether or not the screen is on top.
    fn message(&mut self, _ctx: &mut Ctx, _message: &DaemonMessage) {}

    /// The skin changed (a home screen applies its shell tokens here).
    fn skin_changed(&mut self, _ctx: &mut Ctx, _look: &Look) {}

    /// The shared data changed (rows, weather, display).
    fn data_changed(&mut self, _ctx: &mut Ctx) {}
}

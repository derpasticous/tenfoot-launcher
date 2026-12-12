//! The core's run loop side: owns the window, the focus core, the screens and
//! the daemon link, and routes every key, click and daemon message (the Rust
//! form of launcher/ui/src/App.tsx). Lead-only.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use launcher_core::config::ConfigPaths;
use launcher_core::protocol::{
    Action, DaemonMessage, PROTOCOL_VERSION, SessionState, UiMessage, VoiceRequest, VoiceState,
};
use launcher_core::voice::{VoiceCommand, for_text_field, interpret};
use slint::{ComponentHandle, Timer, TimerMode};

use crate::core::focus::{FocusCore, Item, Outcome};
use crate::core::input::{KeyMap, KeyPress, digit_of};
use crate::core::keyboard::KEY_PREFIX;
use crate::core::keyboard::{self, Keyboard, KeyboardChoice, TextRequest, Typing};
use crate::core::walk;
use crate::data;
use crate::icons::WeatherInk;
use crate::link::{DaemonLink, Inbox};
use crate::screens::{self, Command, Ctx, REGISTRY, Screen, Shared};
use crate::skin::{self, Display, Look};
use crate::{
    AppWindow, CoreInput, Focus, HomeData, KeyData, Keyboard as KeyboardState, LivingRoomTokens, Nav, Tokens, Voice,
};

/// Plan §4.12: weather at most every 30 minutes.
const WEATHER_EVERY: Duration = Duration::from_secs(30 * 60);
/// How long a notice stays on screen.
const NOTICE_FOR: Duration = Duration::from_secs(6);
/// OK on an app while the daemon is gone: nobody can start it.
pub const NO_DAEMON_NOTICE: &str =
    "Apps cannot open just now: Tenfoot's helper is not running. Restarting the computer starts it again.";
/// How long what was heard (or why not) stays on screen.
const VOICE_RESULT_FOR: Duration = Duration::from_secs(5);
/// Commands a screen may chain in one go (a guard against loops).
const MAX_COMMAND_ROUNDS: usize = 16;
/// The startup code screen (config.json `codeAsks.onStartup`).
const LOCK: &str = "lock";

/// One GET to the weather service: the URL in, the body or a reason out.
pub type WeatherGet = fn(&str) -> Result<String, String>;

/// How the window starts (from the command line, or a test).
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Offline mode: the sample data and a link that answers like a daemon.
    pub offline: bool,
    /// `--setup`: open the setup wizard.
    pub setup: bool,
    /// `--safe-theme`: the default shell with its own skin.
    pub safe_theme: bool,
    /// Start on this shell instead of the configured one.
    pub shell: Option<String>,
    /// Start with this skin file (`skin.json` or a theme code).
    pub skin: Option<PathBuf>,
    pub display: Display,
    /// How the focused item is marked (`--focus-style`; a prototype setting).
    pub focus_style: crate::FocusStyle,
    /// The real window: hide it while an app runs, start the timers.
    pub manage_window: bool,
    /// Read the rows from this config folder instead of `TV_LAUNCHER_CONFIG`
    /// (tests that run the real daemon next to the window).
    pub config_dir: Option<PathBuf>,
    /// The weather service (tests give a fake; `None`: Open-Meteo over HTTPS).
    pub weather_get: Option<WeatherGet>,
}

/// An app the viewer chose, until the launcher is back in front.
#[derive(Clone, Debug)]
struct Launched {
    /// The screen it was chosen on and the item chosen (focus ids).
    screen: &'static str,
    item: Option<String>,
    /// It ended by itself or did not open (`appExited`, `launchFailed`): the
    /// focus goes back to its tile. Otherwise (Home inside the app) Home's
    /// rule holds: the home screen's first item.
    back_to_item: bool,
    /// The daemon reported it starting or in front (`launching`, `app`).
    away: bool,
}

pub struct App {
    ui: AppWindow,
    core: FocusCore,
    keys: KeyMap,
    screens: Vec<(&'static str, Box<dyn Screen>)>,
    /// The screens open, home at the bottom.
    stack: Vec<&'static str>,
    shared: Shared,
    link: Box<dyn DaemonLink>,
    /// Offline mode: the sample rows.json as the daemon would keep it.
    sample_rows: data::SampleRowsState,
    inbox: Inbox,
    next_id: u64,
    /// Focus id -> position on screen, for screen readers (`Focus.index-of`).
    order: Rc<RefCell<HashMap<String, i32>>>,
    generation: i32,
    assets: Option<PathBuf>,
    paths: Option<ConfigPaths>,
    options: Options,
    started: Instant,
    timers: Vec<Timer>,
    notice_timer: Timer,
    /// The update version already told in a notice.
    update_told: Option<String>,
    /// The pipe link said the daemon is gone (and has not said it is back).
    daemon_gone: bool,
    visible: bool,
    launched: Option<Launched>,
    /// A screen listens for raw presses (`Ctx::capture_input`): only Home acts.
    captured: Option<&'static str>,
    /// A screen's `focus_item` took effect (so `open` keeps it).
    focus_asked: bool,
    /// Tenfoot's on-screen keyboard (`Ctx::request_text`), the screen that
    /// asked, and the item focused before it opened.
    keyboard: Keyboard,
    keyboard_owner: Option<&'static str>,
    keyboard_return: Option<String>,
    /// Text typed in place (no on-screen keyboard, or the system's), and the
    /// screen that asked.
    typing: Option<(&'static str, Typing)>,
    /// A real keyboard is starting a text request (it then types in place).
    typing_start: bool,
    /// Voice to text: the daemon's microphone is open (the overlay shows it).
    listening: bool,
    voice_timer: Timer,
}

pub type AppRc = Rc<RefCell<App>>;

thread_local! {
    /// The one app on the UI thread, for messages from the pipe thread.
    static CURRENT: RefCell<Option<std::rc::Weak<RefCell<App>>>> = const { RefCell::new(None) };
}

/// A daemon message, on the UI thread (from the pipe thread).
pub fn deliver(message: DaemonMessage) {
    let app = CURRENT.with(|c| c.borrow().as_ref().and_then(std::rc::Weak::upgrade));
    if let Some(app) = app {
        let inbox = app.borrow().inbox.clone();
        inbox.borrow_mut().push_back(message);
        app.borrow_mut().pump();
    }
}

/// The pipe connected (true) or was lost (false).
pub fn link_changed(connected: bool) {
    if connected {
        // A new connection: the pipe link sends `ready` again by itself.
        println!("connected to launcherd");
    }
    let app = CURRENT.with(|c| c.borrow().as_ref().and_then(std::rc::Weak::upgrade));
    if let Some(app) = app
        && let Ok(mut app) = app.try_borrow_mut()
    {
        app.daemon_gone = !connected;
        app.unanswered_launch_lost();
    }
}

impl App {
    /// Creates the app around a window and wires every callback.
    pub fn new(ui: AppWindow, options: Options, link: Box<dyn DaemonLink>, inbox: Inbox) -> AppRc {
        // Emoji in names draw in the text colour (main.rs reports a missing font).
        crate::fonts::prefer_monochrome_symbols();
        // Names in every script draw real letters (main.rs reports a missing one).
        crate::fonts::add_script_fallbacks();
        let paths = match &options.config_dir {
            Some(dir) => Some(ConfigPaths::new(dir)),
            None if options.offline => None,
            None => ConfigPaths::from_env(),
        };
        let config = paths.as_ref().and_then(|p| p.load_config().ok());
        let configured = config.as_ref().map(|c| c.active_shell.clone());
        let home = options
            .shell
            .clone()
            .filter(|_| !options.safe_theme)
            .or(configured.filter(|_| !options.safe_theme))
            .filter(|s| screens::find(s).is_some_and(|d| d.home))
            .unwrap_or_else(|| screens::DEFAULT_HOME.to_string());
        let mut display = options.display;
        if let Some(c) = &config {
            display = Display { text_scale: c.text_scale, reduce_motion: c.reduce_motion, lite: c.lite };
        }
        // Offline (`--sample`, tests) the code is the preview's, as if set in setup.
        let admin_code_hash = match &config {
            Some(c) => c.admin_code_hash.clone(),
            None if options.offline => Some(launcher_core::admin::hash_code_with_salt(screens::OFFLINE_CODE, "0ff1")),
            None => None,
        };
        let shared = Shared {
            home: home.clone(),
            admin_code_hash,
            code_asks: config.as_ref().map(|c| c.code_asks).unwrap_or_default(),
            offline: options.offline,
            safe_theme: options.safe_theme,
            display,
            keyboard: config.as_ref().map(|c| c.on_screen_keyboard).unwrap_or_default(),
            home_widgets: config.as_ref().map(|c| c.home_widgets.clone()).unwrap_or_default(),
            shell_options: config.as_ref().map(|c| c.shell_options.clone()).unwrap_or_default(),
            ..Shared::default()
        };
        let app = App {
            screens: REGISTRY.iter().map(|d| (d.id, (d.make)())).collect(),
            stack: Vec::new(),
            core: FocusCore::default(),
            keys: KeyMap::default(),
            shared,
            link,
            sample_rows: data::SampleRowsState::default(),
            inbox,
            next_id: 0,
            order: Rc::default(),
            generation: 0,
            assets: skin::find_assets(),
            paths,
            options,
            started: Instant::now(),
            timers: Vec::new(),
            notice_timer: Timer::default(),
            update_told: None,
            daemon_gone: false,
            visible: true,
            launched: None,
            captured: None,
            focus_asked: false,
            keyboard: Keyboard::default(),
            keyboard_owner: None,
            keyboard_return: None,
            typing: None,
            typing_start: false,
            listening: false,
            voice_timer: Timer::default(),
            ui,
        };
        let app = Rc::new(RefCell::new(app));
        CURRENT.with(|c| *c.borrow_mut() = Some(Rc::downgrade(&app)));
        Self::wire(&app);
        app
    }

    fn wire(app: &AppRc) {
        let ui = app.borrow().ui.clone_strong();
        let focus = ui.global::<Focus>();
        let order = app.borrow().order.clone();
        focus.on_index_of(move |id, _generation| {
            order.try_borrow().ok().and_then(|o| o.get(id.as_str()).copied()).unwrap_or(-1)
        });
        let weak = Rc::downgrade(app);
        let with = move |f: &dyn Fn(&mut App)| {
            if let Some(app) = weak.upgrade()
                && let Ok(mut app) = app.try_borrow_mut()
            {
                f(&mut app);
            }
        };
        let w = with.clone();
        focus.on_hovered(move |id| w(&|app| app.hover(&id)));
        let w = with.clone();
        focus.on_clicked(move |id| w(&|app| app.click(&id)));
        let w = with.clone();
        focus.on_back(move || w(&|app| app.action(Action::Back)));
        let w = with.clone();
        focus.on_wheel(move |dy| w(&|app| app.wheel(dy)));
        let w = with.clone();
        focus.on_home(move || w(&|app| app.action(Action::Home)));
        let input = ui.global::<CoreInput>();
        let w = with.clone();
        input.on_pointer_moved(move || w(&|app| app.pointer_moved()));
        let weak = Rc::downgrade(app);
        input.on_key(move |text, alt, control, meta| {
            let press = KeyPress { text: text.to_string(), alt, control, meta };
            match weak.upgrade() {
                Some(app) => match app.try_borrow_mut() {
                    Ok(mut app) => app.key(&press),
                    Err(_) => false,
                },
                None => false,
            }
        });
    }

    // ----- Start -----

    /// Shows the first screen, loads the data and says `ready` to the daemon.
    pub fn start(&mut self) {
        let tokens = self.ui.global::<Tokens>();
        tokens.set_scrim_corner(skin::corner_scrim());
        tokens.set_focus_style(self.options.focus_style);
        data::show_icons(&self.ui);
        data::show_clock(&self.ui);
        skin::apply_display(&self.ui, self.shared.display);
        let look = match &self.options.skin {
            Some(path) => skin::load(path).unwrap_or_else(|e| {
                println!("{e} (the shell's own look is used)");
                Look::shell_default(&self.shared.home)
            }),
            None => Look::shell_default(&self.shared.home),
        };
        self.set_look(look);
        self.load_rows();
        if self.shared.offline {
            self.shared.weather = Some(data::sample_weather());
        } else if let Some(paths) = &self.paths {
            let cache = launcher_core::weather::load_cache(&paths.weather_file());
            self.shared.weather =
                cache.and_then(|c| launcher_core::weather::to_ui(&c, launcher_core::weather::now_secs()));
        }
        self.show_weather();
        self.ui.global::<Nav>().set_safe_theme(self.shared.safe_theme);
        let home = self.home_id();
        self.ui.global::<Nav>().set_home(home.into());
        self.stack = vec![home];
        self.show_screen(home);
        self.run_screen(home, |s, ctx| s.enter(ctx, ""));
        if self.options.setup {
            self.open("setup", "");
        }
        self.lock_at_startup();
        self.refresh_focus(true);
        self.link.send(&UiMessage::Ready { protocol: PROTOCOL_VERSION, shell: self.shared.home.clone() });
        self.pump();
        if self.options.manage_window {
            self.start_timers();
        }
    }

    /// config.json `codeAsks.onStartup`: Tenfoot starts on the code screen
    /// (`lock`), over everything, until the code is typed right once. Typing
    /// the code anywhere counts (`Command::CodeEntered`), so turning the
    /// switch on later never locks the running session.
    fn lock_at_startup(&mut self) {
        if self.shared.gate().startup_locked() && !self.stack.contains(&LOCK) {
            self.open(LOCK, "");
        }
    }

    /// Puts a screen on top in Slint. A new screen starts without its own
    /// notice: its `init` (which runs each time it is created) sets
    /// `Nav.notice-in-screen` again if it draws notices itself.
    fn show_screen(&self, id: &str) {
        // The system screens draw in the fixed Neutral palette, the home
        // shells in their skin (visual redesign D1).
        self.ui.global::<Tokens>().set_system(screens::find(id).is_none_or(|d| !d.home));
        let nav = self.ui.global::<Nav>();
        if nav.get_screen() != id {
            nav.set_notice_in_screen(false);
            nav.set_screen(id.into());
        }
    }

    fn home_id(&self) -> &'static str {
        screens::find(&self.shared.home).map(|d| d.id).unwrap_or(screens::DEFAULT_HOME)
    }

    fn load_rows(&mut self) {
        self.read_rows(true);
    }

    /// Reads the rows again. `fresh_recent`: the Recently used row and the
    /// most-used rows take the latest launches too; otherwise (a file changed
    /// while the person may be at home) they keep their order until home starts
    /// again (review finding 7), unless just switched on.
    fn read_rows(&mut self, fresh_recent: bool) {
        let was_on = self.shared.recent_on;
        let before = if fresh_recent { Vec::new() } else { self.shared.rows.clone() };
        let keep = |shared: &mut screens::Shared, on: bool, recent: Vec<String>| {
            shared.recent_on = on;
            if fresh_recent || !was_on || !on {
                shared.recent = recent;
            }
        };
        if self.shared.offline {
            let loaded = self.sample_rows.rows();
            self.shared.rows = loaded.rows;
            keep(&mut self.shared, loaded.recent_on, loaded.recent);
        } else if let Some(paths) = &self.paths {
            match data::config_rows(paths) {
                Ok(loaded) => {
                    for b in loaded.broken {
                        println!("An app file could not be read: {b}");
                    }
                    self.shared.rows = loaded.rows;
                    keep(&mut self.shared, loaded.recent_on, loaded.recent);
                }
                Err(e) => println!("The apps could not be read ({e})"),
            }
        } else {
            self.shared.rows = data::build_rows(&[], &[], std::path::Path::new("."));
        }
        // Most used first, like Recently used: the order holds until home starts again.
        data::keep_most_used_order(&before, &mut self.shared.rows);
        data::show_rows(&self.ui, &self.shared.home_rows());
        self.for_all_screens(|s, ctx| s.data_changed(ctx));
    }

    /// Order by use and Recently used: reloads the rows when one is in
    /// most-used order or the Recently used row is on, so the latest launches
    /// apply. Called only where home starts from its first item, so tiles
    /// never move under the focus.
    fn resort_rows(&mut self) {
        if self.shared.recent_on || self.shared.rows.iter().any(|r| r.most_used) {
            self.load_rows();
        }
    }

    fn weather_ink(&self) -> (String, String, String) {
        let hex = |c: slint::Color| format!("#{:02x}{:02x}{:02x}", c.red(), c.green(), c.blue());
        let text = hex(self.ui.global::<Tokens>().get_color_text());
        let lr = self.ui.global::<LivingRoomTokens>();
        (text, hex(lr.get_sun()), hex(lr.get_rain()))
    }

    fn show_weather(&mut self) {
        let (text, sun, rain) = self.weather_ink();
        let ink = WeatherInk { text: &text, sun: &sun, rain: &rain };
        data::show_weather(&self.ui, self.shared.weather.as_ref(), &ink);
        let online = self.shared.network.as_ref().map(|n| n.internet);
        let note = data::weather_note(self.shared.weather_town, online);
        self.ui.global::<HomeData>().set_weather_note(note.into());
    }

    /// The now-playing card: what the daemon last said plays, while "Show
    /// what's playing" is on (the daemon also stops sending when it is off).
    fn show_now_playing(&self) {
        let session = self.shared.now_playing.as_ref().filter(|_| self.shared.show_now_playing);
        let art_dir = self.paths.as_ref().map(ConfigPaths::now_playing_dir);
        data::show_now_playing(&self.ui, session, art_dir.as_deref());
    }

    fn set_look(&mut self, look: Look) {
        for note in skin::apply(&self.ui, &look, self.assets.as_deref()) {
            println!("{note}");
        }
        self.shared.look = Some(look.clone());
        self.for_all_screens(|s, ctx| s.skin_changed(ctx, &look));
        self.show_weather();
    }

    fn start_timers(&mut self) {
        let weak = CURRENT.with(|c| c.borrow().clone());
        let with = move |f: fn(&mut App)| {
            let weak = weak.clone();
            move || {
                if let Some(app) = weak.as_ref().and_then(std::rc::Weak::upgrade)
                    && let Ok(mut app) = app.try_borrow_mut()
                {
                    f(&mut app);
                }
            }
        };
        // The clock re-renders once a minute, on the minute.
        let clock = Timer::default();
        let to_minute = 60 - chrono::Timelike::second(&chrono::Local::now()) as u64;
        clock.start(TimerMode::SingleShot, Duration::from_secs(to_minute), with(|app| app.minute()));
        let weather = Timer::default();
        if !self.shared.offline {
            weather.start(TimerMode::Repeated, WEATHER_EVERY, with(|app| app.refresh_weather()));
            self.refresh_weather();
        }
        self.timers = vec![clock, weather];
    }

    fn minute(&mut self) {
        data::show_clock(&self.ui);
        if let Some(clock) = self.timers.first() {
            let weak = CURRENT.with(|c| c.borrow().clone());
            clock.start(TimerMode::Repeated, Duration::from_secs(60), move || {
                if let Some(app) = weak.as_ref().and_then(std::rc::Weak::upgrade)
                    && let Ok(app) = app.try_borrow()
                {
                    data::show_clock(&app.ui);
                }
            });
        }
    }

    /// Asks Open-Meteo off the UI thread (only when due; weather.json otherwise).
    fn refresh_weather(&mut self) {
        let Some(paths) = self.paths.clone() else { return };
        if !self.visible {
            return;
        }
        let get = self.options.weather_get.unwrap_or(launcher_core::weather::http_get);
        std::thread::spawn(move || {
            let town = paths.load_config().ok().map(|c| c.weather.is_some());
            let result = launcher_core::weather::refresh(&paths, launcher_core::weather::now_secs(), get);
            if let Err(e) = &result {
                println!("weather: {e}");
            }
            let weather = result.ok().flatten();
            let _ = slint::invoke_from_event_loop(move || {
                let app = CURRENT.with(|c| c.borrow().as_ref().and_then(std::rc::Weak::upgrade));
                if let Some(app) = app
                    && let Ok(mut app) = app.try_borrow_mut()
                {
                    app.shared.weather_town = town;
                    if weather.is_some() {
                        app.shared.weather = weather;
                    }
                    app.show_weather();
                }
            });
        });
    }

    // ----- Input -----

    /// A key press; true when the core used it (Slint's capture handler).
    pub fn key(&mut self, press: &KeyPress) -> bool {
        // A focused text field or the on-screen keyboard: Space and Backspace
        // type instead of OK and Back.
        let typing = self.focused_text_field() || self.keyboard.is_open() || self.typing_here();
        let Some(action) = self.keys.action(press, typing) else {
            return self.typed(press, typing);
        };
        self.set_pointer(false);
        self.action(action);
        true
    }

    /// One action from a key, the daemon or the mouse.
    pub fn action(&mut self, action: Action) {
        // "Opening ..." covers the screen, or a screen listens for raw
        // presses: only Home acts (it cancels the start, or ends the capture).
        if (self.opening() || self.captured.is_some()) && action != Action::Home {
            return;
        }
        if self.listening {
            match action {
                Action::Ok => return self.send_voice(VoiceRequest::Stop),
                Action::Back => return self.send_voice(VoiceRequest::Cancel),
                Action::Home => self.send_voice(VoiceRequest::Cancel),
                _ => {}
            }
        }
        if self.keyboard.is_open() {
            if action != Action::Home {
                self.keyboard_action(action);
                self.pump();
                return;
            }
            // Home closes the keyboard (keeping the text), then goes home.
            self.close_keyboard(None);
        }
        if self.typing_action(action) {
            self.refresh_focus(false);
            self.pump();
            return;
        }
        self.refresh_focus(false);
        if matches!(action, Action::Up | Action::Down | Action::Left | Action::Right)
            && let Some(from) = self.core.focused().map(str::to_owned)
        {
            let top = self.top();
            let mut to = None;
            self.run_screen(top, |s, ctx| to = s.arrow(ctx, &from, action));
            // The screen keeps the focus where it is (the end of a row).
            if to.as_deref() == Some(from.as_str()) {
                self.pump();
                return;
            }
            if let Some(to) = to
                && self.core.focus(&to)
            {
                self.focus_moved();
                self.refresh_focus(false);
                self.pump();
                return;
            }
        }
        match self.core.handle(action) {
            Outcome::None => {}
            Outcome::Moved => self.focus_moved(),
            Outcome::Select(id) => {
                let top = self.top();
                self.run_screen(top, |s, ctx| s.select(ctx, &id));
            }
            // A sub-view's Back belongs to the screen on top; a screen
            // underneath (the start-up code screen under Settings) keeps its
            // handler until it is on top again.
            Outcome::Back(_) => {
                let top = self.top();
                let key = self.core.back_handlers().iter().rev().find(|h| h.screen == top).map(|h| h.key.clone());
                match key {
                    Some(key) => self.run_screen(top, |s, ctx| s.back(ctx, &key)),
                    None if self.stack.len() > 1 => self.close(),
                    None => {}
                }
            }
            Outcome::Home => {
                let top = self.top();
                let mut handled = false;
                // Home always ends an input capture.
                self.captured = None;
                if !self.opening() {
                    self.run_screen(top, |s, ctx| handled = s.home(ctx));
                }
                if !handled {
                    self.go_home(true);
                }
            }
            Outcome::Other(other) => {
                let top = self.top();
                if other == Action::Menu
                    && let Some(focused) = self.core.focused().map(str::to_owned)
                {
                    self.run_screen(top, |s, ctx| s.menu(ctx, &focused));
                }
                self.run_screen(top, |s, ctx| s.action(ctx, other));
            }
        }
        self.refresh_focus(false);
        self.pump();
    }

    fn focused_text_field(&self) -> bool {
        let focused = self.core.focused();
        self.core.items().iter().any(|i| i.text_field && Some(i.id.as_str()) == focused)
    }

    /// A printable character no action uses goes to the screen on top as
    /// text; in a text field Backspace too (as `BACKSPACE`). True when a text
    /// field took it.
    fn typed(&mut self, press: &KeyPress, typing: bool) -> bool {
        if press.alt || press.control || press.meta || self.opening() || self.captured.is_some() {
            return false;
        }
        let mut chars = press.text.chars();
        let (Some(c), None) = (chars.next(), chars.next()) else { return false };
        let backspace = c == char::from(slint::platform::Key::Backspace);
        // Slint's special keys (arrows, F-keys ...) sit in the private-use area.
        if !(backspace && typing) && (c.is_control() || ('\u{e000}'..='\u{f8ff}').contains(&c)) {
            return false;
        }
        // A real keyboard types into the on-screen keyboard's field.
        if self.keyboard.is_open() {
            if backspace {
                self.keyboard.backspace();
            } else {
                self.keyboard.type_char(c);
            }
            self.publish_keyboard();
            return true;
        }
        // A focused field takes the keys in place (asking for its text first).
        if typing && self.type_in_place(if backspace { None } else { Some(c) }) {
            return true;
        }
        let top = self.top();
        let text = if backspace { screens::BACKSPACE.to_string() } else { c.to_string() };
        self.run_screen(top, |s, ctx| s.text(ctx, &text));
        self.refresh_focus(false);
        self.pump();
        typing
    }

    pub fn hover(&mut self, id: &str) {
        self.set_pointer(true);
        self.refresh_focus(false);
        if self.core.hover(id) {
            self.focus_moved();
        }
    }

    pub fn click(&mut self, id: &str) {
        self.refresh_focus(false);
        if self.keyboard.is_open() {
            if self.core.focus(id) {
                self.focus_moved();
                self.press_key();
                self.pump();
            }
            return;
        }
        if self.core.focus(id) {
            self.focus_moved();
            let top = self.top();
            let id = id.to_string();
            self.run_screen(top, |s, ctx| s.select(ctx, &id));
            self.refresh_focus(false);
            self.pump();
        }
    }

    pub fn wheel(&mut self, delta_y: f32) {
        let now = self.started.elapsed().as_millis() as u64;
        if let Some(action) = self.core.wheel(delta_y, now) {
            self.action(action);
        }
    }

    pub fn pointer_moved(&mut self) {
        self.set_pointer(true);
    }

    fn set_pointer(&mut self, on: bool) {
        if self.core.set_pointer(on) {
            self.ui.global::<Focus>().set_pointer(on);
        }
    }

    // ----- Focus -----

    /// Looks at the screen, keeps one item focused and tells Slint.
    /// `first`: put the focus on the first item (a new screen).
    pub fn refresh_focus(&mut self, first: bool) {
        let items = self.look();
        let mut moved = self.core.set_items(items);
        if first {
            moved |= self.core.focus_first();
        }
        self.publish_order();
        if moved {
            self.focus_moved();
        }
    }

    /// The focusable items on screen: only the keyboard's keys while it is
    /// open (the screen underneath cannot take the focus).
    fn look(&self) -> Vec<Item> {
        let mut items = walk::focusable_items(&self.ui);
        let open = self.keyboard.is_open();
        items.retain(|i| i.id.starts_with(KEY_PREFIX) == open);
        items
    }

    fn publish_order(&mut self) {
        let order: HashMap<String, i32> =
            self.core.items().iter().enumerate().map(|(i, item)| (item.id.clone(), i as i32)).collect();
        let changed = self.order.try_borrow().map(|o| *o != order).unwrap_or(false);
        if changed {
            if let Ok(mut o) = self.order.try_borrow_mut() {
                *o = order;
            }
            self.generation = self.generation.wrapping_add(1);
            self.ui.global::<Focus>().set_generation(self.generation);
        }
    }

    fn focus_moved(&mut self) {
        let id = self.core.focused().unwrap_or("").to_string();
        self.ui.global::<Focus>().set_focused(id.as_str().into());
        if self.keyboard.is_open() {
            self.keyboard.remember(&id);
            return;
        }
        // Typing in place ends when the focus leaves the field.
        if self.typing.as_ref().is_some_and(|(_, t)| t.field.as_deref() != Some(id.as_str())) {
            self.end_typing(false);
        }
        self.keep_in_view();
        let top = self.top();
        self.run_screen(top, |s, ctx| s.focus_changed(ctx, &id));
    }

    /// Scrolls a ScreenFrame (every screen but the home screens, which keep
    /// their own focus in view) so the focused item is on screen.
    fn keep_in_view(&mut self) {
        if screens::find(self.top()).is_none_or(|d| d.home) {
            return;
        }
        let Some(item) = self.core.focused().and_then(|id| self.core.items().iter().find(|i| i.id == id)) else {
            return;
        };
        let window = self.ui.window();
        let height = window.size().to_logical(window.scale_factor()).height;
        // Room for the continuation cue: the next row peeks out of the fade.
        let margin = self.ui.global::<Tokens>().get_scroll_margin();
        let focus = self.ui.global::<Focus>();
        let scroll = focus.get_scroll_y();
        let bottom = item.rect.y + item.rect.height;
        let next = if bottom > height - margin {
            scroll + bottom - (height - margin)
        } else if item.rect.y < margin {
            (scroll - (margin - item.rect.y)).max(0.0)
        } else {
            scroll
        };
        if next != scroll {
            focus.set_scroll_y(next);
            // The items moved: look again so the next arrow uses where they are now.
            let items = self.look();
            self.core.set_items(items);
        }
    }

    fn reset_scroll(&self) {
        self.ui.global::<Focus>().set_scroll_y(0.0);
    }

    // ----- Screens -----

    fn top(&self) -> &'static str {
        self.stack.last().copied().unwrap_or(screens::DEFAULT_HOME)
    }

    fn screen_index(&self, id: &str) -> Option<usize> {
        self.screens.iter().position(|(s, _)| *s == id)
    }

    /// Calls one screen, then runs what it asked for.
    fn run_screen(&mut self, id: &'static str, f: impl FnOnce(&mut dyn Screen, &mut Ctx)) {
        let Some(index) = self.screen_index(id) else { return };
        let mut commands = Vec::new();
        {
            let (_, screen) = &mut self.screens[index];
            let mut ctx = Ctx {
                ui: &self.ui,
                shared: &self.shared,
                screen: id,
                commands: &mut commands,
                next_id: &mut self.next_id,
            };
            f(screen.as_mut(), &mut ctx);
        }
        self.run_commands(id, commands, 0);
    }

    fn for_all_screens(&mut self, f: impl Fn(&mut dyn Screen, &mut Ctx)) {
        let ids: Vec<&'static str> = self.screens.iter().map(|(id, _)| *id).collect();
        for id in ids {
            self.run_screen(id, &f);
        }
    }

    fn run_commands(&mut self, from: &'static str, commands: Vec<Command>, round: usize) {
        if round > MAX_COMMAND_ROUNDS {
            println!("A screen asked for too many steps at once; the rest were dropped.");
            return;
        }
        let mut focus = None;
        let mut text = None;
        for command in commands {
            match command {
                Command::Send(message) => {
                    if let UiMessage::Launch { app_id } = &message {
                        // Nobody to start it: "Opening ..." would wait for ever.
                        if self.daemon_gone {
                            self.show_notice(NO_DAEMON_NOTICE);
                            continue;
                        }
                        self.launch_started(from, app_id);
                    }
                    if self.shared.offline {
                        // The sample's rows.json, as the daemon would write it.
                        self.sample_rows.apply(&message);
                    }
                    self.link.send(&message);
                }
                Command::Open { screen, view } => self.open(&screen, &view),
                Command::Close => self.close(),
                Command::Home => self.go_home(true),
                Command::Focus(id) => focus = Some(id),
                Command::PushBack(key) => self.core.push_back(from, &key),
                Command::PopBack(key) => self.core.pop_back(from, &key),
                Command::Notice(text) => self.show_notice(&text),
                Command::Capture(on) => self.captured = on.then_some(from),
                Command::RequestText(request) => text = Some(request),
                Command::CodeEntered => {
                    self.shared.visit_ok = true;
                    self.shared.startup_unlocked = true;
                }
                Command::CodeChanged(hash) => self.shared.admin_code_hash = hash,
            }
        }
        if let Some(id) = focus {
            self.refresh_focus(false);
            if self.core.focus(&id) {
                self.focus_moved();
            }
            if self.core.focused() == Some(id.as_str()) {
                self.focus_asked = true;
            }
        }
        // Last, so a screen can focus its field and ask for its text at once:
        // the keyboard returns there, and typing in place types there.
        if let Some(request) = text {
            self.request_text(from, request);
            // The keyboard takes the focus (and `open` must not move it).
            self.focus_asked = self.keyboard.is_open() || self.focus_asked;
        }
    }

    /// Opens a screen of the registry on top.
    pub fn open(&mut self, screen: &str, view: &str) {
        let Some(def) = screens::find(screen) else {
            println!("There is no screen called {screen}.");
            return;
        };
        if def.home {
            self.go_home(false);
            return;
        }
        if self.top() != def.id {
            self.stack.push(def.id);
        }
        self.reset_scroll();
        self.show_screen(def.id);
        let view = view.to_string();
        // A view opened directly keeps the first choice its `enter` focused.
        self.focus_asked = false;
        self.run_screen(def.id, |s, ctx| s.enter(ctx, &view));
        let asked = std::mem::take(&mut self.focus_asked);
        self.refresh_focus(!asked);
    }

    /// Closes the screen on top (Back with no sub-view left).
    pub fn close(&mut self) {
        if self.stack.len() <= 1 {
            return;
        }
        self.close_keyboard(None);
        self.end_typing(false);
        if self.pop_screen().is_none() {
            return;
        }
        if self.stack.len() == 1 {
            // Back on the home screen: the next visit asks for the code again.
            self.shared.visit_ok = false;
        }
        let top = self.top();
        self.reset_scroll();
        self.show_screen(top);
        // A home screen may ask for the item it had (`Screen::return_focus`).
        let back_to = self.return_focus(top);
        self.refresh_focus(back_to.is_none());
        if back_to.is_some() {
            self.focus_or_first(back_to);
        }
    }

    /// Takes the top screen off the stack: it leaves, its Back handler and a
    /// button capture it held go with it. The screen that left, if any.
    fn pop_screen(&mut self) -> Option<&'static str> {
        let leaving = self.stack.pop()?;
        self.run_screen(leaving, |s, ctx| s.leave(ctx));
        self.core.clear_back(leaving);
        if self.captured == Some(leaving) {
            self.captured = None;
        }
        Some(leaving)
    }

    /// The focus on `id`, or on the first item when there is none or it is
    /// gone (a tile removed meanwhile).
    fn focus_or_first(&mut self, id: Option<String>) {
        let moved = id.is_some_and(|id| self.core.focus(&id)) || self.core.focus_first();
        if moved {
            self.focus_moved();
        }
    }

    /// The item a home screen asks to come back to (`Screen::return_focus`);
    /// `None` for every other screen.
    fn return_focus(&mut self, screen: &'static str) -> Option<String> {
        if !screens::find(screen).is_some_and(|d| d.home) {
            return None;
        }
        let mut back = None;
        self.run_screen(screen, |s, ctx| back = s.return_focus(ctx));
        back
    }

    /// Home: every screen closes, the home screen's first item takes the
    /// focus, and (`tell`) the daemon hears `home`.
    pub fn go_home(&mut self, tell: bool) {
        self.close_keyboard(None);
        self.end_typing(false);
        while self.stack.len() > 1 {
            self.pop_screen();
        }
        // On the home screen: the next visit asks for the code again.
        self.shared.visit_ok = false;
        // Home starts from the first item: rows in most-used order re-sort now.
        self.resort_rows();
        let home = self.home_id();
        if self.stack.first() != Some(&home) {
            self.stack = vec![home];
            self.run_screen(home, |s, ctx| s.enter(ctx, ""));
        }
        self.reset_scroll();
        self.ui.global::<Nav>().set_home(home.into());
        self.show_screen(home);
        if tell {
            // Home while an app starts: the daemon closes it; home shows now.
            self.launched = None;
            self.set_opening(None);
        }
        self.refresh_focus(true);
        if tell {
            self.link.send(&UiMessage::Home);
        }
    }

    // ----- Text entry: the on-screen keyboard -----

    /// A screen asks for text. Which keyboard answers is decided here only
    /// (`keyboard::choice`).
    fn request_text(&mut self, from: &'static str, request: TextRequest) {
        // A real keyboard asked (a key typed on a field): it types in place.
        let how = if self.typing_start { KeyboardChoice::Off } else { keyboard::choice(self.shared.keyboard) };
        if how != KeyboardChoice::Tenfoot {
            self.start_typing(from, request, how);
            return;
        }
        self.end_typing(false);
        self.close_keyboard(None);
        self.keyboard_return = self.core.focused().map(str::to_owned);
        self.keyboard_owner = Some(from);
        self.keyboard.open(request);
        // Before the refresh: it puts the focus on the first key, which the
        // keyboard would then remember as the last key used.
        let start = self.keyboard.start_key();
        self.publish_keyboard();
        self.refresh_focus(false);
        if self.core.focus(&start) {
            self.focus_moved();
        }
    }

    /// Shows the keyboard's state in Slint.
    fn publish_keyboard(&self) {
        let k = self.ui.global::<KeyboardState>();
        k.set_open(self.keyboard.is_open());
        let title = self.keyboard.request().map(|r| r.title.clone()).unwrap_or_default();
        k.set_title(title.into());
        k.set_shown(self.keyboard.shown().into());
        k.set_spoken(self.keyboard.spoken().into());
        let keys: Vec<KeyData> = self
            .keyboard
            .keys()
            .into_iter()
            .map(|key| KeyData {
                id: key.id.into(),
                label: key.label.into(),
                name: key.name.into(),
                row: key.row as i32,
                x: key.x as i32,
                span: key.span as i32,
                word: key.word,
                toggle: key.toggle,
                on: key.on,
                primary: key.primary,
            })
            .collect();
        k.set_keys(slint::ModelRc::from(Rc::new(slint::VecModel::from(keys))));
    }

    /// An action while the keyboard is open (Home is handled before).
    fn keyboard_action(&mut self, action: Action) {
        self.refresh_focus(false);
        let step = match action {
            Action::Left => Some((-1, 0)),
            Action::Right => Some((1, 0)),
            Action::Up => Some((0, -1)),
            Action::Down => Some((0, 1)),
            _ => None,
        };
        if let Some((dx, dy)) = step {
            let from = self.core.focused().unwrap_or_default().to_string();
            let to = self.keyboard.neighbour(&from, dx, dy).unwrap_or_else(|| self.keyboard.start_key());
            if self.core.focus(&to) {
                self.focus_moved();
            }
            return;
        }
        match action {
            Action::Ok => self.press_key(),
            // Back closes the keyboard and keeps what was typed.
            Action::Back => self.close_keyboard(None),
            other => {
                if let Some(d) = digit_of(other) {
                    self.keyboard.type_char(char::from(b'0' + d));
                    self.publish_keyboard();
                }
            }
        }
    }

    /// OK on the focused key.
    fn press_key(&mut self) {
        let Some(id) = self.core.focused().map(str::to_owned) else { return };
        let before = self.keyboard.find(&id);
        match self.keyboard.press(&id) {
            keyboard::Outcome::Done(text) => self.close_keyboard(Some(text)),
            keyboard::Outcome::Speak => {
                let request = if self.listening { VoiceRequest::Stop } else { VoiceRequest::Start };
                self.send_voice(request);
            }
            keyboard::Outcome::None => {
                self.publish_keyboard();
                self.refresh_focus(false);
                // A page switch: the focus stays at about the same place.
                if self.keyboard.find(&id).is_none()
                    && let Some(to) = before.and_then(|k| self.keyboard.same_place(&k))
                    && self.core.focus(&to)
                {
                    self.focus_moved();
                }
            }
        }
    }

    /// Closes the keyboard and tells the screen that asked: `Some(text)` after
    /// Done, `None` after Back or Home (the text typed so far is kept).
    fn close_keyboard(&mut self, done: Option<String>) {
        let Some((request, typed)) = self.keyboard.close() else { return };
        self.publish_keyboard();
        let owner = self.keyboard_owner.take();
        let back_to = self.keyboard_return.take();
        self.focus_asked = false;
        if let Some(owner) = owner {
            let finished = done.is_some();
            let text = done.unwrap_or(typed);
            self.run_screen(owner, |s, ctx| s.text_entered(ctx, &request.key, &text, finished));
        }
        let asked = std::mem::take(&mut self.focus_asked);
        self.refresh_focus(false);
        if !asked
            && let Some(id) = back_to
            && self.core.focus(&id)
        {
            self.focus_moved();
        }
    }

    // ----- Text typed in place: no on-screen keyboard, or the system's -----

    /// Starts typing in place into the focused item: with `system` the
    /// daemon opens the system keyboard; with `off` (the remote's OK on a
    /// field) the bar says how to turn a keyboard back on.
    fn start_typing(&mut self, from: &'static str, request: TextRequest, how: KeyboardChoice) {
        self.end_typing(false);
        self.close_keyboard(None);
        let system = how == KeyboardChoice::System;
        let hint = match how {
            _ if self.typing_start => keyboard::TYPING_HINT,
            KeyboardChoice::System => keyboard::SYSTEM_HINT,
            _ => keyboard::OFF_HINT,
        };
        let field = self.core.focused().map(str::to_owned);
        self.typing = Some((from, Typing::new(request, field, system, hint)));
        if system {
            self.link.send(&UiMessage::SystemKeyboard { show: true });
        }
        self.publish_typing();
    }

    /// The focused item is the field being typed into.
    fn typing_here(&self) -> bool {
        self.typing.as_ref().is_some_and(|(_, t)| t.field.is_some() && t.field.as_deref() == self.core.focused())
    }

    /// An action while typing in place: Enter or OK ends it (done), Back
    /// stops it (keeping the text), digits type. True when it was used.
    fn typing_action(&mut self, action: Action) -> bool {
        let digit = digit_of(action).map(|d| char::from(b'0' + d));
        if self.typing.is_none() {
            // A digit on a focused field asks for its text, as a letter does.
            return digit.is_some() && self.focused_text_field() && self.type_in_place(digit);
        }
        match action {
            Action::Ok if self.typing_here() => self.end_typing(true),
            Action::Back => self.end_typing(false),
            _ if digit.is_some() && self.typing_here() => {
                self.type_in_place(digit);
            }
            _ => return false,
        }
        true
    }

    /// A character (`None`: Backspace) for the focused field. With no typing
    /// yet, the field is chosen as OK would, so its screen asks for the text,
    /// which is then typed in place. False when the field asked for nothing.
    fn type_in_place(&mut self, c: Option<char>) -> bool {
        if !self.typing_here() {
            let Some(id) = self.core.focused().map(str::to_owned) else { return false };
            if !self.focused_text_field() {
                return false;
            }
            self.typing_start = true;
            let top = self.top();
            self.run_screen(top, |s, ctx| s.select(ctx, &id));
            self.typing_start = false;
            if !self.typing_here() {
                return false;
            }
        }
        let Some((owner, typing)) = self.typing.as_mut() else { return false };
        match c {
            Some(c) => typing.type_char(c),
            None => typing.backspace(),
        }
        let (owner, key, text) = (*owner, typing.request.key.clone(), typing.text.clone());
        self.publish_typing();
        self.run_screen(owner, |s, ctx| s.text_entered(ctx, &key, &text, false));
        self.refresh_focus(false);
        self.pump();
        true
    }

    /// Ends typing in place; `done` (Enter or OK) gives the text to the screen
    /// as finished. Every change before was already given as not done.
    fn end_typing(&mut self, done: bool) {
        let Some((owner, typing)) = self.typing.take() else { return };
        if typing.system {
            self.link.send(&UiMessage::SystemKeyboard { show: false });
        }
        self.publish_typing();
        if done {
            let (key, text) = (typing.request.key, typing.text);
            self.run_screen(owner, |s, ctx| s.text_entered(ctx, &key, &text, true));
        }
    }

    fn publish_typing(&self) {
        let k = self.ui.global::<KeyboardState>();
        let typing = self.typing.as_ref().map(|(_, t)| t);
        k.set_typing(typing.is_some());
        k.set_typing_title(typing.map(|t| t.request.title.clone()).unwrap_or_default().into());
        k.set_typing_shown(typing.map(Typing::shown).unwrap_or_default().into());
        k.set_typing_spoken(typing.map(Typing::spoken).unwrap_or_default().into());
        k.set_typing_hint(typing.map(|t| t.hint).unwrap_or_default().into());
    }

    /// Text typed in place (tests): the request's key and the text.
    pub fn typing(&self) -> Option<(String, String)> {
        self.typing.as_ref().map(|(_, t)| (t.request.key.clone(), t.text.clone()))
    }

    /// Whether the on-screen keyboard is open (tests).
    pub fn keyboard_open(&self) -> bool {
        self.keyboard.is_open()
    }

    /// The text in the on-screen keyboard's field (tests).
    pub fn keyboard_text(&self) -> String {
        self.keyboard.text().to_string()
    }

    /// The on-screen keyboard itself (tests read its keys).
    pub fn keyboard(&self) -> &Keyboard {
        &self.keyboard
    }

    /// Replaces the rows, as reloading the apps does (tests and pictures).
    pub fn set_rows_for_test(&mut self, rows: Vec<data::Row>) {
        self.shared.rows = rows;
        data::show_rows(&self.ui, &self.shared.home_rows());
        self.for_all_screens(|s, ctx| s.data_changed(ctx));
    }

    /// Asks for text as the screen on top would (tests).
    pub fn request_text_for_test(&mut self, request: TextRequest) {
        let top = self.top();
        self.run_commands(top, vec![Command::RequestText(request)], 0);
    }

    // ----- Launching an app -----

    /// "Opening ..." from the moment the tile is chosen, in the skin's colours,
    /// until the daemon reports the app in front (and the window is hidden).
    fn launch_started(&mut self, from: &'static str, app_id: &str) {
        let item = self.core.focused().map(str::to_owned);
        self.launched = Some(Launched { screen: from, item, back_to_item: false, away: false });
        self.set_opening(Some(app_id));
    }

    /// Shows "Opening <name>" for this app, or takes it away.
    fn set_opening(&mut self, app_id: Option<&str>) {
        let name =
            app_id.map(|id| self.shared.find_tile(id).map(|t| t.name.clone()).unwrap_or_else(|| "your app".into()));
        self.shared.launching = app_id.map(str::to_owned);
        self.ui.global::<Nav>().set_opening(name.unwrap_or_default().into());
    }

    fn opening(&self) -> bool {
        self.shared.launching.is_some()
    }

    /// The app did not open, or it ended by itself: the focus goes back to its tile.
    fn launch_ended(&mut self) {
        if let Some(l) = &mut self.launched {
            l.back_to_item = true;
        }
        if !self.launched.as_ref().is_some_and(|l| l.away) {
            // The daemon never left home (it refused the start): back right now.
            self.set_opening(None);
            self.came_back();
        }
    }

    /// The pipe dropped or came back: a `launch` the daemon has not answered
    /// is lost (the pipe link drops what was sent without a daemon), so
    /// "Opening ..." would wait for ever. It goes, and the focus is back on
    /// the tile. If the daemon did start the app, its state on the new
    /// connection (`launching`) brings "Opening ..." back.
    fn unanswered_launch_lost(&mut self) {
        if self.launched.as_ref().is_some_and(|l| !l.away) {
            if let Some(l) = &mut self.launched {
                l.back_to_item = true;
            }
            self.set_opening(None);
            self.came_back();
        }
    }

    /// The launcher is in front again after an app: the focus goes back to
    /// the chosen tile when the app ended by itself or failed, otherwise to
    /// the home screen's first item (Home's rule). An app opened from another
    /// screen (the setup wizard's sign-in step) returns to the item that opened it.
    fn came_back(&mut self) {
        let Some(launched) = self.launched.take() else { return };
        if launched.screen != self.top() {
            self.refresh_focus(false);
            return;
        }
        let home = screens::find(launched.screen).is_some_and(|d| d.home);
        let target = if launched.back_to_item || !home { launched.item } else { None };
        let target = if home { target.or_else(|| self.return_focus(launched.screen)) } else { target };
        if home && target.is_none() {
            // Back on the first item (not on the tile just opened): rows in
            // most-used order re-sort now.
            self.resort_rows();
        }
        self.refresh_focus(false);
        // The tile may be gone (removed while the app ran): the first item.
        self.focus_or_first(target);
    }

    fn show_notice(&mut self, text: &str) {
        self.ui.global::<Nav>().set_notice(text.into());
        if self.options.manage_window {
            let weak = CURRENT.with(|c| c.borrow().clone());
            self.notice_timer.start(TimerMode::SingleShot, NOTICE_FOR, move || {
                if let Some(app) = weak.as_ref().and_then(std::rc::Weak::upgrade)
                    && let Ok(app) = app.try_borrow()
                {
                    app.ui.global::<Nav>().set_notice("".into());
                }
            });
        }
    }

    // ----- Voice to text -----

    fn send_voice(&mut self, request: VoiceRequest) {
        self.link.send(&UiMessage::Voice(request));
        // The offline link answers at once.
        self.pump();
    }

    /// Shows the voice overlay: `phase` "" hides it; "heard" and "failed" go
    /// by themselves after a few seconds.
    fn show_voice(&mut self, phase: &str, heard: &str, outcome: &str, hold: bool) {
        let v = self.ui.global::<Voice>();
        v.set_phase(phase.into());
        v.set_heard(heard.into());
        v.set_outcome(outcome.into());
        v.set_hold(hold);
        self.voice_timer.stop();
        if matches!(phase, "heard" | "failed") && self.options.manage_window {
            let weak = CURRENT.with(|c| c.borrow().clone());
            self.voice_timer.start(TimerMode::SingleShot, VOICE_RESULT_FOR, move || {
                if let Some(app) = weak.as_ref().and_then(std::rc::Weak::upgrade)
                    && let Ok(app) = app.try_borrow()
                {
                    app.ui.global::<Voice>().set_phase("".into());
                }
            });
        }
    }

    /// The daemon's microphone and recognizer.
    fn voice_state(&mut self, state: &VoiceState) {
        self.listening = matches!(state, VoiceState::Listening { .. });
        match state {
            VoiceState::Idle => self.show_voice("", "", "", false),
            VoiceState::Listening { hold } => self.show_voice("listening", "", "", *hold),
            VoiceState::Recognizing => self.show_voice("working", "", "", false),
            VoiceState::Failed { message } => self.show_voice("failed", message, "", false),
            VoiceState::Heard { text } => {
                let outcome = self.use_words(text);
                self.show_voice("heard", &for_text_field(text), &outcome, false);
            }
        }
    }

    /// What the words do: typed into the field being typed in, else a
    /// command (`launcher_core::voice::interpret`). Returns what happens, in words.
    fn use_words(&mut self, heard: &str) -> String {
        let text = for_text_field(heard);
        if self.keyboard.is_open() {
            let before = self.keyboard.text().to_string();
            if !before.is_empty() && !before.ends_with(' ') {
                self.keyboard.type_char(' ');
            }
            text.chars().for_each(|c| self.keyboard.type_char(c));
            self.publish_keyboard();
            return "Typed in. Press Done when it is right.".into();
        }
        if self.typing_here() || self.focused_text_field() {
            let typed_before = self.typing.as_ref().is_some_and(|(_, t)| !t.text.is_empty() && !t.text.ends_with(' '));
            let mut chars: Vec<char> = text.chars().collect();
            if typed_before {
                chars.insert(0, ' ');
            }
            for c in chars {
                if !self.type_in_place(Some(c)) {
                    break;
                }
            }
            return "Typed in. Press OK when it is right.".into();
        }
        let tiles: Vec<(String, String)> =
            self.shared.rows.iter().flat_map(|r| r.tiles.iter()).map(|t| (t.id.clone(), t.name.clone())).collect();
        let top = self.top();
        match interpret(&text, &tiles) {
            VoiceCommand::Open(id) => {
                let Some(tile) = self.shared.find_tile(&id).cloned() else {
                    return "Try 'open' and an app name.".into();
                };
                self.run_screen(top, |_, ctx| ctx.open_tile(&tile));
                format!("Opening {}.", tile.name)
            }
            VoiceCommand::NoSuchApp(name) => format!("There is no app called “{name}” on the home screen."),
            VoiceCommand::Home => {
                self.go_home(true);
                "Going home.".into()
            }
            VoiceCommand::Settings => {
                self.open("settings", "");
                "Opening Settings.".into()
            }
            VoiceCommand::Search(words) => {
                let said = if words.is_empty() {
                    "Opening the app list.".to_string()
                } else {
                    format!("Looking for “{words}” in the app list.")
                };
                *self.shared.voice_search.borrow_mut() = Some(words);
                self.open("settings", "code-then-add-app");
                said
            }
            VoiceCommand::Unknown => "Try 'open' and an app name.".into(),
        }
    }

    /// Whether the microphone is open, as the overlay shows it (tests).
    pub fn listening(&self) -> bool {
        self.listening
    }

    // ----- The daemon -----

    /// Handles every daemon message waiting in the inbox.
    pub fn pump(&mut self) {
        loop {
            let next = self.inbox.borrow_mut().pop_front();
            let Some(message) = next else { break };
            self.daemon(message);
        }
    }

    fn daemon(&mut self, message: DaemonMessage) {
        match &message {
            DaemonMessage::State { state } => self.session(state),
            DaemonMessage::Input { action } => {
                self.set_pointer(false);
                self.action(*action);
            }
            DaemonMessage::LaunchFailed { message, .. } => {
                self.show_notice(message);
                self.launch_ended();
            }
            DaemonMessage::AppExited { .. } => self.launch_ended(),
            DaemonMessage::Notice { message } => self.show_notice(message),
            DaemonMessage::Display { text_scale, reduce_motion, lite } => {
                self.shared.display = Display { text_scale: *text_scale, reduce_motion: *reduce_motion, lite: *lite };
                skin::apply_display(&self.ui, self.shared.display);
                self.for_all_screens(|s, ctx| s.data_changed(ctx));
            }
            DaemonMessage::Skin { shell, skin, safe } => {
                let look = match (skin, safe) {
                    (Some(s), false) => Look { skin: (**s).clone(), folder: None },
                    _ => Look::shell_default(shell),
                };
                let shell_changed = *shell != self.shared.home && screens::find(shell).is_some_and(|d| d.home);
                self.shared.safe_theme = *safe;
                self.ui.global::<Nav>().set_safe_theme(*safe);
                self.set_look(look);
                if shell_changed {
                    self.shared.home = shell.clone();
                    let on_home = self.stack.len() == 1;
                    if on_home {
                        self.stack.clear();
                    }
                    let home = self.home_id();
                    if on_home {
                        self.go_home(false);
                    } else if let Some(bottom) = self.stack.first_mut() {
                        *bottom = home;
                        // The new home is under another screen: it draws itself now.
                        self.run_screen(home, |s, ctx| s.data_changed(ctx));
                    }
                }
            }
            DaemonMessage::ThemeReset { .. } => {
                let look = Look::shell_default(&self.shared.home);
                self.shared.safe_theme = true;
                self.set_look(look);
            }
            DaemonMessage::AdminMenu => self.open("settings", ""),
            DaemonMessage::ConfigChanged { .. } => {
                if let Some(c) = self.paths.as_ref().and_then(|p| p.load_config().ok()) {
                    self.shared.admin_code_hash = c.admin_code_hash;
                }
                self.read_rows(false);
                // A new town or unit: the forecast now, not at the next half hour
                // (`refresh` asks only when the place or unit changed, or it is due).
                self.refresh_weather();
            }
            DaemonMessage::InputMap { remapped_keys } => self.keys.set_remapped(remapped_keys),
            DaemonMessage::Running { app_ids, .. } => {
                for row in &mut self.shared.rows {
                    for tile in &mut row.tiles {
                        tile.running = app_ids.contains(&tile.id);
                    }
                }
                data::show_rows(&self.ui, &self.shared.home_rows());
                self.for_all_screens(|s, ctx| s.data_changed(ctx));
            }
            DaemonMessage::Usb { drives } => {
                self.ui.global::<crate::HomeData>().set_usb(!drives.is_empty());
            }
            DaemonMessage::Network { status } => {
                let was_online = self.shared.network.as_ref().is_some_and(|n| n.internet);
                self.shared.network = Some(status.clone());
                data::show_network(&self.ui, Some(status));
                self.show_weather();
                // Back online with no forecast yet: ask now, not in up to 30 minutes.
                if status.internet && !was_online && self.shared.weather.is_none() {
                    self.refresh_weather();
                }
            }
            DaemonMessage::UiSettings {
                on_screen_keyboard,
                home_widgets,
                code_asks,
                show_now_playing,
                screen_mode,
            } => {
                self.shared.keyboard = *on_screen_keyboard;
                self.shared.screen_mode = *screen_mode;
                // An install from before the choice existed is told once
                // (Saturday item 1); Setup asks a new one in its start-up step.
                if screen_mode.is_none() && !self.options.setup {
                    self.link.send(&UiMessage::ScreenMode { mode: launcher_core::config::ScreenMode::SharedPc });
                    self.show_notice(
                        "New: Tenfoot can keep itself in front, like a TV box. Choose it in Settings, General.",
                    );
                }
                self.shared.home_widgets = home_widgets.clone();
                self.shared.code_asks = *code_asks;
                self.shared.show_now_playing = *show_now_playing;
                self.show_now_playing();
                self.for_all_screens(|s, ctx| s.data_changed(ctx));
                // config.json could not be read at the start: the daemon's word decides.
                self.lock_at_startup();
            }
            DaemonMessage::ShellSettings { options, skins } => {
                self.shared.shell_options = options.clone();
                self.shared.shell_skins = skins.clone();
                self.for_all_screens(|s, ctx| s.data_changed(ctx));
            }
            DaemonMessage::NowPlaying { session } => {
                let now = data::now_unix_ms();
                self.shared.now_playing = session.clone().map(|s| data::anchor_position(s, now));
                self.show_now_playing();
                self.for_all_screens(|s, ctx| s.data_changed(ctx));
            }
            DaemonMessage::VoiceStatus { status } => self.shared.voice = Some(status.clone()),
            DaemonMessage::UpdateStatus { status } => {
                // A downloaded update is told once per version (Saturday item 12);
                // nothing installs until the person chooses it in Updates.
                if let launcher_core::protocol::UpdateState::Ready { version } = &status.state
                    && self.update_told.as_deref() != Some(version.as_str())
                {
                    self.update_told = Some(version.clone());
                    self.show_notice(&format!("Tenfoot {version} is ready. Install it in Settings, Updates."));
                }
                self.shared.update = Some(status.clone());
            }
            DaemonMessage::Voice { state } => self.voice_state(state),
            _ => {}
        }
        self.for_all_screens(|s, ctx| s.message(ctx, &message));
        self.refresh_focus(false);
        // A new text size, skin or rows can move the focused item below the
        // fold without the focus moving: scroll it back on screen.
        self.keep_in_view();
    }

    fn session(&mut self, state: &SessionState) {
        // The heartbeat follows the session, not the window (the Wyse restart-loop fix).
        let app_in_front = matches!(state, SessionState::App { .. });
        self.link.set_heartbeat(!app_in_front);
        match state {
            SessionState::Launching { app_id } => {
                if let Some(l) = &mut self.launched {
                    l.away = true;
                } else {
                    // Started from elsewhere (launcherctl, autolaunch): still "Opening ...".
                    self.launched = Some(Launched { screen: self.top(), item: None, back_to_item: false, away: true });
                }
                self.set_opening(Some(app_id));
            }
            // Plan §3.3: hidden while an app runs, which frees memory. "Opening ..."
            // stays drawn underneath, so the last frame is never an empty one.
            SessionState::App { .. } => {
                if let Some(l) = &mut self.launched {
                    l.away = true;
                }
                if self.visible {
                    self.visible = false;
                    if self.options.manage_window {
                        let _ = self.ui.hide();
                        crate::platform::trim_memory();
                    }
                }
            }
            // On the way back (`returning`) the home screen is drawn and shown
            // straight away, before the daemon shows the window at `home`: a
            // window shown by the daemon before Slint has drawn into it again
            // could flash an empty frame.
            SessionState::Returning | SessionState::Home | SessionState::Booting => {
                if self.launched.as_ref().is_some_and(|l| l.away) {
                    self.set_opening(None);
                    self.came_back();
                } else if !matches!(state, SessionState::Booting) && self.launched.is_none() {
                    self.set_opening(None);
                }
                if !self.visible && !matches!(state, SessionState::Booting) {
                    self.visible = true;
                    if self.options.manage_window {
                        let _ = self.ui.show();
                    }
                    self.refresh_weather();
                }
            }
        }
    }

    /// Whether the window is shown (false while an app is in front).
    pub fn visible(&self) -> bool {
        self.visible
    }

    // ----- For tests, screenshots and the shell -----

    pub fn ui(&self) -> &AppWindow {
        &self.ui
    }

    pub fn focused(&self) -> Option<String> {
        self.core.focused().map(str::to_owned)
    }

    pub fn items(&self) -> Vec<Item> {
        self.core.items().to_vec()
    }

    pub fn current_screen(&self) -> &'static str {
        self.top()
    }

    pub fn home_screen(&self) -> &'static str {
        self.home_id()
    }

    pub fn sent(&self) -> Vec<UiMessage> {
        self.link.sent()
    }

    /// Input capture for the screen on top, as its `Ctx::capture_input` does.
    pub fn capture_input(&mut self, on: bool) {
        let top = self.top();
        self.run_commands(top, vec![Command::Capture(on)], 0);
    }

    /// A message to the daemon, as a screen's `Ctx::send` does (a launch also
    /// shows "Opening ...").
    pub fn send(&mut self, message: UiMessage) {
        let top = self.top();
        self.run_commands(top, vec![Command::Send(message)], 0);
        self.refresh_focus(false);
        self.pump();
    }

    pub fn pointer(&self) -> bool {
        self.core.pointer()
    }

    /// Whether the link is sending the heartbeat.
    pub fn heartbeat(&self) -> bool {
        self.link.heartbeat()
    }

    /// A message from the daemon, as if it came down the pipe.
    pub fn receive(&mut self, message: DaemonMessage) {
        self.inbox.borrow_mut().push_back(message);
        self.pump();
    }

    /// Puts the focus on one item, as `focus_item` does for a screen.
    pub fn focus(&mut self, id: &str) -> bool {
        self.refresh_focus(false);
        let moved = self.core.focus(id);
        if moved {
            self.focus_moved();
        }
        moved
    }

    /// Shows one screen at one view, as if the viewer had gone there, with the
    /// home screen of `home` underneath.
    pub fn show_view(&mut self, screen: &str, view: &str) {
        self.go_home(false);
        if screens::find(screen).is_some_and(|d| !d.home) {
            self.open(screen, view);
        } else if !view.is_empty() && self.home_id() == screen {
            // A home screen's own view (the now-playing card's samples).
            let home = self.home_id();
            self.run_screen(home, |s, ctx| s.enter(ctx, view));
            self.refresh_focus(true);
        }
        // The answers to what the screen sent on opening (a network scan), as
        // the next turn of the event loop would handle them.
        self.pump();
    }

    /// Switches the home screen to another shell (as a `skin` message does).
    pub fn set_home(&mut self, shell: &str) {
        self.inbox.borrow_mut().push_back(DaemonMessage::Skin { shell: shell.into(), skin: None, safe: false });
        self.pump();
    }

    /// Changes Lite mode, reduced motion and the owner's text size.
    pub fn set_display(&mut self, display: Display) {
        self.inbox.borrow_mut().push_back(DaemonMessage::Display {
            text_scale: display.text_scale,
            reduce_motion: display.reduce_motion,
            lite: display.lite,
        });
        self.pump();
    }
}

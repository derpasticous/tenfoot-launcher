//! Settings (launcher/ui/src/settings/Settings.tsx and general/): opens behind
//! the 4-digit code, then lists the sections. General holds start-up
//! (feature B), the screen, the weather, how each app fills the screen
//! (feature C) and TV-only mode (feature D). Every change goes to the daemon
//! as a message; nothing here starts a program or writes a file (rule 1).
//!
//! The list also holds the on-screen keyboard choice (config.json
//! `onScreenKeyboard`), one press down from the top, so a keyboard turned off
//! by mistake can be turned back on with only the remote. "Home screen
//! widgets" turns the home screen's widgets on or off and moves them between
//! the shell's slots (`core::widgets`). Both are stored by the daemon
//! (`uiSettings`), like the text size.
//!
//! "Settings code" (`code-asks`) holds the code's five switches (config.json
//! `codeAsks`: what asks for the code), and changing or removing the code.
//! It always asks for the code first, so turning a switch off, changing the
//! code and removing it always ask. Whether anything asks is never decided
//! here: `Ctx::needs_code` (the gate in `launcher_core::admin`) decides.
//!
//! Views: "code", "list", "general", "widgets", "code-asks", "voice"
//! (`voice.rs`), "updates" (`updates.rs`), "computer" (`computer.rs`). The start ("")
//! asks for the code when the gate says Settings asks; "code-then-<screen>"
//! opens that screen once the code is right (the home screen's Themes, Add
//! an app and setup tiles, through `Ctx::open_guarded`).

mod code;
mod computer;
mod general;
mod updates;
mod voice;
mod widgets;

use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use launcher_core::apps::{AppEntry, FullscreenMode};
use launcher_core::protocol::{
    Action, AutolaunchRequest, AutolaunchStatus, CheckItem, DaemonMessage, Place, ShellModeRequest, ShellModeStatus,
    UiMessage, WeatherRequest,
};
use launcher_core::weather::UiWeather;
use slint::{ComponentHandle, ModelRc, Timer, TimerMode, VecModel};

use launcher_core::admin::CodeAsks;
use launcher_core::config::{HomeWidgets, ScreenMode, snap_text_scale, step_text_scale};
use launcher_core::protocol::SetupRequest;

use super::{Ctx, Guarded, Screen, TextMode, TextRequest};
use crate::core::input::digit_of;
use crate::core::keyboard;
use crate::core::widgets::{Layout, WIDGETS, shell_slots};
use crate::{AppModeData, CheckData, ChoiceData, PlaceData, SettingsState, WidgetData};

pub const VIEWS: &[&str] =
    &["code", "list", "general", "widgets", CODE_ASKS, voice::VIEW, updates::VIEW, updates::NOTES_VIEW, computer::VIEW];

const CODE_LENGTH: usize = 4;
/// TV-only mode is offered after a week of everyday use.
const SHELL_MODE_AFTER_DAYS: u64 = 7;
const DAY_SECS: u64 = 24 * 60 * 60;
const FULLSCREEN_MODES: [&str; 4] = ["auto", "sendF11", "maximiseOnly", "off"];
const GENERAL: &str = "general";
const WIDGETS_VIEW: &str = "widgets";
/// "Show what's playing" in the widgets view (config.json `showNowPlaying`).
pub const NOW_PLAYING: &str = "widgets-now-playing";
/// The settings code's section (what asks for it, changing and removing it).
const CODE_ASKS: &str = "code-asks";
/// The Back handler of the code view when it was opened from inside Settings.
const CODE_VIEW: &str = "code";
const TOWN_FIELD: &str = "general-weather-name";
const TYPE_THE_CODE: &str = "Type the 4-digit settings code with the number buttons.";

pub fn make() -> Box<dyn Screen> {
    Box::new(Settings::default())
}

/// What the code view is asking for.
#[derive(Clone, Debug, Default, PartialEq)]
enum CodeFor {
    /// The settings code, to open Settings (and `then_open` after it).
    #[default]
    Open,
    /// The settings code, to open its own section (always asks).
    Section,
    /// A new code, then the same again.
    NewFirst,
    NewAgain(String),
}

/// Where Cancel and Back go from the code view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum CodeReturn {
    /// Settings was opened behind the code: Cancel closes it.
    #[default]
    Close,
    List,
    Section,
}

/// A code change on its way to the daemon (`setup {id}`).
#[derive(Clone, Debug, PartialEq)]
enum Saving {
    Code(u64, String),
    Removal(u64),
}

#[derive(Default)]
struct Settings {
    /// This computer (`computer.rs`): Setup's component rows, without Skip.
    computer: computer::Computer,
    typed: String,
    code_for: CodeFor,
    code_return: CodeReturn,
    saving: Option<Saving>,
    code_status: String,
    /// The switches as last chosen here, shown until the daemon confirms them.
    asks: Option<CodeAsks>,
    /// The screen to open once the code is right ("code-then-<screen>":
    /// the home screen's Themes, Add an app and setup tiles).
    then_open: Option<(&'static str, String)>,
    /// The last word from the Widgets view ("The clock is now ...").
    widgets_status: String,
    // ----- General -----
    autolaunch: Option<AutolaunchStatus>,
    shell: Option<ShellModeStatus>,
    /// When a pending "keep these changes?" runs out.
    deadline: Option<Instant>,
    countdown: Option<Timer>,
    checks: Option<Vec<CheckItem>>,
    town: String,
    places: Vec<Place>,
    /// A town search is out: its failure comes back as a notice, shown in the
    /// weather status (not only as a general notice).
    searching: bool,
    unit: Option<String>,
    apps: Option<Vec<AppEntry>>,
}

fn state<'a>(ctx: &'a Ctx) -> SettingsState<'a> {
    ctx.ui.global::<SettingsState>()
}

fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(items)))
}

/// The text size as the stepper shows it ("1.25×").
pub fn text_size_words(scale: f64) -> String {
    let s = snap_text_scale(scale);
    if s == 1.0 { "1× (the usual size)".into() } else { format!("{s}×") }
}

fn mode_name(mode: FullscreenMode) -> String {
    serde_json::to_value(mode).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_else(|| "auto".into())
}

fn mode_from(name: &str) -> Option<FullscreenMode> {
    serde_json::from_value(serde_json::Value::String(name.into())).ok()
}

/// "general-fullscreen-<app id>-<mode>" -> (app id, mode). App ids may hold `-`.
fn fullscreen_choice(item: &str) -> Option<(&str, &str)> {
    let rest = item.strip_prefix("general-fullscreen-")?;
    FULLSCREEN_MODES.iter().find_map(|m| rest.strip_suffix(m)?.strip_suffix('-').map(|id| (id, *m)))
}

/// The apps of the browser preview (core/tauriLink.ts `previewApps`).
fn sample_apps() -> Vec<AppEntry> {
    let json = r#"[
        {"schema":1,"id":"stremio","name":"Stremio","launch":{"kind":"program","command":"stremio.exe"}},
        {"schema":1,"id":"youtube","name":"YouTube","launch":{"kind":"website","url":"https://www.youtube.com/tv"},"fullscreen":"sendF11"}
    ]"#;
    serde_json::from_str(json).expect("the preview apps are valid app files")
}

/// Days since the first run (config.json `firstRunAt`); 0 when unknown.
fn days_of_use() -> u64 {
    let first =
        launcher_core::config::ConfigPaths::from_env().and_then(|p| p.load_config().ok()).and_then(|c| c.first_run_at);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    first.map(|f| now.saturating_sub(f) / DAY_SECS).unwrap_or(0)
}

impl Settings {
    fn show(&self, ctx: &Ctx, view: &str) {
        let s = state(ctx);
        s.set_view(view.into());
        s.set_typed(self.typed.len() as i32);
        let prompt = match self.code_for {
            CodeFor::Open | CodeFor::Section => TYPE_THE_CODE,
            CodeFor::NewFirst => "Choose a new 4-digit code and type it with the number buttons.",
            CodeFor::NewAgain(_) => "Type the new code again.",
        };
        s.set_code_prompt(prompt.into());
    }

    // ----- Voice (voice.rs) -----

    fn open_voice(&mut self, ctx: &mut Ctx) {
        voice::open(ctx);
        self.show(ctx, voice::VIEW);
        ctx.push_back(voice::VIEW);
        ctx.focus_item("settings-back");
    }

    fn leave_voice(&mut self, ctx: &mut Ctx) {
        ctx.pop_back(voice::VIEW);
        self.show(ctx, "list");
        ctx.focus_item("settings-voice");
    }

    // ----- Updates (updates.rs) -----

    fn open_updates(&mut self, ctx: &mut Ctx) {
        updates::open(ctx);
        self.show(ctx, updates::VIEW);
        ctx.push_back(updates::VIEW);
        ctx.focus_item("settings-back");
    }

    fn leave_updates(&mut self, ctx: &mut Ctx) {
        ctx.pop_back(updates::VIEW);
        self.show(ctx, "list");
        ctx.focus_item("settings-updates");
    }

    // ----- This computer (computer.rs) -----

    fn open_computer(&mut self, ctx: &mut Ctx) {
        self.computer.open(ctx);
        self.show(ctx, computer::VIEW);
        ctx.push_back(computer::VIEW);
        ctx.focus_item("settings-back");
    }

    fn leave_computer(&mut self, ctx: &mut Ctx) {
        ctx.pop_back(computer::VIEW);
        self.show(ctx, "list");
        ctx.focus_item("settings-computer");
    }

    fn open_whats_new(&mut self, ctx: &mut Ctx) {
        updates::show(ctx);
        self.show(ctx, updates::NOTES_VIEW);
        ctx.push_back(updates::NOTES_VIEW);
        ctx.focus_item("settings-back");
    }

    fn leave_whats_new(&mut self, ctx: &mut Ctx) {
        ctx.pop_back(updates::NOTES_VIEW);
        self.show(ctx, updates::VIEW);
        ctx.focus_item("updates-whats-new");
    }
}

impl Screen for Settings {
    fn enter(&mut self, ctx: &mut Ctx, view: &str) {
        self.typed.clear();
        self.countdown = None;
        self.code_for = CodeFor::Open;
        self.code_return = CodeReturn::Close;
        self.code_status.clear();
        self.asks = None;
        state(ctx).set_message("".into());
        // "code-then-<screen>[/<view>]": the home screen's tiles (and the tile
        // menu), when the gate asked.
        self.then_open = view.strip_prefix("code-then-").and_then(|rest| {
            let (screen, view) = rest.split_once('/').unwrap_or((rest, ""));
            super::find(screen).map(|d| (d.id, view.to_string()))
        });
        self.show_keyboard(ctx);
        self.show_look(ctx);
        updates::show(ctx);
        match view {
            "list" => self.show(ctx, "list"),
            GENERAL => self.open_general(ctx),
            WIDGETS_VIEW => self.open_widgets(ctx),
            CODE_ASKS => self.open_section(ctx),
            voice::VIEW => self.open_voice(ctx),
            updates::VIEW => self.open_updates(ctx),
            updates::NOTES_VIEW => {
                self.open_updates(ctx);
                self.open_whats_new(ctx);
            }
            computer::VIEW => self.open_computer(ctx),
            "code" => self.show(ctx, "code"),
            _ if self.then_open.is_some() => self.show(ctx, "code"),
            // The gate decides (`codeAsks.settings`; no code set: nothing asks).
            _ if !ctx.needs_code(Guarded::Settings) => self.unlock(ctx),
            _ => self.show(ctx, "code"),
        }
    }

    fn leave(&mut self, _ctx: &mut Ctx) {
        self.countdown = None;
        self.typed.clear();
    }

    fn select(&mut self, ctx: &mut Ctx, item: &str) {
        if let Some(d) = item.strip_prefix("code-").and_then(|d| d.chars().next()).filter(char::is_ascii_digit) {
            self.type_digit(ctx, d);
            return;
        }
        let view = state(ctx).get_view();
        match item {
            "code-cancel" => self.leave_code(ctx),
            "settings-close" => ctx.close(),
            "code-delete" => {
                self.typed.pop();
                self.show(ctx, "code");
            }
            "settings-general" => self.open_general(ctx),
            "settings-widgets" => self.open_widgets(ctx),
            "settings-code" => self.enter_section(ctx),
            "settings-back" if view == WIDGETS_VIEW => self.leave_widgets(ctx),
            "settings-back" if view == CODE_ASKS => self.leave_section(ctx),
            "settings-voice" => self.open_voice(ctx),
            "settings-back" if view == voice::VIEW => self.leave_voice(ctx),
            _ if item.starts_with("voice-") && voice::select(ctx, item) => {}
            "settings-updates" => self.open_updates(ctx),
            "settings-back" if view == updates::VIEW => self.leave_updates(ctx),
            "updates-whats-new" => self.open_whats_new(ctx),
            "settings-computer" => self.open_computer(ctx),
            "settings-back" if view == computer::VIEW => self.leave_computer(ctx),
            _ if view == computer::VIEW && self.computer.select(ctx, item) => {}
            "settings-back" if view == updates::NOTES_VIEW => self.leave_whats_new(ctx),
            // A line of the notes: it takes the focus only so the remote scrolls.
            _ if item.starts_with("whatsnew-") => {}
            _ if item.starts_with("updates-") && updates::select(ctx, item) => {}
            "settings-network" => ctx.open("network", ""),
            "settings-buttons" => ctx.open("buttons", ""),
            "settings-icons" => ctx.open("icons", ""),
            "settings-themes" => self.open_guarded(ctx, Guarded::Look, "themes"),
            "settings-setup" => self.open_guarded(ctx, Guarded::Setup, "setup"),
            _ if item.starts_with("widgets-") => self.widgets_select(ctx, item),
            _ if view == CODE_ASKS => self.code_section_select(ctx, item),
            _ => {
                if let Some(value) = item.strip_prefix("settings-keyboard-") {
                    self.choose_keyboard(ctx, value);
                } else {
                    self.general_select(ctx, item);
                }
            }
        }
    }

    fn back(&mut self, ctx: &mut Ctx, key: &str) {
        match key {
            GENERAL => self.leave_general(ctx),
            WIDGETS_VIEW => self.leave_widgets(ctx),
            CODE_ASKS => self.leave_section(ctx),
            CODE_VIEW => self.leave_code(ctx),
            voice::VIEW => self.leave_voice(ctx),
            updates::VIEW => self.leave_updates(ctx),
            updates::NOTES_VIEW => self.leave_whats_new(ctx),
            computer::VIEW => self.leave_computer(ctx),
            _ => {}
        }
    }

    fn action(&mut self, ctx: &mut Ctx, action: Action) {
        // Digits type the code; in the town field the core types them in place.
        if let Some(d) = digit_of(action)
            && state(ctx).get_view() == "code"
        {
            self.type_digit(ctx, char::from(b'0' + d));
        }
    }

    /// The town, from the core (`request_text`): shown as it is typed; Done
    /// (or Enter) looks the place up at once.
    fn text_entered(&mut self, ctx: &mut Ctx, key: &str, text: &str, done: bool) {
        if key != TOWN_FIELD {
            return;
        }
        self.town = text.to_string();
        self.show_town(ctx);
        if done {
            self.search(ctx);
        }
    }

    fn message(&mut self, ctx: &mut Ctx, message: &DaemonMessage) {
        self.computer.message(ctx, message);
        match message {
            DaemonMessage::Autolaunch { status } => {
                self.autolaunch = Some(status.clone());
                self.show_autolaunch(ctx);
            }
            DaemonMessage::ShellMode { status } => {
                let was_pending = matches!(self.shell, Some(ShellModeStatus::PendingConfirm { .. }));
                self.deadline = match status {
                    ShellModeStatus::PendingConfirm { seconds_left, .. } => {
                        Some(Instant::now() + Duration::from_secs(u64::from(*seconds_left)))
                    }
                    _ => None,
                };
                self.shell = Some(status.clone());
                self.show_shell(ctx);
                let on_general = state(ctx).get_view() == GENERAL && ctx.screen_id() == "settings";
                if on_general {
                    self.run_countdown(ctx);
                    if self.deadline.is_some() && !was_pending {
                        ctx.focus_item("general-shell-keep");
                    }
                }
            }
            DaemonMessage::SelfCheck { items } => {
                self.checks = Some(items.clone());
                self.show_shell(ctx);
            }
            DaemonMessage::VoiceStatus { .. } => voice::show(ctx),
            DaemonMessage::UpdateStatus { .. } => updates::show(ctx),
            DaemonMessage::WeatherPlaces { places } => {
                self.searching = false;
                self.places = places.clone();
                self.show_town(ctx);
                let status = if places.is_empty() {
                    "No place with that name was found. Try just the town name."
                } else {
                    "Choose your place."
                };
                state(ctx).set_weather_status(status.into());
            }
            DaemonMessage::Notice { message }
                if self.searching && message.starts_with(launcher_core::weather::SEARCH_FAILED) =>
            {
                self.searching = false;
                state(ctx).set_weather_status(message.as_str().into());
            }
            DaemonMessage::SetupReply { id, ok, .. } => self.code_saved(ctx, *id, *ok),
            DaemonMessage::UiSettings { code_asks, .. } if self.asks == Some(*code_asks) => self.asks = None,
            _ => {}
        }
    }

    fn data_changed(&mut self, ctx: &mut Ctx) {
        let mode = match ctx.shared.screen_mode.unwrap_or_default() {
            ScreenMode::SharedPc => "sharedPc",
            ScreenMode::TvBox => "tvBox",
        };
        state(ctx).set_screen_mode(mode.into());
        self.show_display(ctx);
        self.show_weather(ctx);
        self.show_keyboard(ctx);
        self.show_look(ctx);
        updates::show(ctx);
        self.show_widgets(ctx);
        self.show_code_asks(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fullscreen_ids_split_on_the_mode() {
        assert_eq!(fullscreen_choice("general-fullscreen-my-app-sendF11"), Some(("my-app", "sendF11")));
        assert_eq!(fullscreen_choice("general-fullscreen-tv-off"), Some(("tv", "off")));
        assert_eq!(fullscreen_choice("general-fullscreen-tv"), None);
    }

    #[test]
    fn modes_round_trip() {
        for m in FULLSCREEN_MODES {
            assert_eq!(mode_name(mode_from(m).expect(m)), m);
        }
    }

    #[test]
    fn text_sizes_in_words() {
        assert_eq!(text_size_words(1.0), "1× (the usual size)");
        assert_eq!(text_size_words(1.3), "1.25×");
        assert_eq!(text_size_words(2.0), "2×");
        assert_eq!(text_size_words(0.7), "0.75×");
    }

    #[test]
    fn sample_apps_parse() {
        assert_eq!(sample_apps().len(), 2);
    }
}

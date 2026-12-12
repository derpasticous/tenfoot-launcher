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

mod computer;
mod updates;
mod voice;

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

    /// The list, open (the code was right, or nothing asks for it).
    fn unlock(&mut self, ctx: &mut Ctx) {
        self.typed.clear();
        state(ctx).set_message("".into());
        self.show(ctx, "list");
        if let Some((screen, view)) = self.then_open.take() {
            // The tile menu or Add a row from a home screen: Settings was only the code on
            // the way, so Back (and Remove) from the tile go home, not here.
            if super::icons::opened_from_home(&view) {
                ctx.close();
            }
            ctx.open(screen, &view);
        }
    }

    /// Asks for the code (`what` it is for), unless the gate says it need not.
    fn ask(&mut self, ctx: &mut Ctx, code_for: CodeFor, back_to: CodeReturn) {
        self.typed.clear();
        self.code_for = code_for;
        self.code_return = back_to;
        state(ctx).set_message("".into());
        self.show(ctx, "code");
        if back_to != CodeReturn::Close {
            ctx.push_back(CODE_VIEW);
        }
        ctx.focus_item("code-1");
    }

    /// Opens `screen` from the list, asking for the code first when `what` asks.
    fn open_guarded(&mut self, ctx: &mut Ctx, what: Guarded, screen: &'static str) {
        if ctx.needs_code(what) {
            self.then_open = Some((screen, String::new()));
            self.ask(ctx, CodeFor::Open, CodeReturn::List);
        } else {
            ctx.open(screen, "");
        }
    }

    /// Cancel or Back on the code view.
    fn leave_code(&mut self, ctx: &mut Ctx) {
        self.typed.clear();
        self.then_open = None;
        state(ctx).set_message("".into());
        match self.code_return {
            CodeReturn::Close => ctx.close(),
            CodeReturn::List => {
                ctx.pop_back(CODE_VIEW);
                self.show(ctx, "list");
                ctx.focus_item("settings-general");
            }
            CodeReturn::Section => {
                ctx.pop_back(CODE_VIEW);
                self.open_section(ctx);
            }
        }
    }

    fn type_digit(&mut self, ctx: &mut Ctx, digit: char) {
        if self.typed.len() >= CODE_LENGTH || self.saving.is_some() {
            return;
        }
        self.typed.push(digit);
        state(ctx).set_message("".into());
        if self.typed.len() < CODE_LENGTH {
            self.show(ctx, "code");
            return;
        }
        let typed = std::mem::take(&mut self.typed);
        match self.code_for.clone() {
            CodeFor::Open | CodeFor::Section if ctx.code_is_right(&typed) => {
                ctx.code_entered();
                if self.code_return != CodeReturn::Close {
                    ctx.pop_back(CODE_VIEW);
                }
                if self.code_for == CodeFor::Section {
                    self.open_section(ctx);
                } else if self.then_open.is_some() {
                    self.unlock(ctx);
                } else {
                    self.unlock(ctx);
                    ctx.focus_item("settings-general");
                }
            }
            CodeFor::Open | CodeFor::Section => {
                state(ctx).set_message("That code is not right. Please try again.".into());
                self.show(ctx, "code");
            }
            CodeFor::NewFirst => {
                self.code_for = CodeFor::NewAgain(typed);
                self.show(ctx, "code");
            }
            CodeFor::NewAgain(first) if first == typed => {
                let id = ctx.setup(SetupRequest::SetAdminCode { code: typed.clone() });
                self.saving = Some(Saving::Code(id, typed));
                self.code_status = "Saving the new code…".into();
                ctx.pop_back(CODE_VIEW);
                self.open_section(ctx);
            }
            CodeFor::NewAgain(_) => {
                self.code_for = CodeFor::NewFirst;
                state(ctx).set_message("The two codes were different. Please choose your code again.".into());
                self.show(ctx, "code");
            }
        }
    }

    // ----- The settings code's section -----

    /// The switches as shown: the last choice made here, else the daemon's.
    fn asks(&self, ctx: &Ctx) -> CodeAsks {
        self.asks.unwrap_or(ctx.shared.code_asks)
    }

    fn show_code_asks(&self, ctx: &Ctx) {
        let s = state(ctx);
        let a = self.asks(ctx);
        s.set_code_set(ctx.shared.admin_code_hash.is_some());
        s.set_asks_settings(a.settings);
        s.set_asks_adding_apps(a.adding_apps);
        s.set_asks_wifi_changes(a.wifi_changes);
        s.set_asks_look(a.look);
        s.set_asks_on_startup(a.on_startup);
        s.set_code_status(self.code_status.as_str().into());
    }

    /// The section itself is behind the code (always, when one is set).
    fn enter_section(&mut self, ctx: &mut Ctx) {
        self.code_status.clear();
        if ctx.needs_code(Guarded::CodeSettings) {
            self.ask(ctx, CodeFor::Section, CodeReturn::List);
        } else {
            self.open_section(ctx);
        }
    }

    fn open_section(&mut self, ctx: &mut Ctx) {
        self.show_code_asks(ctx);
        self.show(ctx, CODE_ASKS);
        ctx.push_back(CODE_ASKS);
        ctx.focus_item("settings-back");
    }

    fn leave_section(&mut self, ctx: &mut Ctx) {
        ctx.pop_back(CODE_ASKS);
        self.show(ctx, "list");
        ctx.focus_item("settings-code");
    }

    /// Turns one switch on or off and tells the daemon. Only reachable behind
    /// the code, so turning one off has asked for it.
    fn flip(&mut self, ctx: &mut Ctx, which: &str) {
        let mut a = self.asks(ctx);
        let switch = match which {
            "settings" => &mut a.settings,
            "adding-apps" => &mut a.adding_apps,
            "wifi-changes" => &mut a.wifi_changes,
            "look" => &mut a.look,
            "on-startup" => &mut a.on_startup,
            _ => return,
        };
        *switch = !*switch;
        self.asks = Some(a);
        ctx.send(UiMessage::UiSettings {
            on_screen_keyboard: None,
            home_widgets: None,
            code_asks: Some(a),
            show_now_playing: None,
        });
        self.show_code_asks(ctx);
    }

    fn code_section_select(&mut self, ctx: &mut Ctx, item: &str) {
        match item {
            "code-new" => {
                self.code_status.clear();
                self.ask(ctx, CodeFor::NewFirst, CodeReturn::Section);
            }
            "code-remove" if self.saving.is_none() => {
                let id = ctx.setup(SetupRequest::ClearAdminCode);
                self.saving = Some(Saving::Removal(id));
                self.code_status = "Removing the code…".into();
                self.show_code_asks(ctx);
            }
            _ => {
                if let Some(which) = item.strip_prefix("asks-") {
                    self.flip(ctx, which);
                }
            }
        }
    }

    /// The daemon's answer to a new code or its removal.
    fn code_saved(&mut self, ctx: &mut Ctx, id: u64, ok: bool) {
        let Some(saving) = self.saving.clone() else { return };
        let (Saving::Code(want, _) | Saving::Removal(want)) = saving;
        if want != id {
            return;
        }
        self.saving = None;
        // The core takes the change after this call; until then `shared` has the old hash.
        let mut code_set = ctx.shared.admin_code_hash.is_some();
        self.code_status = match (saving, ok) {
            (Saving::Code(_, code), true) => {
                ctx.code_changed(Some(&code));
                code_set = true;
                "The new code is saved.".into()
            }
            (Saving::Removal(_), true) => {
                ctx.code_changed(None);
                code_set = false;
                "The code is removed. Nothing asks for a code now.".into()
            }
            (Saving::Code(..), false) => "The new code could not be saved. Please try again.".into(),
            (Saving::Removal(_), false) => "The code could not be removed. Please try again.".into(),
        };
        if state(ctx).get_view() == CODE_ASKS {
            self.show_code_asks(ctx);
            state(ctx).set_code_set(code_set);
            if !code_set {
                // "Remove the code" is gone: the focus goes to the button above it.
                ctx.focus_item("code-new");
            }
        }
    }

    // ----- General -----

    fn open_general(&mut self, ctx: &mut Ctx) {
        self.town.clear();
        self.places.clear();
        self.checks = None;
        let s = state(ctx);
        s.set_weather_status("".into());
        self.apps = Some(if ctx.shared.offline {
            sample_apps()
        } else {
            launcher_core::config::ConfigPaths::from_env()
                .and_then(|p| p.load_apps().ok())
                .map(|(a, _)| a)
                .unwrap_or_default()
        });
        self.show_display(ctx);
        self.show_weather(ctx);
        self.show_town(ctx);
        self.show_apps(ctx);
        self.show_shell(ctx);
        self.show_autolaunch(ctx);
        self.show(ctx, GENERAL);
        ctx.push_back(GENERAL);
        ctx.send(UiMessage::Autolaunch(AutolaunchRequest::Status));
        ctx.send(UiMessage::ShellMode(ShellModeRequest::Status));
        ctx.focus_item("settings-back");
    }

    fn leave_general(&mut self, ctx: &mut Ctx) {
        self.countdown = None;
        ctx.pop_back(GENERAL);
        self.show(ctx, "list");
        ctx.focus_item("settings-general");
    }

    // ----- The on-screen keyboard -----

    fn show_keyboard(&self, ctx: &Ctx) {
        state(ctx).set_keyboard(keyboard::value_of(ctx.shared.keyboard).into());
    }

    /// The look in use, by name: the "Look and colours" row's value.
    fn show_look(&self, ctx: &Ctx) {
        let name = launcher_core::theme::find_shell(&ctx.shared.home).map_or_else(String::new, |s| s.name);
        state(ctx).set_look_name(name.into());
    }

    fn choose_keyboard(&self, ctx: &mut Ctx, value: &str) {
        if let Some(choice) = keyboard::from_value(value) {
            state(ctx).set_keyboard(value.into());
            ctx.send(UiMessage::UiSettings {
                on_screen_keyboard: Some(choice),
                home_widgets: None,
                code_asks: None,
                show_now_playing: None,
            });
        }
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

    // ----- Home screen widgets -----

    fn open_widgets(&mut self, ctx: &mut Ctx) {
        self.widgets_status.clear();
        self.show_widgets(ctx);
        self.show(ctx, WIDGETS_VIEW);
        ctx.push_back(WIDGETS_VIEW);
        ctx.focus_item("settings-back");
    }

    fn leave_widgets(&mut self, ctx: &mut Ctx) {
        ctx.pop_back(WIDGETS_VIEW);
        self.show(ctx, "list");
        ctx.focus_item("settings-widgets");
    }

    /// The home shell's widgets as they are now (`None`: a shell without slots).
    fn layout(ctx: &Ctx) -> Option<Layout> {
        let shell = shell_slots(&ctx.shared.home)?;
        Some(Layout::resolve(shell, ctx.shared.home_widgets.get(&ctx.shared.home).map(Vec::as_slice)))
    }

    fn show_widgets(&self, ctx: &Ctx) {
        let s = state(ctx);
        let shell =
            launcher_core::theme::find_shell(&ctx.shared.home).map_or_else(|| ctx.shared.home.clone(), |s| s.name);
        let Some(layout) = Self::layout(ctx) else {
            s.set_widgets_note(format!("{shell} has no places for widgets.").into());
            s.set_widgets(model(Vec::new()));
            return;
        };
        s.set_widgets_note(
            format!("What the {shell} home screen shows, and where. Each place has its own size.").into(),
        );
        let widgets = WIDGETS
            .iter()
            .filter_map(|(id, name)| {
                let p = layout.get(id)?;
                let places = layout
                    .slots()
                    .iter()
                    .map(|slot| {
                        let there = layout.in_slot(slot.id);
                        let taken = !there.is_empty() && there != *id;
                        ChoiceData { value: slot.id.into(), label: slot.name.into(), disabled: taken }
                    })
                    .collect();
                Some(WidgetData {
                    id: (*id).into(),
                    name: (*name).into(),
                    on: p.on,
                    slot: p.slot.as_str().into(),
                    places: model(places),
                })
            })
            .collect();
        s.set_widgets(model(widgets));
        s.set_widgets_status(self.widgets_status.as_str().into());
        s.set_show_now_playing(ctx.shared.show_now_playing);
    }

    /// Turns a widget on or off, or moves it, and tells the daemon.
    fn change_widget(&mut self, ctx: &mut Ctx, change: impl FnOnce(&mut Layout) -> Result<String, String>) {
        let Some(mut layout) = Self::layout(ctx) else { return };
        match change(&mut layout) {
            Ok(said) => {
                self.widgets_status = said;
                let widgets = HomeWidgets::from([(ctx.shared.home.clone(), layout.placements().to_vec())]);
                ctx.send(UiMessage::UiSettings {
                    on_screen_keyboard: None,
                    home_widgets: Some(widgets),
                    code_asks: None,
                    show_now_playing: None,
                });
            }
            Err(why) => self.widgets_status = why,
        }
        self.show_widgets(ctx);
    }

    fn widgets_select(&mut self, ctx: &mut Ctx, item: &str) {
        // The weather's town is chosen in General (the brother looked for it here).
        if item == "widgets-weather-town" {
            ctx.pop_back(WIDGETS_VIEW);
            self.open_general(ctx);
            ctx.focus_item(TOWN_FIELD);
            return;
        }
        if item == NOW_PLAYING {
            let on = !ctx.shared.show_now_playing;
            self.widgets_status = format!("What's playing: {}.", if on { "on" } else { "off" });
            ctx.send(UiMessage::UiSettings {
                on_screen_keyboard: None,
                home_widgets: None,
                code_asks: None,
                show_now_playing: Some(on),
            });
            // The switch turns at once; the daemon's `uiSettings` confirms it.
            state(ctx).set_show_now_playing(on);
            state(ctx).set_widgets_status(self.widgets_status.as_str().into());
            return;
        }
        if let Some(widget) = item.strip_prefix("widgets-on-") {
            let Some(on) = Self::layout(ctx).and_then(|l| l.get(widget).map(|p| !p.on)) else { return };
            let name = crate::core::widgets::widget_name(widget);
            self.change_widget(ctx, |l| {
                l.set_on(widget, on)?;
                Ok(format!("{name}: {}.", if on { "on" } else { "off" }))
            });
        } else if let Some(rest) = item.strip_prefix("widgets-place-") {
            let Some((widget, slot)) =
                WIDGETS.iter().find_map(|(id, _)| Some((*id, rest.strip_prefix(id)?.strip_prefix('-')?)))
            else {
                return;
            };
            let (widget, slot) = (widget.to_string(), slot.to_string());
            self.change_widget(ctx, |l| {
                l.move_to(&widget, &slot)?;
                let place = l.slots().iter().find(|s| s.id == slot).map_or("", |s| s.name);
                Ok(format!("{} is now at: {place}.", crate::core::widgets::widget_name(&widget)))
            });
        }
    }

    fn show_display(&self, ctx: &Ctx) {
        let s = state(ctx);
        let d = ctx.shared.display;
        s.set_text_scale(text_size_words(d.text_scale).into());
        s.set_lite(d.lite);
        s.set_reduce_motion(d.reduce_motion);
    }

    fn show_weather(&self, ctx: &Ctx) {
        let weather: Option<&UiWeather> = ctx.shared.weather.as_ref();
        let s = state(ctx);
        s.set_weather_now(match weather {
            Some(w) => format!("Now showing: {}", w.place).into(),
            None => "No place chosen yet.".into(),
        });
        let unit = self.unit.clone().unwrap_or_else(|| {
            if weather.is_some_and(|w| w.unit == "C") { "celsius".into() } else { "fahrenheit".into() }
        });
        s.set_unit(unit.into());
    }

    fn show_town(&self, ctx: &Ctx) {
        let s = state(ctx);
        s.set_town(self.town.as_str().into());
        let places = self
            .places
            .iter()
            .map(|p| {
                let detail: Vec<&str> =
                    [p.region.as_str(), p.country.as_str()].into_iter().filter(|x| !x.is_empty()).collect();
                PlaceData { name: p.name.as_str().into(), detail: detail.join(", ").into() }
            })
            .collect();
        s.set_places(model(places));
    }

    fn show_apps(&self, ctx: &Ctx) {
        let s = state(ctx);
        s.set_apps_loaded(self.apps.is_some());
        let apps = self
            .apps
            .iter()
            .flatten()
            .map(|a| AppModeData {
                id: a.id.as_str().into(),
                name: a.name.as_str().into(),
                mode: mode_name(a.fullscreen).into(),
            })
            .collect();
        s.set_apps(model(apps));
    }

    fn show_autolaunch(&self, ctx: &Ctx) {
        let s = state(ctx);
        s.set_autolaunch_known(self.autolaunch.is_some());
        s.set_autolaunch_on(self.autolaunch.as_ref().is_some_and(|a| a.enabled));
        let sign_in = match self.autolaunch.as_ref().and_then(|a| a.auto_sign_in) {
            Some(true) => "This computer signs in by itself.",
            Some(false) => "This computer still asks for a password when it starts.",
            None => "",
        };
        s.set_sign_in(sign_in.into());
    }

    fn show_shell(&self, ctx: &Ctx) {
        let s = state(ctx);
        let shell = match &self.shell {
            Some(ShellModeStatus::PendingConfirm { .. }) => "pending",
            Some(ShellModeStatus::On { .. }) => "on",
            _ if ctx.shared.offline || days_of_use() < SHELL_MODE_AFTER_DAYS => "later",
            _ => "off",
        };
        s.set_shell(shell.into());
        s.set_seconds_left(self.seconds_left() as i32);
        let checks = self.checks.as_deref().unwrap_or_default();
        s.set_checked(self.checks.is_some());
        s.set_checks(model(
            checks
                .iter()
                .map(|c| CheckData {
                    ok: c.ok,
                    message: c.message.as_str().into(),
                    fix: c.how_to_fix.as_deref().unwrap_or("").into(),
                })
                .collect(),
        ));
        s.set_checks_passed(!checks.is_empty() && checks.iter().all(|c| c.ok));
    }

    fn seconds_left(&self) -> u64 {
        let Some(deadline) = self.deadline else { return 0 };
        let left = deadline.saturating_duration_since(Instant::now());
        let whole = left.as_secs() + u64::from(left.subsec_nanos() > 0);
        match &self.shell {
            Some(ShellModeStatus::PendingConfirm { seconds_left, .. }) => whole.min(u64::from(*seconds_left)),
            _ => whole,
        }
    }

    /// The countdown runs only while "keep these changes?" waits (nothing
    /// runs when nothing changes).
    fn run_countdown(&mut self, ctx: &Ctx) {
        let Some(deadline) = self.deadline else {
            self.countdown = None;
            return;
        };
        let timer = Timer::default();
        let ui = ctx.ui.as_weak();
        timer.start(TimerMode::Repeated, Duration::from_secs(1), move || {
            if let Some(ui) = ui.upgrade() {
                let left = deadline.saturating_duration_since(Instant::now());
                let whole = left.as_secs() + u64::from(left.subsec_nanos() > 0);
                let s = ui.global::<SettingsState>();
                s.set_seconds_left((whole as i32).min(s.get_seconds_left()));
            }
        });
        self.countdown = Some(timer);
    }

    fn search(&mut self, ctx: &mut Ctx) {
        let name = self.town.trim().to_string();
        let status = if name.is_empty() {
            "Type the name of a town first."
        } else {
            ctx.send(UiMessage::Weather(WeatherRequest::Search { name, country: None }));
            self.searching = true;
            "Looking…"
        };
        state(ctx).set_weather_status(status.into());
    }

    fn choose_place(&mut self, ctx: &mut Ctx, index: usize) {
        let Some(place) = self.places.get(index).cloned() else { return };
        let status = format!("The weather is now for {}.", place.name);
        ctx.send(UiMessage::Weather(WeatherRequest::Set { place }));
        self.places.clear();
        self.show_town(ctx);
        state(ctx).set_weather_status(status.into());
        ctx.focus_item("general-weather-find");
    }

    fn choose_fullscreen(&mut self, ctx: &mut Ctx, app_id: &str, mode: &str) {
        let Some(mode) = mode_from(mode) else { return };
        let Some(app) = self.apps.iter_mut().flatten().find(|a| a.id == app_id) else { return };
        app.fullscreen = mode;
        let app = Box::new(app.clone());
        ctx.send(UiMessage::SaveApp { app });
        self.show_apps(ctx);
    }

    fn general_select(&mut self, ctx: &mut Ctx, item: &str) {
        let d = ctx.shared.display;
        let display = |text_scale, reduce_motion, lite| UiMessage::Display { text_scale, reduce_motion, lite };
        match item {
            "settings-back" => self.leave_general(ctx),
            TOWN_FIELD => ctx.request_text(TextRequest {
                key: TOWN_FIELD.into(),
                mode: TextMode::Text,
                title: "Town or city".into(),
                initial: self.town.clone(),
            }),
            "general-autolaunch" => {
                let on = self.autolaunch.as_ref().is_some_and(|a| a.enabled);
                let request = if on { AutolaunchRequest::Disable } else { AutolaunchRequest::Enable };
                ctx.send(UiMessage::Autolaunch(request));
            }
            "general-signin" => ctx.send(UiMessage::Autolaunch(AutolaunchRequest::OpenSignInSettings)),
            "general-exit" => ctx.send(UiMessage::ExitToDesktop),
            "general-desktop" => ctx.send(UiMessage::GoToDesktop),
            "general-screen-sharedPc" => ctx.send(UiMessage::ScreenMode { mode: ScreenMode::SharedPc }),
            "general-screen-tvBox" => ctx.send(UiMessage::ScreenMode { mode: ScreenMode::TvBox }),
            "general-lite" => ctx.send(display(None, None, Some(!d.lite))),
            "general-motion" => ctx.send(display(None, Some(!d.reduce_motion), None)),
            "general-weather-find" => self.search(ctx),
            "general-shell-keep" => ctx.send(UiMessage::ShellMode(ShellModeRequest::Confirm)),
            "general-shell-revert" | "general-shell-off" => ctx.send(UiMessage::ShellMode(ShellModeRequest::Disable)),
            "general-shell-check" => ctx.send(UiMessage::ShellMode(ShellModeRequest::SelfCheck)),
            "general-shell-on" => ctx.send(UiMessage::ShellMode(ShellModeRequest::Enable)),
            // One step at a time; the daemon's `display` redraws every screen at once.
            "general-text-smaller" | "general-text-bigger" => {
                let scale = step_text_scale(d.text_scale, item.ends_with("bigger"));
                if scale != snap_text_scale(d.text_scale) {
                    ctx.send(display(Some(scale), None, None));
                }
            }
            _ => {
                if let Some(unit) = item.strip_prefix("general-unit-") {
                    let unit = match unit {
                        "celsius" => launcher_core::config::TemperatureUnit::Celsius,
                        "fahrenheit" => launcher_core::config::TemperatureUnit::Fahrenheit,
                        _ => return,
                    };
                    let name =
                        if unit == launcher_core::config::TemperatureUnit::Celsius { "celsius" } else { "fahrenheit" };
                    self.unit = Some(name.into());
                    state(ctx).set_unit(name.into());
                    ctx.send(UiMessage::Weather(WeatherRequest::Unit { unit }));
                } else if let Some(i) = item.strip_prefix("general-weather-place-").and_then(|i| i.parse().ok()) {
                    self.choose_place(ctx, i);
                } else if let Some((app_id, mode)) = fullscreen_choice(item) {
                    let app_id = app_id.to_string();
                    self.choose_fullscreen(ctx, &app_id, mode);
                }
            }
        }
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

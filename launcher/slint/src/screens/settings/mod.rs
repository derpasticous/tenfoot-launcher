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
//! Views: "code", "list", "general", "widgets", "voice" (`voice.rs`). The start ("") opens the list
//! straight away when no code is set yet, as React did; "code-then-themes"
//! and "code-then-add-app" open the colours screen or the app library once the
//! code is right (the home screen's Themes and Add an app tiles).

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

use launcher_core::config::HomeWidgets;

use super::{Ctx, Screen, TextMode, TextRequest};
use crate::core::input::digit_of;
use crate::core::keyboard;
use crate::core::widgets::{Layout, WIDGETS, shell_slots};
use crate::{AppModeData, CheckData, ChoiceData, PlaceData, SettingsState, WidgetData};

pub const VIEWS: &[&str] = &["code", "list", "general", "widgets", voice::VIEW];

const CODE_LENGTH: usize = 4;
/// The code in offline mode (`--sample`, tests), as the React browser preview.
const OFFLINE_CODE: &str = "1234";
/// TV-only mode is offered after a week of everyday use.
const SHELL_MODE_AFTER_DAYS: u64 = 7;
const DAY_SECS: u64 = 24 * 60 * 60;
const TEXT_SIZES: [(f64, &str); 3] = [(1.0, "1"), (1.25, "1.25"), (1.5, "1.5")];
const FULLSCREEN_MODES: [&str; 4] = ["auto", "sendF11", "maximiseOnly", "off"];
const GENERAL: &str = "general";
const WIDGETS_VIEW: &str = "widgets";
const TOWN_FIELD: &str = "general-weather-name";

pub fn make() -> Box<dyn Screen> {
    Box::new(Settings::default())
}

#[derive(Default)]
struct Settings {
    typed: String,
    /// The screen to open once the code is right ("code-then-<screen>":
    /// the home screen's Themes and Add an app tiles).
    then_open: Option<&'static str>,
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
    unit: Option<String>,
    apps: Option<Vec<AppEntry>>,
}

fn state<'a>(ctx: &'a Ctx) -> SettingsState<'a> {
    ctx.ui.global::<SettingsState>()
}

fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(items)))
}

/// The value of the text size choice nearest to the daemon's.
fn text_size_value(scale: f64) -> &'static str {
    TEXT_SIZES.iter().min_by(|a, b| (a.0 - scale).abs().total_cmp(&(b.0 - scale).abs())).map(|(_, v)| *v).unwrap_or("1")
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
    serde_json::from_str(json).unwrap_or_default()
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
    }

    fn code_is_right(&self, ctx: &Ctx) -> bool {
        if ctx.shared.offline {
            return self.typed == OFFLINE_CODE;
        }
        match &ctx.shared.admin_code_hash {
            // No code set yet (setup sets it): nothing to protect.
            None => true,
            Some(stored) => launcher_core::admin::code_matches(stored, &self.typed),
        }
    }

    fn unlock(&mut self, ctx: &mut Ctx) {
        self.typed.clear();
        state(ctx).set_message("".into());
        self.show(ctx, "list");
        if let Some(screen) = self.then_open {
            ctx.open(screen, "");
        }
    }

    fn type_digit(&mut self, ctx: &mut Ctx, digit: char) {
        if self.typed.len() >= CODE_LENGTH {
            return;
        }
        self.typed.push(digit);
        state(ctx).set_message("".into());
        if self.typed.len() < CODE_LENGTH {
            self.show(ctx, "code");
            return;
        }
        if self.code_is_right(ctx) {
            self.unlock(ctx);
        } else {
            self.typed.clear();
            state(ctx).set_message("That code is not right. Please try again.".into());
            self.show(ctx, "code");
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

    fn choose_keyboard(&self, ctx: &mut Ctx, value: &str) {
        if let Some(choice) = keyboard::from_value(value) {
            state(ctx).set_keyboard(value.into());
            ctx.send(UiMessage::UiSettings { on_screen_keyboard: Some(choice), home_widgets: None });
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
                        let label = if taken { format!("{} (taken)", slot.name) } else { slot.name.to_string() };
                        ChoiceData { value: slot.id.into(), label: label.into() }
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
    }

    /// Turns a widget on or off, or moves it, and tells the daemon.
    fn change_widget(&mut self, ctx: &mut Ctx, change: impl FnOnce(&mut Layout) -> Result<String, String>) {
        let Some(mut layout) = Self::layout(ctx) else { return };
        match change(&mut layout) {
            Ok(said) => {
                self.widgets_status = said;
                let widgets = HomeWidgets::from([(ctx.shared.home.clone(), layout.placements().to_vec())]);
                ctx.send(UiMessage::UiSettings { on_screen_keyboard: None, home_widgets: Some(widgets) });
            }
            Err(why) => self.widgets_status = why,
        }
        self.show_widgets(ctx);
    }

    fn widgets_select(&mut self, ctx: &mut Ctx, item: &str) {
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
        s.set_text_scale(text_size_value(d.text_scale).into());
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
            "general-lite" => ctx.send(display(None, None, Some(!d.lite))),
            "general-motion" => ctx.send(display(None, Some(!d.reduce_motion), None)),
            "general-weather-find" => self.search(ctx),
            "general-shell-keep" => ctx.send(UiMessage::ShellMode(ShellModeRequest::Confirm)),
            "general-shell-revert" | "general-shell-off" => ctx.send(UiMessage::ShellMode(ShellModeRequest::Disable)),
            "general-shell-check" => ctx.send(UiMessage::ShellMode(ShellModeRequest::SelfCheck)),
            "general-shell-on" => ctx.send(UiMessage::ShellMode(ShellModeRequest::Enable)),
            _ => {
                if let Some(v) = item.strip_prefix("general-text-") {
                    if let Some((scale, _)) = TEXT_SIZES.iter().find(|(_, name)| *name == v) {
                        ctx.send(display(Some(*scale), None, None));
                    }
                } else if let Some(unit) = item.strip_prefix("general-unit-") {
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
        state(ctx).set_message("".into());
        self.then_open = match view {
            "code-then-themes" => Some("themes"),
            "code-then-add-app" => Some("add-app"),
            _ => None,
        };
        self.show_keyboard(ctx);
        match view {
            "list" => self.show(ctx, "list"),
            GENERAL => self.open_general(ctx),
            WIDGETS_VIEW => self.open_widgets(ctx),
            voice::VIEW => self.open_voice(ctx),
            "code" => self.show(ctx, "code"),
            // No code set yet (before setup): nothing to protect, open straight away.
            _ if !ctx.shared.offline && ctx.shared.admin_code_hash.is_none() => self.unlock(ctx),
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
        match item {
            "code-cancel" | "settings-close" => ctx.close(),
            "code-delete" => {
                self.typed.pop();
                self.show(ctx, "code");
            }
            "settings-general" => self.open_general(ctx),
            "settings-widgets" => self.open_widgets(ctx),
            "settings-back" if state(ctx).get_view() == WIDGETS_VIEW => self.leave_widgets(ctx),
            "settings-voice" => self.open_voice(ctx),
            "settings-back" if state(ctx).get_view() == voice::VIEW => self.leave_voice(ctx),
            _ if item.starts_with("voice-") && voice::select(ctx, item) => {}
            "settings-network" => ctx.open("network", ""),
            "settings-buttons" => ctx.open("buttons", ""),
            "settings-icons" => ctx.open("icons", ""),
            "settings-themes" => ctx.open("themes", ""),
            "settings-setup" => ctx.open("setup", ""),
            _ if item.starts_with("widgets-") => self.widgets_select(ctx, item),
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
            voice::VIEW => self.leave_voice(ctx),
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
            DaemonMessage::WeatherPlaces { places } => {
                self.places = places.clone();
                self.show_town(ctx);
                let status =
                    if places.is_empty() { "No place with that name was found." } else { "Choose your place." };
                state(ctx).set_weather_status(status.into());
            }
            _ => {}
        }
    }

    fn data_changed(&mut self, ctx: &mut Ctx) {
        self.show_display(ctx);
        self.show_weather(ctx);
        self.show_keyboard(ctx);
        self.show_widgets(ctx);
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
    fn text_sizes_snap() {
        assert_eq!(text_size_value(1.0), "1");
        assert_eq!(text_size_value(1.3), "1.25");
        assert_eq!(text_size_value(2.0), "1.5");
    }

    #[test]
    fn sample_apps_parse() {
        assert_eq!(sample_apps().len(), 2);
    }
}

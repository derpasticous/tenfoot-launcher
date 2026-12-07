//! The bridge between the core's window and a pack's component (spike 0.14).
//!
//! A pack is compiled on its own, so it has its own copies of the core's
//! globals (Tokens, HomeData, Focus, Diagnostics). The bridge keeps them equal
//! to the core's:
//! - **core -> pack:** one change tracker per value (`i_slint_core`'s
//!   `ChangeTracker`, which `changed` handlers use too) reads the core's
//!   property and, only when it changes, writes the pack's copy. Nothing runs
//!   while nothing changes (plan §6.4 rule 7).
//! - **pack -> core:** the pack's Focusable reports hovers, clicks, Back from a
//!   right-click and the wheel to its copy of `Focus`; the bridge forwards each
//!   to the core's `Focus`, which the core handles exactly as for a built-in
//!   screen. A pack cannot call these itself (the API does not export `Focus`).

use i_slint_core::properties::ChangeTracker;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use slint_interpreter::{ComponentInstance, Struct, Value};

use crate::{AppWindow, DayData, Diagnostics, Focus, HomeData, Nav, RowData, TileData, Tokens};

type Eval = Box<dyn Fn(&AppWindow) -> Value>;
/// A pack callback answered by the core's `Focus` global.
type FocusCall = Box<dyn Fn(&Focus, &[Value]) -> Value>;

pub struct Bridge {
    trackers: Vec<ChangeTracker>,
}

struct Link {
    ui: slint::Weak<AppWindow>,
    pack: slint::Weak<ComponentInstance>,
    global: &'static str,
    property: &'static str,
    eval: Eval,
}

impl Link {
    fn read(&self) -> Value {
        self.ui.upgrade().map(|ui| (self.eval)(&ui)).unwrap_or_default()
    }

    fn write(&self, value: &Value) {
        if let Some(pack) = self.pack.upgrade()
            && let Err(e) = pack.set_global_property(self.global, self.property, value.clone())
        {
            println!("shell pack: {}.{} could not be set ({e})", self.global, self.property);
        }
    }
}

fn duration(ms: i64) -> Value {
    Value::Number(ms as f64)
}

fn tile(t: &TileData) -> Value {
    let fields: [(&str, Value); 9] = [
        ("id", t.id.clone().into()),
        ("name", t.name.clone().into()),
        ("kind", t.kind.into()),
        ("letters", t.letters.clone().into()),
        ("icon", t.icon.clone().into()),
        ("face", t.face.into()),
        ("fg", t.fg.into()),
        ("running", t.running.into()),
        ("group-start", t.group_start.into()),
    ];
    Value::Struct(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect::<Struct>())
}

fn row(r: &RowData) -> Value {
    let tiles: Vec<Value> = r.tiles.iter().map(|t| tile(&t)).collect();
    let fields: [(&str, Value); 3] = [
        ("id", r.id.clone().into()),
        ("title", r.title.clone().into()),
        ("tiles", Value::Model(ModelRc::new(VecModel::from(tiles)))),
    ];
    Value::Struct(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect::<Struct>())
}

pub fn rows(rows: &ModelRc<RowData>) -> Value {
    let rows: Vec<Value> = rows.iter().map(|r| row(&r)).collect();
    Value::Model(ModelRc::new(VecModel::from(rows)))
}

fn days(days: &ModelRc<DayData>) -> Value {
    let days: Vec<Value> = days
        .iter()
        .map(|d| {
            let fields: [(&str, Value); 5] = [
                ("name", d.name.into()),
                ("condition", d.condition.into()),
                ("icon", d.icon.into()),
                ("high", d.high.into()),
                ("low", d.low.into()),
            ];
            Value::Struct(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect::<Struct>())
        })
        .collect();
    Value::Model(ModelRc::new(VecModel::from(days)))
}

/// One value of the core, mirrored into the pack: (global, property, read).
macro_rules! links {
    ($($global:ident . $prop:literal => |$g:ident| $read:expr;)*) => {
        vec![$(( stringify!($global), $prop, Box::new(|ui: &AppWindow| {
            let $g = ui.global::<$global>();
            Value::from($read)
        }) as Eval ),)*]
    };
}

/// Everything a pack reads from the core, as the core's `in` properties (the
/// pack's own copies of the `out` ones follow from these).
fn mirrored() -> Vec<(&'static str, &'static str, Eval)> {
    let mut list = links! {
        Tokens."rem" => |t| t.get_rem();
        Tokens."color-background" => |t| t.get_color_background();
        Tokens."color-surface" => |t| t.get_color_surface();
        Tokens."color-surface-strong" => |t| t.get_color_surface_strong();
        Tokens."color-text" => |t| t.get_color_text();
        Tokens."color-text-muted" => |t| t.get_color_text_muted();
        Tokens."color-accent" => |t| t.get_color_accent();
        Tokens."color-on-accent" => |t| t.get_color_on_accent();
        Tokens."color-focus" => |t| t.get_color_focus();
        Tokens."color-focus-inner" => |t| t.get_color_focus_inner();
        Tokens."color-scrim" => |t| t.get_color_scrim();
        Tokens."color-warning" => |t| t.get_color_warning();
        Tokens."scrim-color" => |t| t.get_scrim_color();
        Tokens."scrim-strength" => |t| t.get_scrim_strength();
        Tokens."font-body" => |t| t.get_font_body();
        Tokens."font-display" => |t| t.get_font_display();
        Tokens."skin-text-scale" => |t| t.get_skin_text_scale();
        Tokens."user-text-scale" => |t| t.get_user_text_scale();
        Tokens."skin-radius-tile" => |t| t.get_skin_radius_tile();
        Tokens."skin-radius-card" => |t| t.get_skin_radius_card();
        Tokens."skin-radius-dock" => |t| t.get_skin_radius_dock();
        Tokens."lite" => |t| t.get_lite();
        Tokens."reduce-motion" => |t| t.get_reduce_motion();
        Tokens."skin-focus-scale" => |t| t.get_skin_focus_scale();
        Tokens."skin-shadows" => |t| t.get_skin_shadows();
        Tokens."wallpaper" => |t| t.get_wallpaper();
        Tokens."has-wallpaper" => |t| t.get_has_wallpaper();
        Tokens."scrim-corner" => |t| t.get_scrim_corner();
        HomeData."time" => |h| h.get_time();
        HomeData."period" => |h| h.get_period();
        HomeData."date" => |h| h.get_date();
        HomeData."online" => |h| h.get_online();
        HomeData."usb" => |h| h.get_usb();
        HomeData."has-weather" => |h| h.get_has_weather();
        HomeData."now-icon" => |h| h.get_now_icon();
        HomeData."temperature" => |h| h.get_temperature();
        HomeData."summary" => |h| h.get_summary();
        HomeData."credit" => |h| h.get_credit();
        HomeData."stale" => |h| h.get_stale();
        HomeData."network-icon" => |h| h.get_network_icon();
        HomeData."gear-icon" => |h| h.get_gear_icon();
        HomeData."usb-icon" => |h| h.get_usb_icon();
        HomeData."warning-icon" => |h| h.get_warning_icon();
        Focus."focused" => |f| f.get_focused();
        Focus."pointer" => |f| f.get_pointer();
        Focus."generation" => |f| f.get_generation();
        Diagnostics."check-text" => |d| d.get_check_text();
    };
    // Values that need a conversion of their own, and the core's state a pack may react to.
    list.push(("Tokens", "skin-motion-focus", Box::new(|ui| duration(ui.global::<Tokens>().get_skin_motion_focus()))));
    list.push((
        "Tokens",
        "skin-motion-screen",
        Box::new(|ui| duration(ui.global::<Tokens>().get_skin_motion_screen())),
    ));
    list.push(("HomeData", "rows", Box::new(|ui| rows(&ui.global::<HomeData>().get_rows()))));
    list.push(("HomeData", "days", Box::new(|ui| days(&ui.global::<HomeData>().get_days()))));
    list.push(("ShellApi", "notice", Box::new(|ui| ui.global::<Nav>().get_notice().into())));
    list.push(("ShellApi", "safe-theme", Box::new(|ui| ui.global::<Nav>().get_safe_theme().into())));
    list
}

fn string_arg(args: &[Value], i: usize) -> slint::SharedString {
    match args.get(i) {
        Some(Value::String(s)) => s.clone(),
        _ => Default::default(),
    }
}

fn number_arg(args: &[Value], i: usize) -> f64 {
    match args.get(i) {
        Some(Value::Number(n)) => *n,
        _ => 0.0,
    }
}

/// Connects a freshly built pack component to the core's window. Call it
/// once the component's own bindings are in place (from its `init`), or
/// they would overwrite the values copied in.
pub fn connect(ui: &AppWindow, pack: &ComponentInstance) -> Bridge {
    let mut trackers = Vec::new();
    for (global, property, eval) in mirrored() {
        let link = Link { ui: ui.as_weak(), pack: pack.as_weak(), global, property, eval };
        link.write(&link.read());
        let tracker = ChangeTracker::default();
        tracker.init(link, Link::read, Link::write);
        trackers.push(tracker);
    }
    let forward = |name: &str, f: FocusCall| {
        let weak = ui.as_weak();
        let set = pack.set_global_callback("Focus", name, move |args| match weak.upgrade() {
            Some(ui) => f(&ui.global::<Focus>(), args),
            None => Value::Void,
        });
        if set.is_err() {
            println!("shell pack: Focus.{name} could not be connected");
        }
    };
    forward(
        "index-of",
        Box::new(|f, a| Value::Number(f64::from(f.invoke_index_of(string_arg(a, 0), number_arg(a, 1) as i32)))),
    );
    forward(
        "hovered",
        Box::new(|f, a| {
            f.invoke_hovered(string_arg(a, 0));
            Value::Void
        }),
    );
    forward(
        "clicked",
        Box::new(|f, a| {
            f.invoke_clicked(string_arg(a, 0));
            Value::Void
        }),
    );
    forward(
        "back",
        Box::new(|f, _| {
            f.invoke_back();
            Value::Void
        }),
    );
    forward(
        "wheel",
        Box::new(|f, a| {
            f.invoke_wheel(number_arg(a, 0) as f32);
            Value::Void
        }),
    );
    let weak = ui.as_weak();
    let _ = pack.set_global_callback("Diagnostics", "clipped", move |args| {
        if let Some(ui) = weak.upgrade() {
            ui.global::<Diagnostics>().invoke_clipped(string_arg(args, 0));
        }
        Value::Void
    });
    Bridge { trackers }
}

impl Bridge {
    /// How many values the bridge mirrors.
    pub fn len(&self) -> usize {
        self.trackers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.trackers.is_empty()
    }
}

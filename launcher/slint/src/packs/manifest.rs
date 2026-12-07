//! `pack.json`: who made a shell pack, under which licence, and the settings
//! and widget slots it declares (spike 0.14). Tenfoot checks the manifest,
//! then checks that the pack's `PackSettings` global has a property of the
//! right type for every setting and slot, then the values a viewer chose.
//! Themes could list the settings from here without reading any .slint.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;
use slint_interpreter::{ComponentDefinition, Value, ValueType};

/// The API version this Tenfoot speaks (ui/pack-api/tenfoot.slint `ShellApi.api`).
pub const API_VERSION: u32 = 1;
/// The global a pack declares its settings and slots in.
pub const SETTINGS_GLOBAL: &str = "PackSettings";
/// The widgets a slot may hold. "none" (an empty slot) is always allowed.
pub const WIDGETS: &[&str] = &["clock", "date", "weather", "network", "usb", "now-playing"];

const MAX_SETTINGS: usize = 32;
const MAX_SLOTS: usize = 8;
const MAX_CHOICES: usize = 16;
const MAX_TEXT: usize = 200;
/// Largest number a setting may allow, per unit (plan §6.4: screens move in
/// at most 200 ms; nothing on a TV needs to be wider than the screen).
const MAX_REM: f64 = 96.0;
const MAX_MS: f64 = 200.0;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub api: u32,
    pub name: String,
    pub author: String,
    pub licence: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    /// The component shell.slint exports (default "Home").
    #[serde(default = "default_component")]
    pub component: String,
    #[serde(default)]
    pub settings: Vec<Setting>,
    #[serde(default)]
    pub slots: Vec<Slot>,
}

fn default_component() -> String {
    "Home".into()
}

#[derive(Debug, Clone, Deserialize)]
pub struct Setting {
    pub id: String,
    pub label: String,
    #[serde(flatten)]
    pub kind: SettingKind,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum SettingKind {
    Color {
        default: String,
    },
    Number {
        default: f64,
        min: f64,
        max: f64,
        #[serde(default)]
        unit: Unit,
    },
    Bool {
        default: bool,
    },
    Choice {
        default: String,
        options: Vec<String>,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    #[default]
    None,
    Rem,
    Ms,
    Percent,
}

/// A place on the home screen for one widget; the viewer picks which (or none).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slot {
    pub id: String,
    pub label: String,
    pub accepts: Vec<String>,
    pub default: String,
}

/// The values a viewer chose, by setting or slot id (unset = the default).
pub type Choices = BTreeMap<String, serde_json::Value>;

pub fn read(path: &Path) -> Result<Manifest, Vec<String>> {
    let text = std::fs::read_to_string(path).map_err(|e| vec![format!("pack.json could not be read ({e})")])?;
    let manifest: Manifest =
        serde_json::from_str(&text).map_err(|e| vec![format!("pack.json is not a valid pack manifest ({e})")])?;
    validate(&manifest)?;
    Ok(manifest)
}

fn kebab_id(id: &str) -> bool {
    let mut chars = id.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && id.len() <= 32
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !id.ends_with('-')
}

fn component_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_uppercase())
        && name.len() <= 40
        && chars.all(|c| c.is_ascii_alphanumeric())
        && !["PackRoot", "Tokens", "HomeData", "ShellApi", "Focus", "Diagnostics", SETTINGS_GLOBAL].contains(&name)
}

fn version(v: &str) -> bool {
    let parts: Vec<&str> = v.split('.').collect();
    parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && p.len() <= 6 && p.chars().all(|c| c.is_ascii_digit()))
}

/// `#rrggbb` or `#rrggbbaa`.
pub fn parse_color(s: &str) -> Option<slint::Color> {
    let hex = s.strip_prefix('#')?;
    if !(hex.len() == 6 || hex.len() == 8) || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    let a = if hex.len() == 8 { byte(6)? } else { 255 };
    Some(slint::Color::from_argb_u8(a, byte(0)?, byte(2)?, byte(4)?))
}

fn text_ok(problems: &mut Vec<String>, what: &str, value: &str, required: bool) {
    if required && value.trim().is_empty() {
        problems.push(format!("pack.json: {what} is empty"));
    }
    if value.chars().count() > MAX_TEXT || value.chars().any(char::is_control) {
        problems.push(format!("pack.json: {what} is too long or has control characters"));
    }
}

/// The manifest on its own: every field present and within its limits.
pub fn validate(m: &Manifest) -> Result<(), Vec<String>> {
    let mut problems = Vec::new();
    if m.api > API_VERSION {
        problems
            .push(format!("this pack needs a newer Tenfoot (pack API {}, this Tenfoot speaks {API_VERSION})", m.api));
    } else if m.api == 0 {
        problems.push("pack.json: api must be 1 or more".into());
    }
    text_ok(&mut problems, "name", &m.name, true);
    text_ok(&mut problems, "author", &m.author, true);
    text_ok(&mut problems, "licence", &m.licence, true);
    text_ok(&mut problems, "description", &m.description, false);
    if !version(&m.version) {
        problems.push(format!("pack.json: version {:?} is not like 1.2.3", m.version));
    }
    if !component_name(&m.component) {
        problems.push(format!("pack.json: component {:?} is not a usable component name", m.component));
    }
    if m.settings.len() > MAX_SETTINGS {
        problems.push(format!("pack.json: {} settings (at most {MAX_SETTINGS})", m.settings.len()));
    }
    if m.slots.len() > MAX_SLOTS {
        problems.push(format!("pack.json: {} widget slots (at most {MAX_SLOTS})", m.slots.len()));
    }
    let mut ids = std::collections::HashSet::new();
    for id in m.settings.iter().map(|s| &s.id).chain(m.slots.iter().map(|s| &s.id)) {
        if !kebab_id(id) {
            problems.push(format!("pack.json: {id:?} is not a setting name like tile-width"));
        }
        if !ids.insert(id.as_str()) {
            problems.push(format!("pack.json: {id:?} is declared twice"));
        }
    }
    for s in &m.settings {
        text_ok(&mut problems, &format!("the label of {}", s.id), &s.label, true);
        setting_ok(&mut problems, s);
    }
    for slot in &m.slots {
        text_ok(&mut problems, &format!("the label of {}", slot.id), &slot.label, true);
        if slot.accepts.is_empty() {
            problems.push(format!("pack.json: slot {} accepts no widget", slot.id));
        }
        for w in &slot.accepts {
            if !WIDGETS.contains(&w.as_str()) {
                problems.push(format!("pack.json: slot {} accepts {w:?}, which is not a Tenfoot widget", slot.id));
            }
        }
        if slot.default != "none" && !slot.accepts.contains(&slot.default) {
            problems
                .push(format!("pack.json: slot {} starts with {:?}, which it does not accept", slot.id, slot.default));
        }
    }
    if problems.is_empty() { Ok(()) } else { Err(problems) }
}

fn setting_ok(problems: &mut Vec<String>, s: &Setting) {
    match &s.kind {
        SettingKind::Color { default } => {
            if parse_color(default).is_none() {
                problems.push(format!("pack.json: {} default {default:?} is not a colour like #1a2b3c", s.id));
            }
        }
        SettingKind::Number { default, min, max, unit } => {
            let cap = match unit {
                Unit::Rem => MAX_REM,
                Unit::Ms => MAX_MS,
                Unit::Percent => 100.0,
                Unit::None => 1000.0,
            };
            if ![default, min, max].iter().all(|v| v.is_finite()) || min >= max {
                problems.push(format!("pack.json: {} needs a minimum below its maximum", s.id));
            } else if default < min || default > max {
                problems.push(format!("pack.json: {} default {default} is outside {min} to {max}", s.id));
            } else if *min < 0.0 || *max > cap {
                problems.push(format!("pack.json: {} may only go from 0 to {cap}", s.id));
            }
        }
        SettingKind::Bool { .. } => {}
        SettingKind::Choice { default, options } => {
            if options.is_empty() || options.len() > MAX_CHOICES {
                problems.push(format!("pack.json: {} needs 1 to {MAX_CHOICES} options", s.id));
            }
            if !options.contains(default) {
                problems.push(format!("pack.json: {} default {default:?} is not one of its options", s.id));
            }
            for o in options {
                text_ok(problems, &format!("an option of {}", s.id), o, true);
            }
        }
    }
}

fn expected_type(kind: &SettingKind) -> ValueType {
    match kind {
        SettingKind::Color { .. } => ValueType::Brush,
        SettingKind::Number { .. } => ValueType::Number,
        SettingKind::Bool { .. } => ValueType::Bool,
        SettingKind::Choice { .. } => ValueType::String,
    }
}

/// The compiled pack against its manifest: `PackSettings` has exactly the
/// settings and slots of pack.json, each of the right type.
pub fn check_against(m: &Manifest, definition: &ComponentDefinition) -> Result<(), Vec<String>> {
    let declared: Vec<(String, ValueType)> = m
        .settings
        .iter()
        .map(|s| (s.id.clone(), expected_type(&s.kind)))
        .chain(m.slots.iter().map(|s| (s.id.clone(), ValueType::String)))
        .collect();
    let found: BTreeMap<String, ValueType> = match definition.global_properties(SETTINGS_GLOBAL) {
        Some(props) => props.collect(),
        None if declared.is_empty() => return Ok(()),
        None => {
            return Err(vec![format!(
                "pack.json declares settings, but shell.slint exports no global {SETTINGS_GLOBAL}"
            )]);
        }
    };
    let mut problems = Vec::new();
    for (id, ty) in &declared {
        match found.get(id) {
            None => problems.push(format!("{SETTINGS_GLOBAL} has no property {id} (declared in pack.json)")),
            Some(t) if t != ty => problems.push(format!("{SETTINGS_GLOBAL}.{id} is a {t:?}, pack.json says {ty:?}")),
            Some(_) => {}
        }
    }
    for id in found.keys() {
        if !declared.iter().any(|(d, _)| d == id) {
            problems.push(format!("{SETTINGS_GLOBAL}.{id} is not declared in pack.json"));
        }
    }
    if problems.is_empty() { Ok(()) } else { Err(problems) }
}

/// The value of every setting and slot: the viewer's choice where it is
/// valid, the default otherwise. A choice that does not fit is refused.
pub fn values(m: &Manifest, choices: &Choices) -> Result<Vec<(String, Value)>, Vec<String>> {
    let mut problems = Vec::new();
    for id in choices.keys() {
        if !m.settings.iter().any(|s| &s.id == id) && !m.slots.iter().any(|s| &s.id == id) {
            problems.push(format!("this pack has no setting {id}"));
        }
    }
    let mut out = Vec::new();
    for s in &m.settings {
        let chosen = choices.get(&s.id);
        let value = match (&s.kind, chosen) {
            (SettingKind::Color { default }, c) => {
                let text = c.and_then(serde_json::Value::as_str).unwrap_or(default);
                parse_color(text).map(Value::from)
            }
            (SettingKind::Number { default, min, max, .. }, c) => {
                let n = c.map_or(Some(*default), serde_json::Value::as_f64);
                n.filter(|n| (*min..=*max).contains(n)).map(Value::Number)
            }
            (SettingKind::Bool { default }, c) => c.map_or(Some(*default), serde_json::Value::as_bool).map(Value::Bool),
            (SettingKind::Choice { default, options }, c) => {
                let text = c.and_then(serde_json::Value::as_str).unwrap_or(default);
                options.iter().any(|o| o == text).then(|| Value::String(text.into()))
            }
        };
        match value {
            Some(v) => out.push((s.id.clone(), v)),
            None => problems.push(format!(
                "{}: {} does not fit this setting",
                s.id,
                chosen.map(|c| c.to_string()).unwrap_or_default()
            )),
        }
    }
    for slot in &m.slots {
        let text = choices.get(&slot.id).and_then(serde_json::Value::as_str).unwrap_or(&slot.default);
        if text == "none" || slot.accepts.iter().any(|a| a == text) {
            out.push((slot.id.clone(), Value::String(text.into())));
        } else {
            problems.push(format!("{}: the slot cannot hold {text:?}", slot.id));
        }
    }
    if problems.is_empty() { Ok(out) } else { Err(problems) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(json: &str) -> Result<Manifest, Vec<String>> {
        let m: Manifest = serde_json::from_str(json).map_err(|e| vec![e.to_string()])?;
        validate(&m).map(|()| m)
    }

    const GOOD: &str = r##"{"api":1,"name":"Test","author":"Me","licence":"MIT","version":"1.0.0",
        "settings":[{"id":"tile-width","label":"Tile width","type":"number","unit":"rem","default":10,"min":5,"max":20},
                    {"id":"accent","label":"Accent","type":"color","default":"#112233"}],
        "slots":[{"id":"corner","label":"Corner","accepts":["clock","weather"],"default":"clock"}]}"##;

    #[test]
    fn a_complete_manifest_passes() {
        assert!(manifest(GOOD).is_ok());
    }

    #[test]
    fn a_newer_api_is_refused_in_plain_words() {
        let err = manifest(&GOOD.replace("\"api\":1", "\"api\":9")).unwrap_err();
        assert!(err[0].contains("needs a newer Tenfoot"), "{err:?}");
    }

    #[test]
    fn unknown_fields_are_refused() {
        assert!(manifest(&GOOD.replace("\"api\":1", "\"api\":1,\"script\":\"x.js\"")).is_err());
    }

    #[test]
    fn a_default_outside_its_limits_is_refused() {
        assert!(manifest(&GOOD.replace("\"default\":10", "\"default\":30")).is_err());
    }

    #[test]
    fn durations_over_200_ms_are_refused() {
        let json = GOOD.replace(
            "\"unit\":\"rem\",\"default\":10,\"min\":5,\"max\":20",
            "\"unit\":\"ms\",\"default\":100,\"min\":0,\"max\":900",
        );
        assert!(manifest(&json).is_err());
    }

    #[test]
    fn a_slot_may_hold_only_tenfoot_widgets() {
        assert!(manifest(&GOOD.replace("[\"clock\",\"weather\"]", "[\"clock\",\"browser\"]")).is_err());
    }

    #[test]
    fn choices_outside_the_limits_are_refused_and_defaults_fill_the_rest() {
        let m = manifest(GOOD).unwrap();
        let mut choices = Choices::new();
        choices.insert("tile-width".into(), serde_json::json!(12.5));
        let values = values(&m, &choices).unwrap();
        assert_eq!(values[0], ("tile-width".to_string(), Value::Number(12.5)));
        assert_eq!(values[2], ("corner".to_string(), Value::String("clock".into())));
        choices.insert("tile-width".into(), serde_json::json!(99));
        assert!(super::values(&m, &choices).is_err());
        let mut slot = Choices::new();
        slot.insert("corner".into(), serde_json::json!("browser"));
        assert!(super::values(&m, &slot).is_err());
    }
}

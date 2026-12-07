//! Settings -> Look and colours (launcher/ui/src/settings/themes/): choose the
//! look (shell), change its colours with a live preview, the text size, save,
//! undo or reset, and theme codes. Owns ui/screens/themes/ and this folder.
//!
//! Changes are a draft shown only in the preview until Save; every change goes
//! to the daemon as `theme {save, reset, shell, export, import}` and comes back
//! as `skin`, `themeCode` or `themeError` (docs/contracts.md §4). The daemon
//! writes the files (CLAUDE.md rule 1). In offline mode (`--sample`, tests)
//! there is no daemon: the screen answers itself with the same rules, as the
//! React mock adapter did, and the real look stays as it is.
//!
//! Views: "" (the top), "colours" (the colour editor), "share" (theme codes).

mod colour;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::PathBuf;

use launcher_core::protocol::{DaemonMessage, ThemeRequest, UiMessage};
use launcher_core::skin::{SkinV1, WallpaperRef};
use launcher_core::theme::{code, default_skin, find_shell, safe_skin, shells, validate_skin};
use slint::{ComponentHandle, Image, Model, ModelRc, SharedString, VecModel};

use super::{Ctx, Screen};
use crate::data::{self, Row, TileAction};
use crate::skin::color;
use crate::{PreviewLook, RoleItem, RoleRow, ShellCard, ThemesState, Tokens};

pub const VIEWS: &[&str] = &["", "colours", "share"];

/// How much one Lighter or Darker press changes (HSL lightness).
const STEP: f64 = 0.05;
/// The text size buttons: focus id suffix and scale.
const TEXT_SIZES: [(&str, f64); 3] = [("1", 1.0), ("1.25", 1.25), ("1.5", 1.5)];

const SAVED: &str = "Saved. The new colours are in use.";
const RESET: &str = "The colours are back to the look's own.";
const NEW_LOOK: &str = "The new look is in use.";

/// What each look is like (the shells' manifests in launcher/ui/src/shells).
fn description(shell: &str) -> &'static str {
    match shell {
        "living-room" => "Your apps in a floating row over a calm picture, with the time and the weather.",
        "big-clear" => "Very large tiles and text, strong contrast, and nothing moves.",
        _ => "",
    }
}

fn shell_name(shell: &str) -> String {
    find_shell(shell).map(|s| s.name).unwrap_or_else(|| shell.to_string())
}

/// A saved skin gets its own name, so it never looks like the built-in one.
fn named(mut skin: SkinV1) -> SkinV1 {
    let name = shell_name(&skin.shell);
    if skin.name == name {
        skin.name = format!("{name} (my colours)").chars().take(40).collect();
    }
    skin
}

/// The daemon request waiting for its answer.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pending {
    Save,
    Reset,
    Shell,
    Export,
    Import,
}

pub fn make() -> Box<dyn Screen> {
    Box::new(Themes::default())
}

#[derive(Default)]
struct Themes {
    /// The colours being edited; `None` = the saved look.
    draft: Option<SkinV1>,
    /// The role being changed (an index of `ROLE_NAMES`).
    role: usize,
    /// A look card has the focus: the preview plays that look.
    highlighted: Option<String>,
    /// The line under Save: text and whether it is a warning.
    message: Option<(String, bool)>,
    pending: Option<Pending>,
    paste_requests: i32,
    copy_requests: i32,
    /// Offline mode: what was "saved" (there is no daemon to keep it).
    offline_saved: Option<SkinV1>,
    /// Wallpapers by reference, loaded once (`None`: not on this computer).
    pictures: HashMap<String, Option<Image>>,
}

impl Themes {
    /// The look in use.
    fn active(&self, ctx: &Ctx) -> SkinV1 {
        if ctx.shared.offline
            && let Some(saved) = &self.offline_saved
        {
            return saved.clone();
        }
        match &ctx.shared.look {
            Some(look) => look.skin.clone(),
            None => safe_skin(&ctx.shared.home),
        }
    }

    /// What the editor shows: the draft, or the look in use.
    fn shown(&self, ctx: &Ctx) -> SkinV1 {
        self.draft.clone().unwrap_or_else(|| self.active(ctx))
    }

    fn changed(&self, ctx: &Ctx) -> bool {
        self.draft.as_ref().is_some_and(|d| *d != self.active(ctx))
    }

    fn say(&mut self, text: impl Into<String>, warning: bool) {
        self.message = Some((text.into(), warning));
    }

    fn share_say(&self, ctx: &Ctx, text: &str, warning: bool) {
        let state = ctx.ui.global::<ThemesState>();
        state.set_share_status(text.into());
        state.set_share_warning(warning);
    }

    /// A bundled wallpaper as a picture (themes/default/wallpapers/<id>.*).
    fn picture(&mut self, reference: &str) -> Option<Image> {
        if let Some(found) = self.pictures.get(reference) {
            return found.clone();
        }
        let loaded = bundled_wallpaper(reference).and_then(|p| Image::load_from_path(&p).ok());
        self.pictures.insert(reference.to_string(), loaded.clone());
        loaded
    }

    fn edit(&mut self, ctx: &Ctx, change: impl FnOnce(&mut SkinV1)) {
        let mut skin = self.shown(ctx);
        change(&mut skin);
        self.draft = Some(skin);
    }

    fn set_colour(&mut self, ctx: &Ctx, value: launcher_core::skin::HexColor) {
        let role = self.role;
        self.edit(ctx, |s| *colour::role_mut(&mut s.colors, role) = value);
    }

    /// Writes everything into ThemesState.
    fn show(&mut self, ctx: &Ctx) {
        let active = self.active(ctx);
        let shown = self.shown(ctx);
        let changed = self.changed(ctx);
        let state = ctx.ui.global::<ThemesState>();

        let cards: Vec<ShellCard> = shells()
            .into_iter()
            .map(|s| {
                let in_use = s.id == active.shell;
                let skin = if in_use { active.clone() } else { safe_skin(&s.id) };
                ShellCard {
                    in_use,
                    description: description(&s.id).into(),
                    look: self.preview_look(ctx, &skin),
                    id: s.id.as_str().into(),
                    name: s.name.as_str().into(),
                }
            })
            .collect();
        state.set_shells(ModelRc::new(VecModel::from(cards)));

        let roles: Vec<RoleItem> = colour::ROLE_NAMES
            .iter()
            .enumerate()
            .map(|(i, (key, name))| RoleItem {
                key: (*key).into(),
                name: (*name).into(),
                colour: color(colour::role(&shown.colors, i)),
                chosen: i == self.role,
            })
            .collect();
        let rows: Vec<RoleRow> = roles
            .chunks(if ctx.ui.global::<Tokens>().get_large_text() { 1 } else { 2 })
            .map(|c| RoleRow { items: ModelRc::new(VecModel::from(c.to_vec())) })
            .collect();
        state.set_role_rows(ModelRc::new(VecModel::from(rows)));
        state.set_role_name(colour::ROLE_NAMES[self.role].1.into());

        let now = colour::role(&shown.colors, self.role).rgb();
        let swatches = ctx.ui.global::<Tokens>().get_swatches();
        let chosen = swatches.iter().position(|c| (c.red(), c.green(), c.blue()) == now);
        state.set_swatch_chosen(chosen.map_or(-1, |i| i as i32));

        state.set_text_scale(shown.text_scale as f32);
        state.set_changed(changed);
        let warnings: Vec<SharedString> = colour::contrast_warnings(&shown).into_iter().map(Into::into).collect();
        state.set_warnings(ModelRc::new(VecModel::from(warnings)));
        state.set_safe(ctx.shared.safe_theme);
        let (status, warning) =
            if changed { ("Not saved yet.".to_string(), false) } else { self.message.clone().unwrap_or_default() };
        state.set_status(status.into());
        state.set_status_warning(warning);

        // The highlighted look plays in the preview; otherwise the draft.
        let other = self.highlighted.as_ref().filter(|h| **h != active.shell).and_then(|h| default_skin(h));
        let (skin, caption) = match other {
            Some(skin) => {
                let caption = format!("Preview: {}", shell_name(&skin.shell));
                (skin, caption)
            }
            None if changed => (shown, "Preview of your changes (not saved yet)".to_string()),
            None => (shown, format!("Preview: {}", shell_name(&active.shell))),
        };
        let look = self.preview_look(ctx, &skin);
        state.set_preview(look);
        state.set_caption(caption.into());
    }

    fn preview_look(&mut self, ctx: &Ctx, skin: &SkinV1) -> PreviewLook {
        let c = &skin.colors;
        let scrim = color(&c.scrim);
        let tokens = ctx.ui.global::<Tokens>();
        // The picture in use is already loaded: show it rather than a second copy.
        let live = ctx.shared.look.as_ref().is_some_and(|l| l.skin.wallpaper.reference == skin.wallpaper.reference);
        let (has_wallpaper, live_wallpaper, wallpaper) = if live && tokens.get_has_wallpaper() {
            (true, true, Image::default())
        } else {
            match self.picture(&skin.wallpaper.reference) {
                Some(img) => (true, false, img),
                None => (false, false, Image::default()),
            }
        };
        PreviewLook {
            shell: skin.shell.as_str().into(),
            background: color(&c.background),
            surface: color(&c.surface),
            surface_strong: color(&c.surface_strong),
            text: color(&c.text),
            text_muted: color(&c.text_muted),
            accent: color(&c.accent),
            on_accent: color(&c.on_accent),
            scrim: scrim.with_alpha(1.0),
            scrim_strength: f32::from(scrim.alpha()) / 128.0,
            font_body: skin.fonts.body.as_str().into(),
            font_display: skin.fonts.display.as_str().into(),
            text_scale: skin.text_scale as f32,
            radius_tile: skin.radii.tile as f32,
            radius_card: skin.radii.card as f32,
            radius_dock: skin.radii.dock as f32,
            has_wallpaper,
            live_wallpaper,
            wallpaper,
        }
    }

    fn save(&mut self, ctx: &mut Ctx) {
        let skin = named(self.shown(ctx));
        if ctx.shared.offline {
            match validate_skin(&skin) {
                Ok(()) => {
                    self.offline_saved = Some(skin);
                    self.draft = None;
                    self.say(SAVED, false);
                }
                Err(p) => self.say(format!("This theme cannot be used: {}.", p.join("; ")), true),
            }
            return;
        }
        self.pending = Some(Pending::Save);
        ctx.send(UiMessage::Theme(ThemeRequest::Save { skin: Box::new(skin) }));
    }

    fn reset(&mut self, ctx: &mut Ctx) {
        if ctx.shared.offline {
            self.offline_saved = Some(safe_skin(&self.active(ctx).shell));
            self.draft = None;
            self.say(RESET, false);
            return;
        }
        self.pending = Some(Pending::Reset);
        ctx.send(UiMessage::Theme(ThemeRequest::Reset));
    }

    fn choose_shell(&mut self, ctx: &mut Ctx, shell: &str) {
        let active = self.active(ctx);
        if shell == active.shell {
            self.say(format!("{} is already in use.", shell_name(shell)), false);
            return;
        }
        if ctx.shared.offline {
            self.say(NEW_LOOK, false);
            return;
        }
        self.pending = Some(Pending::Shell);
        ctx.send(UiMessage::Theme(ThemeRequest::Shell { shell: shell.into() }));
    }

    // The daemon exports the saved skin: changes not saved yet are not in the code.
    fn export(&mut self, ctx: &mut Ctx) {
        if ctx.shared.offline {
            match code::encode(&self.active(ctx), None) {
                Ok(c) => self.show_code(ctx, &c),
                Err(e) => self.share_say(ctx, &e.message(), true),
            }
            return;
        }
        self.pending = Some(Pending::Export);
        ctx.send(UiMessage::Theme(ThemeRequest::Export));
    }

    fn show_code(&self, ctx: &Ctx, text: &str) {
        ctx.ui.global::<ThemesState>().set_code(text.into());
        self.share_say(ctx, "This is your theme code. Copy it and send it to someone.", false);
    }

    fn import(&mut self, ctx: &mut Ctx) {
        let pasted = ctx.ui.global::<ThemesState>().get_pasted().trim().to_string();
        if pasted.is_empty() {
            self.share_say(ctx, "Paste a theme code into the box first.", true);
            return;
        }
        if ctx.shared.offline {
            match code::decode(&pasted) {
                Ok(payload) => {
                    let mut text = format!("This code has the theme \"{}\".", payload.skin.name);
                    if matches!(payload.skin.wallpaper.parse_ref(), Some(WallpaperRef::Pack(_))) {
                        text.push_str(
                            " Its picture comes with a theme pack, so a built-in picture is shown until the pack is added.",
                        );
                    }
                    self.draft = Some(payload.skin);
                    self.save(ctx);
                    let saved = self.message.as_ref().map(|m| m.0.clone()).unwrap_or_default();
                    self.share_say(ctx, &format!("{text} {saved}"), false);
                }
                Err(e) => self.share_say(ctx, &e.message(), true),
            }
            return;
        }
        self.pending = Some(Pending::Import);
        ctx.send(UiMessage::Theme(ThemeRequest::Import { code: pasted }));
    }
}

/// The tiles the previews show: the Living Room's rows without the Settings
/// tile (its header has the Settings button), and Big and Clear's one line.
fn show_tiles(ctx: &Ctx) {
    let settings = TileAction::Screen("settings".into());
    let rows: Vec<Row> = ctx
        .shared
        .rows
        .iter()
        .map(|r| Row { tiles: r.tiles.iter().filter(|t| t.action != settings).cloned().collect(), ..r.clone() })
        .filter(|r| !r.tiles.is_empty())
        .collect();
    let state = ctx.ui.global::<ThemesState>();
    state.set_pv_rows(data::rows_model(ctx.ui, &rows));
    state.set_pv_line(data::line_model(ctx.ui, &ctx.shared.rows));
}

/// `bundled:<id>` as a file of themes/default/wallpapers, if it is there.
fn bundled_wallpaper(reference: &str) -> Option<PathBuf> {
    let id = reference.strip_prefix("bundled:")?;
    let dir = crate::skin::find_assets()?.join("themes/default/wallpapers");
    ["jpg", "png", "webp"].iter().map(|e| dir.join(format!("{id}.{e}"))).find(|p| p.is_file())
}

impl Screen for Themes {
    fn enter(&mut self, ctx: &mut Ctx, view: &str) {
        self.draft = None;
        self.highlighted = None;
        self.message = None;
        self.pending = None;
        self.role = 0;
        let state = ctx.ui.global::<ThemesState>();
        state.set_code(SharedString::new());
        state.set_pasted(SharedString::new());
        state.set_share_status(SharedString::new());
        state.set_share_warning(false);
        show_tiles(ctx);
        self.show(ctx);
        match view {
            "colours" => ctx.focus_item("themes-role-background"),
            "share" => ctx.focus_item("themes-export"),
            _ => {}
        }
    }

    fn leave(&mut self, ctx: &mut Ctx) {
        self.draft = None;
        self.highlighted = None;
        self.pending = None;
        ctx.ui.global::<ThemesState>().set_pasted(SharedString::new());
    }

    fn select(&mut self, ctx: &mut Ctx, item: &str) {
        match item {
            "themes-back" => {
                ctx.close();
                return;
            }
            "themes-lighter" | "themes-darker" => {
                let step = if item == "themes-lighter" { STEP } else { -STEP };
                let now = colour::role(&self.shown(ctx).colors, self.role).clone();
                self.set_colour(ctx, colour::adjust_lightness(&now, step));
            }
            "themes-save" => self.save(ctx),
            "themes-undo" => {
                self.draft = None;
                ctx.focus_item("themes-save");
            }
            "themes-reset" => self.reset(ctx),
            "themes-export" => self.export(ctx),
            "themes-copy" => {
                self.copy_requests += 1;
                ctx.ui.global::<ThemesState>().set_copy_request(self.copy_requests);
                self.share_say(ctx, "The code is copied.", false);
            }
            "themes-paste" | "themes-code-input" => {
                self.paste_requests += 1;
                ctx.ui.global::<ThemesState>().set_paste_request(self.paste_requests);
            }
            "themes-import" => self.import(ctx),
            _ => {
                if let Some(shell) = item.strip_prefix("themes-shell-") {
                    self.choose_shell(ctx, shell);
                } else if let Some(key) = item.strip_prefix("themes-role-") {
                    if let Some(i) = colour::ROLE_NAMES.iter().position(|(k, _)| *k == key) {
                        self.role = i;
                    }
                } else if let Some(n) = item.strip_prefix("themes-swatch-") {
                    let swatches = ctx.ui.global::<Tokens>().get_swatches();
                    if let Some(c) = n.parse::<usize>().ok().and_then(|n| swatches.row_data(n.wrapping_sub(1))) {
                        let now = colour::role(&self.shown(ctx).colors, self.role).clone();
                        self.set_colour(ctx, colour::with_alpha_of((c.red(), c.green(), c.blue()), &now));
                    }
                } else if let Some(size) = item.strip_prefix("themes-text-") {
                    if let Some((_, scale)) = TEXT_SIZES.iter().find(|(id, _)| *id == size) {
                        let scale = *scale;
                        self.edit(ctx, |s| s.text_scale = scale);
                    }
                } else {
                    return;
                }
            }
        }
        self.show(ctx);
    }

    fn focus_changed(&mut self, ctx: &mut Ctx, item: &str) {
        let highlighted = item.strip_prefix("themes-shell-").map(str::to_string);
        if highlighted != self.highlighted {
            self.highlighted = highlighted;
            self.show(ctx);
        }
    }

    fn message(&mut self, ctx: &mut Ctx, message: &DaemonMessage) {
        if self.pending.is_none() && !matches!(message, DaemonMessage::Skin { .. }) {
            return;
        }
        match message {
            DaemonMessage::Skin { skin, shell, .. } => {
                match self.pending.take() {
                    Some(Pending::Save) => {
                        self.draft = None;
                        self.say(SAVED, false);
                    }
                    Some(Pending::Reset) => {
                        self.draft = None;
                        self.say(RESET, false);
                    }
                    Some(Pending::Shell) => {
                        self.draft = None;
                        self.say(NEW_LOOK, false);
                    }
                    Some(Pending::Import) => {
                        self.draft = None;
                        let name = skin.as_ref().map(|s| s.name.clone()).unwrap_or_else(|| shell_name(shell));
                        self.share_say(ctx, &format!("The theme \"{name}\" is now in use."), false);
                    }
                    other => self.pending = other,
                }
                self.show(ctx);
            }
            DaemonMessage::ThemeCode { code } if self.pending == Some(Pending::Export) => {
                self.pending = None;
                self.show_code(ctx, code);
            }
            DaemonMessage::ThemeError { message } => {
                match self.pending.take() {
                    Some(Pending::Export | Pending::Import) => self.share_say(ctx, message, true),
                    _ => self.say(message.clone(), true),
                }
                self.show(ctx);
            }
            _ => {}
        }
    }

    fn skin_changed(&mut self, ctx: &mut Ctx, _look: &crate::skin::Look) {
        self.show(ctx);
    }

    fn data_changed(&mut self, ctx: &mut Ctx) {
        show_tiles(ctx);
        // The text size decides how many colour roles fit on a row.
        self.show(ctx);
    }
}

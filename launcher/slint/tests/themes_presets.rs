//! Ready-made colours (plan, "More themes"): three sets per home screen in
//! Themes, chosen with one press, saved like the colour editor's Save
//! (`theme save`, the daemon writes it, like any colour change); the set in use shows as chosen and
//! "Reset" brings the screen's own colours back. Offline link, remote only.
//!
//!   cargo test -p tenfoot-ui --test themes_presets

mod common;

use launcher_core::protocol::{Action, ConfigFile, DaemonMessage, ThemeRequest, UiMessage};
use launcher_core::skin::SkinV1;
use slint::{ComponentHandle, Model};
use tenfoot_ui::ThemesState;
use tenfoot_ui::app::AppRc;
use tenfoot_ui::link::offline::Replies;

#[test]
fn themes_presets() {
    common::init();
    a_set_is_chosen_with_one_press();
    each_screen_has_its_own_sets();
}

fn act(app: &AppRc, action: Action) {
    app.borrow_mut().action(action);
    common::settle();
}

fn choose(app: &AppRc, id: &str) {
    assert!(common::focus(app, id), "{id} can take the focus");
    common::settle();
    act(app, Action::Ok);
}

fn focused(app: &AppRc) -> String {
    app.borrow().focused().unwrap_or_default()
}

fn saved(app: &AppRc) -> Vec<SkinV1> {
    app.borrow()
        .sent()
        .into_iter()
        .filter_map(|m| match m {
            UiMessage::Theme(ThemeRequest::Save { skin }) => Some(*skin),
            _ => None,
        })
        .collect()
}

fn sets(app: &AppRc) -> Vec<String> {
    let list = app.borrow().ui().global::<ThemesState>().get_presets();
    list.iter().map(|c| format!("{} {}", c.value, c.label)).collect()
}

fn chosen(app: &AppRc) -> String {
    app.borrow().ui().global::<ThemesState>().get_preset().to_string()
}

fn open(app: &AppRc) {
    app.borrow_mut().show_view("themes", "");
    common::settle();
}

fn a_set_is_chosen_with_one_press() {
    let app = common::app();
    open(&app);
    assert_eq!(sets(&app), ["midnight Midnight", "ember Ember", "high-contrast High contrast"]);
    assert_eq!(chosen(&app), "", "the screen's own colours are no set");

    choose(&app, "themes-preset-ember");
    let sent = saved(&app);
    assert_eq!(sent.len(), 1, "one press saves");
    assert_eq!(sent[0].name, "Living Room: Ember");
    assert_eq!(sent[0].colors.background.as_str(), "#1a100b");
    assert_eq!(chosen(&app), "ember", "the daemon's answer shows it chosen");
    assert_eq!(focused(&app), "themes-preset-ember", "the focus stays on it");
    let preview = app.borrow().ui().global::<ThemesState>().get_caption().to_string();
    assert!(!preview.contains("not saved"), "{preview}");

    // Reset brings the screen's own colours back: no set is chosen.
    choose(&app, "themes-reset");
    assert!(app.borrow().sent().iter().any(|m| matches!(m, UiMessage::Theme(ThemeRequest::ResetShell { .. }))));
    assert_eq!(chosen(&app), "");
}

fn each_screen_has_its_own_sets() {
    let app = common::app();
    app.borrow_mut().set_home("lavender");
    common::settle();
    open(&app);
    assert_eq!(sets(&app), ["deep-violet Deep violet", "rose-dusk Rose dusk", "high-contrast High contrast"]);
    choose(&app, "themes-preset-rose-dusk");
    let sent = saved(&app);
    assert_eq!(sent.last().map(|s| s.shell.as_str()), Some("lavender"));
    assert_eq!(sent.last().map(|s| s.name.as_str()), Some("Lavender: Rose dusk"));
    assert_eq!(chosen(&app), "rose-dusk");

    // Guide and Split: their own colours stay the default, the sets are options.
    for (shell, name, want, pick, saved_as) in [
        (
            "guide",
            "Guide",
            ["night-guide Night guide", "late-show Late show", "high-contrast High contrast"],
            "late-show",
            "Guide: Late show",
        ),
        (
            "split",
            "Split",
            ["deep-sea Deep sea", "golden-hour Golden hour", "high-contrast High contrast"],
            "golden-hour",
            "Split: Golden hour",
        ),
    ] {
        let app = common::app();
        app.borrow_mut().set_home(shell);
        common::settle();
        open(&app);
        assert_eq!(sets(&app), want, "{name}");
        assert_eq!(chosen(&app), "", "{name}: its own colours are no set");
        choose(&app, &format!("themes-preset-{pick}"));
        let sent = saved(&app);
        assert_eq!(sent.last().map(|s| s.shell.as_str()), Some(shell));
        assert_eq!(sent.last().map(|s| s.name.as_str()), Some(saved_as));
        assert_eq!(chosen(&app), pick, "{name}");
    }
}

// ----- Colours apply at once, with an Undo (owner, 12 December 2026) -----

const CHANGED: &str = "Colours changed. Undo puts them back.";
const UNDONE: &str = "Your colours are back to how they were.";

fn status(app: &AppRc) -> String {
    app.borrow().ui().global::<ThemesState>().get_status().to_string()
}

fn can_undo(app: &AppRc) -> bool {
    app.borrow().ui().global::<ThemesState>().get_can_undo()
}

/// The text role's colour as the editor shows it.
fn shown_text_colour(app: &AppRc) -> String {
    let rows = app.borrow().ui().global::<ThemesState>().get_role_rows();
    let item = rows.iter().flat_map(|r| r.items.iter().collect::<Vec<_>>()).find(|i| i.key == "text").expect("text");
    format!("{:?}", item.colour)
}

fn themes_with(replies: &Replies) -> AppRc {
    common::init();
    let app = tenfoot_ui::offline_app_with(Default::default(), common::SIZE, replies.clone()).expect("the window");
    common::settle();
    open(&app);
    app
}

/// A colour picked is sent at once and used once the daemon has it; there is
/// no Save button.
#[test]
fn a_colour_is_used_as_soon_as_it_is_picked() {
    let app = themes_with(&Replies::default());
    let items: Vec<String> = app.borrow().items().into_iter().map(|i| i.id).collect();
    assert!(!items.iter().any(|id| id == "themes-save"), "no Save button: {items:?}");
    assert!(!can_undo(&app), "nothing to undo yet");
    choose(&app, "themes-role-text");
    choose(&app, "themes-swatch-8");
    assert_eq!(saved(&app).len(), 1, "sent as it was picked");
    assert_eq!(status(&app), CHANGED);
    assert!(can_undo(&app));
}

/// Undo brings back the colours Themes opened with, after any number of changes.
#[test]
fn undo_brings_back_the_colours_themes_opened_with() {
    let app = themes_with(&Replies::default());
    let before = launcher_core::theme::safe_skin("living-room").colors;
    choose(&app, "themes-role-text");
    choose(&app, "themes-swatch-8");
    choose(&app, "themes-lighter");
    choose(&app, "themes-role-background");
    choose(&app, "themes-swatch-3");
    choose(&app, "themes-undo");
    assert_eq!(saved(&app).last().map(|s| s.colors.clone()), Some(before), "the opening colours are sent back");
    assert_eq!(status(&app), UNDONE);
    assert!(!can_undo(&app), "nothing left to undo");
    assert_ne!(focused(&app), "", "the focus stays on the screen");
}

/// Quick presses do not flood the daemon: while one change waits for its
/// answer, only the latest colours go next, once that answer is in.
#[test]
fn quick_changes_send_the_latest_after_each_answer() {
    let replies = Replies::default();
    let app = themes_with(&replies);
    replies.push("theme", vec![]);
    choose(&app, "themes-role-text");
    choose(&app, "themes-swatch-8");
    let first = saved(&app);
    assert_eq!(first.len(), 1);
    let picked = shown_text_colour(&app);
    choose(&app, "themes-lighter");
    choose(&app, "themes-lighter");
    assert_eq!(saved(&app).len(), 1, "nothing more while the first waits");
    assert_ne!(shown_text_colour(&app), picked, "the editor shows the latest pick");
    // The first answer arrives: the latest colours go next (one more message).
    let sent = first[0].clone();
    app.borrow_mut().receive(DaemonMessage::Skin {
        shell: sent.shell.clone(),
        skin: Some(Box::new(sent)),
        safe: false,
    });
    common::settle();
    let all = saved(&app);
    assert_eq!(all.len(), 2, "the latest colours, once");
    assert_ne!(all[1].colors, all[0].colors);
    assert_eq!(status(&app), CHANGED);
}

/// The link dropped while a change waited: the change is lost and the
/// screen shows the colours in use, not the lost ones.
#[test]
fn a_change_lost_with_the_link_shows_the_colours_in_use() {
    let replies = Replies::default();
    let app = themes_with(&replies);
    let in_use = shown_text_colour(&app);
    replies.push("theme", vec![]);
    choose(&app, "themes-role-text");
    choose(&app, "themes-swatch-8");
    app.borrow_mut().link_lost();
    common::settle();
    app.borrow_mut().receive(DaemonMessage::Skin { shell: "living-room".into(), skin: None, safe: false });
    common::settle();
    assert!(status(&app).starts_with("That change was not made"), "{}", status(&app));
    assert_eq!(shown_text_colour(&app), in_use, "the colours in use, not the lost ones");
}

/// A skin that is not the one sent (a reconnect, another change) does not
/// answer the change; the one sent does.
#[test]
fn only_the_colours_sent_answer_a_change() {
    let replies = Replies::default();
    let app = themes_with(&replies);
    replies.push("theme", vec![]);
    choose(&app, "themes-role-text");
    choose(&app, "themes-swatch-8");
    app.borrow_mut().receive(DaemonMessage::Skin { shell: "living-room".into(), skin: None, safe: false });
    common::settle();
    assert_ne!(status(&app), CHANGED, "not the answer");
    let sent = saved(&app).pop().expect("the change");
    app.borrow_mut().receive(DaemonMessage::Skin {
        shell: sent.shell.clone(),
        skin: Some(Box::new(sent)),
        safe: false,
    });
    common::settle();
    assert_eq!(status(&app), CHANGED);
}

/// A refused change shows the daemon's words and the colours in use.
#[test]
fn a_refused_change_shows_the_colours_in_use() {
    let replies = Replies::default();
    let app = themes_with(&replies);
    let in_use = shown_text_colour(&app);
    replies.push("theme", vec![DaemonMessage::ThemeError { message: "The colours could not be saved.".into() }]);
    choose(&app, "themes-role-text");
    choose(&app, "themes-swatch-8");
    assert_eq!(status(&app), "The colours could not be saved.");
    assert_eq!(shown_text_colour(&app), in_use);
}

/// Safe theme mode shows its own look whatever is saved: a reconnect's skin
/// is not the change's answer, and the real answer says when the colours apply.
#[test]
fn a_change_in_safe_theme_mode_says_when_the_colours_apply() {
    let replies = Replies::default();
    let app = themes_with(&replies);
    replies.push("theme", vec![]);
    choose(&app, "themes-role-text");
    choose(&app, "themes-swatch-8");
    let safe_skin = || DaemonMessage::Skin { shell: "living-room".into(), skin: None, safe: true };
    app.borrow_mut().receive(safe_skin());
    common::settle();
    assert!(!status(&app).starts_with("Colours changed"), "a skin alone is not the answer: {}", status(&app));
    app.borrow_mut().receive(DaemonMessage::ConfigChanged { what: ConfigFile::Skin });
    app.borrow_mut().receive(safe_skin());
    common::settle();
    assert_eq!(status(&app), "Colours changed. They are used once safe mode ends.");
}

/// One text size (owner, 12 December 2026): Themes has no text size of its
/// own, and a theme that still carries one (an older file or code) does not
/// change how big the text is: only Settings, General does.
#[test]
fn a_theme_has_no_text_size_of_its_own() {
    common::init();
    let app = tenfoot_ui::offline_app(Default::default(), common::SIZE).expect("the window");
    common::settle();
    open(&app);
    let items: Vec<String> = app.borrow().items().into_iter().map(|i| i.id).collect();
    assert!(!items.iter().any(|id| id.starts_with("themes-text-")), "no text size in Themes: {items:?}");

    let scale = || app.borrow().ui().global::<tenfoot_ui::Tokens>().get_text_scale();
    let before = scale();
    let mut big = launcher_core::theme::safe_skin("living-room");
    big.text_scale = 1.5;
    app.borrow_mut().receive(DaemonMessage::Skin {
        shell: "living-room".into(),
        skin: Some(Box::new(big)),
        safe: false,
    });
    common::settle();
    assert_eq!(scale(), before, "the theme's own size is not applied");
}

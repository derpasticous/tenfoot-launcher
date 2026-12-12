//! Ready-made colours (plan, "More themes"): three sets per home screen in
//! Themes, chosen with one press, saved like the colour editor's Save
//! (`theme save`, the daemon writes it); the set in use shows as chosen and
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

// ----- Review of 12 December 2026: Save waits for its own answer -----

fn status(app: &AppRc) -> String {
    app.borrow().ui().global::<ThemesState>().get_status().to_string()
}

fn changed(app: &AppRc) -> bool {
    app.borrow().ui().global::<ThemesState>().get_changed()
}

/// Themes with a colour changed and Save pressed; the daemon's answer is held back.
fn saving_a_draft(replies: &Replies) -> AppRc {
    common::init();
    let app = tenfoot_ui::offline_app_with(Default::default(), common::SIZE, replies.clone()).expect("the window");
    common::settle();
    open(&app);
    choose(&app, "themes-role-text");
    choose(&app, "themes-swatch-8");
    assert!(changed(&app), "a draft");
    replies.push("theme", vec![]);
    choose(&app, "themes-save");
    assert_eq!(saved(&app).len(), 1, "Save sent");
    app
}

/// The skin the daemon sends on `ready` or for some other change: the
/// screen's own colours, not the ones saved.
fn other_skin(app: &AppRc) {
    app.borrow_mut().receive(DaemonMessage::Skin { shell: "living-room".into(), skin: None, safe: false });
    common::settle();
}

/// The link dropped while Save waited (the save is lost with it): the
/// reconnect's skin is not taken for the answer and the changes stay.
#[test]
fn a_save_lost_with_the_link_keeps_the_changes() {
    let replies = Replies::default();
    let app = saving_a_draft(&replies);
    app.borrow_mut().link_lost();
    common::settle();
    other_skin(&app);
    assert_ne!(status(&app), "Saved. The new colours are in use.");
    assert!(changed(&app), "the changes are still there to save again");
}

/// A skin that is not the one sent does not answer Save; the one sent does.
#[test]
fn only_the_saved_colours_answer_save() {
    let replies = Replies::default();
    let app = saving_a_draft(&replies);
    other_skin(&app);
    assert_ne!(status(&app), "Saved. The new colours are in use.", "not the answer");
    assert!(changed(&app), "the changes stay");
    let sent = saved(&app).pop().expect("the saved skin");
    app.borrow_mut().receive(DaemonMessage::Skin {
        shell: sent.shell.clone(),
        skin: Some(Box::new(sent)),
        safe: false,
    });
    common::settle();
    assert_eq!(status(&app), "Saved. The new colours are in use.");
    assert!(!changed(&app), "the saved look is in use");
}

/// Safe theme mode shows its own look whatever is saved (review of 12
/// December, fixes #8): a reconnect's skin is not the save's answer, and the
/// real answer says the colours are used once safe mode ends.
#[test]
fn a_save_in_safe_theme_mode_says_when_the_colours_apply() {
    let replies = Replies::default();
    let app = saving_a_draft(&replies);
    let safe_skin = || DaemonMessage::Skin { shell: "living-room".into(), skin: None, safe: true };
    app.borrow_mut().receive(safe_skin());
    common::settle();
    assert!(!status(&app).starts_with("Saved"), "a skin alone is not the answer: {}", status(&app));
    assert!(changed(&app), "the changes stay");
    // The save's own answer: the skin file changed, then the skin.
    app.borrow_mut().receive(DaemonMessage::ConfigChanged { what: ConfigFile::Skin });
    app.borrow_mut().receive(safe_skin());
    common::settle();
    assert_eq!(status(&app), "Saved. The new colours are used once safe mode ends.");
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

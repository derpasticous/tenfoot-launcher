//! Ready-made colours (plan, "More themes"): three sets per home screen in
//! Themes, chosen with one press, saved like the colour editor's Save
//! (`theme save`, the daemon writes it); the set in use shows as chosen and
//! "Reset" brings the screen's own colours back. Offline link, remote only.
//!
//!   cargo test -p tenfoot-ui --test themes_presets

mod common;

use launcher_core::protocol::{Action, ThemeRequest, UiMessage};
use launcher_core::skin::SkinV1;
use slint::{ComponentHandle, Model};
use tenfoot_ui::ThemesState;
use tenfoot_ui::app::AppRc;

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

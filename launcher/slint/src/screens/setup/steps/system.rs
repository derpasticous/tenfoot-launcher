//! Step 2: what this computer has (setup/steps/SystemCheck.tsx). For anything
//! missing: what it is, and add or skip. The daemon installs (scripts/setup/,
//! signature checked), one thing at a time; the graphics driver only gets
//! instructions.

use std::collections::{HashMap, VecDeque};

use launcher_core::protocol::{
    ComponentId, ComponentStatus, InstallChoice, InstallResult, InstallStage, SetupEvent, SetupRequest,
};
use serde_json::Value;

use super::{NORMAL, Show, Step, WARNING, act, line, row};
use crate::screens::setup::progress::Progress;
use crate::screens::setup::wiz::{Wiz, model, name_of, parse, strings};

pub fn about(id: ComponentId) -> (&'static str, &'static str) {
    match id {
        ComponentId::Webview2 => ("WebView2", "Draws the Tenfoot screen. Tenfoot needs it."),
        ComponentId::Browser => {
            ("A web browser", "Opens YouTube, The Roku Channel and other sites. Edge, Brave or Chrome.")
        }
        ComponentId::StremioService => ("Stremio Service", "Lets the Stremio app play films. Only needed for Stremio."),
        ComponentId::Mpv => ("mpv player", "Plays films and music from a USB stick."),
        ComponentId::VacuumTube => {
            ("VacuumTube", "YouTube made for the remote, without ads. Only needed for YouTube for TV.")
        }
        ComponentId::BackWhenTv => ("BackWhenTV", "Free classic TV channels. Only needed for the BackWhenTV app."),
        ComponentId::GraphicsDriver => ("Graphics driver", "Makes video smooth. Without it, films may stutter."),
    }
}

fn installer_name(i: InstallChoice) -> &'static str {
    match i {
        InstallChoice::Webview2 => "WebView2",
        InstallChoice::Brave => "Brave",
        InstallChoice::Chrome => "Chrome",
        InstallChoice::StremioService => "Stremio Service",
        InstallChoice::Mpv => "mpv",
        InstallChoice::VacuumTube => "VacuumTube",
        InstallChoice::BackWhenTv => "BackWhenTV",
    }
}

fn stage_text(s: InstallStage) -> &'static str {
    match s {
        InstallStage::Downloading => "Downloading…",
        InstallStage::Checking => "Checking it is genuine…",
        InstallStage::Installing => "Installing…",
        InstallStage::Done => "Installed.",
        InstallStage::Failed => "Could not install.",
    }
}

/// How to get a missing graphics driver, naming this PC's own graphics
/// adapter when the system check read it (never a particular test machine's).
fn driver_help(adapter: Option<&str>) -> String {
    let adapter = adapter.map(str::trim).filter(|a| !a.is_empty());
    let what = adapter.map_or_else(|| "your graphics".to_string(), |a| format!("the {a}"));
    format!(
        "Tenfoot cannot add this driver by itself. On a computer with a keyboard, open Windows Update, choose \
         Optional updates and install the display driver it offers. If none is offered, get the driver for {what} \
         from the website of the computer's or the graphics card's maker."
    )
}

#[derive(Default)]
pub struct System {
    items: Option<Vec<ComponentStatus>>,
    error: Option<String>,
    busy: Option<(InstallChoice, InstallStage)>,
    installing: Option<ComponentId>,
    failures: HashMap<String, String>,
    driver_help: bool,
    /// "Add everything that is missing": the rest, one after another.
    queue: VecDeque<(ComponentId, InstallChoice)>,
}

impl System {
    fn check(&mut self, w: &mut Wiz) {
        self.error = None;
        w.request(SetupRequest::SystemCheck);
    }

    fn missing(&self, p: &Progress) -> Vec<&ComponentStatus> {
        self.items
            .iter()
            .flatten()
            .filter(|c| {
                !c.present
                    && !c.installers.is_empty()
                    && p.components.get(&name_of(&c.id)).map(String::as_str) != Some("skipped")
            })
            .collect()
    }

    fn install(&mut self, w: &mut Wiz, id: ComponentId, installer: InstallChoice) {
        if self.busy.is_some() {
            return;
        }
        self.busy = Some((installer, InstallStage::Downloading));
        self.installing = Some(id);
        w.request(SetupRequest::Install { installer });
    }

    fn install_next(&mut self, w: &mut Wiz) {
        if let Some((id, installer)) = self.queue.pop_front() {
            self.install(w, id, installer);
        }
    }
}

impl Step for System {
    fn start(&mut self, w: &mut Wiz) {
        self.check(w);
    }

    fn select(&mut self, w: &mut Wiz, item: &str) {
        if item == "system-retry" {
            self.check(w);
        } else if item == "system-install-all" {
            if self.busy.is_none() {
                self.queue = self.missing(w.progress).iter().map(|c| (c.id, c.installers[0])).collect();
                self.install_next(w);
            }
        } else if item == "driver-help" {
            self.driver_help = true;
            w.request(SetupRequest::OpenDriverHelp);
        } else if let Some(name) = item.strip_prefix("install-") {
            let found = self
                .items
                .iter()
                .flatten()
                .find_map(|c| c.installers.iter().find(|i| name_of(*i) == name).map(|i| (c.id, *i)));
            if let Some((id, installer)) = found {
                self.install(w, id, installer);
            }
        } else if let Some(name) = item.strip_prefix("skip-") {
            let name = name.to_string();
            w.update(|p| {
                p.components.insert(name, "skipped".into());
            });
        }
    }

    fn reply(&mut self, w: &mut Wiz, request: &SetupRequest, result: Result<Value, String>) {
        match request {
            SetupRequest::SystemCheck => match parse::<Vec<ComponentStatus>>(result) {
                Ok(list) => {
                    w.update(|p| {
                        for c in list.iter().filter(|c| c.present) {
                            let key = name_of(&c.id);
                            if p.components.get(&key).map(String::as_str) != Some("installed") {
                                p.components.insert(key, "present".into());
                            }
                        }
                    });
                    let first = self.items.is_none();
                    self.items = Some(list);
                    if first && self.missing(w.progress).len() > 1 {
                        w.soft_focus("system-install-all");
                    }
                }
                Err(_) => self.error = Some("The check did not finish. Try again, or skip this step.".into()),
            },
            SetupRequest::Install { .. } => {
                let Some(id) = self.installing.take() else { return };
                let ok = match parse::<InstallResult>(result) {
                    Ok(r) if r.ok => {
                        self.failures.remove(&name_of(&id));
                        true
                    }
                    Ok(r) => {
                        self.failures.insert(name_of(&id), r.message);
                        false
                    }
                    Err(message) => {
                        self.failures.insert(name_of(&id), message);
                        false
                    }
                };
                let key = name_of(&id);
                w.update(|p| {
                    p.components.insert(key, if ok { "installed" } else { "failed" }.into());
                });
                self.busy = None;
                self.check(w);
                self.install_next(w);
            }
            _ => {}
        }
    }

    fn event(&mut self, _w: &mut Wiz, event: &SetupEvent) {
        if let SetupEvent::InstallProgress { installer, stage, .. } = event
            && self.busy.is_some()
        {
            self.busy = Some((*installer, *stage));
        }
    }

    fn can_next(&self, _p: &Progress) -> bool {
        self.items.is_some() && self.busy.is_none()
    }

    fn show(&self, s: &Show) {
        s.state.set_intro(strings(&[
            "Tenfoot checks that this computer has what it needs. Anything missing can be added here.".into(),
        ]));
        let mut lines = Vec::new();
        if self.items.is_none() && self.error.is_none() {
            lines.push(line("Checking this computer…", NORMAL));
        }
        if let Some(e) = &self.error {
            lines.push(line(e.clone(), WARNING));
            s.state.set_extra_id("system-retry".into());
            s.state.set_extra_text("Check again".into());
        }
        if let Some((installer, stage)) = self.busy {
            lines.push(line(format!("{}: {}", installer_name(installer), stage_text(stage)), NORMAL));
        }
        s.state.set_lines(model(lines));
        s.state.set_install_all(self.missing(s.progress).len() > 1 && self.busy.is_none());
        let rows = self
            .items
            .iter()
            .flatten()
            .map(|c| {
                let (name, what) = about(c.id);
                let key = name_of(&c.id);
                let outcome = s.progress.components.get(&key).map(String::as_str);
                let failure = self.failures.get(&name_of(&c.id));
                let state = if c.present {
                    match &c.detail {
                        Some(d) => format!("Ready ({d})"),
                        None => "Ready".into(),
                    }
                } else if outcome == Some("skipped") {
                    "Skipped. You can add it later in Settings.".into()
                } else if let Some(f) = failure {
                    format!("Could not add it: {f}")
                } else {
                    match c.download_mb {
                        Some(mb) => format!("Missing. Download: about {mb} MB"),
                        None => "Missing".into(),
                    }
                };
                let mut actions = Vec::new();
                // A browser is there but not Brave: offered, never pushed
                // (website tiles use Brave once it is there; brother, 9 December).
                if c.present && c.id == ComponentId::Browser && !c.installers.is_empty() && self.busy.is_none() {
                    let text = match failure {
                        Some(_) => "Try Brave again".to_string(),
                        None => "Add Brave (blocks ads, recommended)".to_string(),
                    };
                    actions.push(act("install-brave", text));
                }
                if !c.present && outcome != Some("skipped") && self.busy.is_none() {
                    for i in &c.installers {
                        let text = if failure.is_some() {
                            format!("Try {} again", installer_name(*i))
                        } else {
                            format!("Add {}", installer_name(*i))
                        };
                        actions.push(act(format!("install-{}", name_of(i)), text));
                    }
                    if c.id == ComponentId::GraphicsDriver {
                        actions.push(act("driver-help", "Show me how"));
                    }
                    actions.push(act(format!("skip-{key}"), "Skip"));
                }
                let mut r = row(name);
                r.about = what.into();
                r.state = state.into();
                r.warn = !c.present;
                if c.id == ComponentId::GraphicsDriver && self.driver_help && !c.present {
                    r.help = driver_help(c.detail.as_deref()).into();
                }
                r.actions = model(actions);
                r
            })
            .collect();
        s.state.set_rows(model(rows));
    }
}

#[cfg(test)]
mod driver_tests {
    use super::driver_help;

    /// Tenfoot is for any PC: the help names this PC's adapter, or none.
    #[test]
    fn the_driver_help_names_this_pcs_graphics_or_none() {
        let named = driver_help(Some("Intel UHD Graphics 620"));
        assert!(named.contains("the driver for the Intel UHD Graphics 620 from"), "{named}");
        for nothing in [None, Some("  ")] {
            let plain = driver_help(nothing);
            assert!(plain.contains("the driver for your graphics from"), "{plain}");
        }
        assert!(!driver_help(None).contains("AMD"), "no particular maker");
    }
}

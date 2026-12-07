//! Offline mode: answers like a daemon (launcher/ui/src/core/link.ts
//! createMockLink) and records what was sent. Used by `--sample`, the
//! contract test, the behaviour tests and the screenshots.
//!
//! It plays the daemon's session (docs/contracts.md §7) in the small: `launch`
//! is answered with `state launching`, `home` while an app starts or runs with
//! `state returning` then `state home`, and a config write with
//! `configChanged`. A test can script other answers with [`Replies`]: the next
//! message of a given type is answered with exactly those messages instead.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use launcher_core::protocol::{ConfigFile, DaemonMessage, SessionState, UiMessage};

use super::{DaemonLink, Inbox};

/// One scripted answer: the wire type of the message, the answers to send instead.
type Script = (String, Vec<DaemonMessage>);

/// Scripted answers, shared between a test and the link.
#[derive(Clone, Default)]
pub struct Replies(Rc<RefCell<VecDeque<Script>>>);

impl Replies {
    /// The next message of this wire type (`"launch"`, `"home"`, `"saveApp"` ...)
    /// is answered with `answers` (none at all if empty).
    pub fn push(&self, kind: &str, answers: Vec<DaemonMessage>) {
        self.0.borrow_mut().push_back((kind.to_string(), answers));
    }

    fn take(&self, message: &UiMessage) -> Option<Vec<DaemonMessage>> {
        let kind = wire_type(message)?;
        let mut queue = self.0.borrow_mut();
        let at = queue.iter().position(|(k, _)| *k == kind)?;
        queue.remove(at).map(|(_, answers)| answers)
    }
}

/// `"launch"` for `{"type":"launch",...}`.
fn wire_type(message: &UiMessage) -> Option<String> {
    let value = serde_json::to_value(message).ok()?;
    value.get("type")?.as_str().map(str::to_owned)
}

pub struct OfflineLink {
    inbox: Inbox,
    sent: Vec<UiMessage>,
    heartbeat: bool,
    /// The display settings the answers carry.
    display: (f64, bool, bool),
    /// The app starting or in front, as the daemon would know it.
    away: Option<String>,
    replies: Replies,
}

impl OfflineLink {
    pub fn new(inbox: Inbox, text_scale: f64, reduce_motion: bool, lite: bool) -> OfflineLink {
        OfflineLink::scripted(inbox, text_scale, reduce_motion, lite, Replies::default())
    }

    /// As `new`, with answers a test scripts.
    pub fn scripted(inbox: Inbox, text_scale: f64, reduce_motion: bool, lite: bool, replies: Replies) -> OfflineLink {
        OfflineLink {
            inbox,
            sent: Vec::new(),
            heartbeat: true,
            display: (text_scale, reduce_motion, lite),
            away: None,
            replies,
        }
    }

    fn answer(&self, message: DaemonMessage) {
        self.inbox.borrow_mut().push_back(message);
    }

    fn state(&mut self, state: SessionState) {
        self.away = match &state {
            SessionState::Launching { app_id } => Some(app_id.clone()),
            SessionState::App { app_ids } => app_ids.first().cloned(),
            _ => None,
        };
        self.answer(DaemonMessage::State { state });
    }

    /// Back home the way the daemon goes: closing what runs, then home.
    fn go_home(&mut self) {
        if self.away.is_some() {
            self.state(SessionState::Returning);
        }
        self.state(SessionState::Home);
    }

    fn config_changed(&self, what: ConfigFile) {
        self.answer(DaemonMessage::ConfigChanged { what });
    }
}

impl DaemonLink for OfflineLink {
    fn send(&mut self, message: &UiMessage) {
        self.sent.push(message.clone());
        if let Some(answers) = self.replies.take(message) {
            for answer in answers {
                if let DaemonMessage::State { state } = answer {
                    self.state(state);
                } else {
                    self.answer(answer);
                }
            }
            return;
        }
        match message {
            UiMessage::Ready { .. } => {
                self.state(SessionState::Home);
                let (text_scale, reduce_motion, lite) = self.display;
                self.answer(DaemonMessage::Display { text_scale, reduce_motion, lite });
            }
            UiMessage::Launch { app_id } => {
                if self.away.is_some() {
                    self.answer(DaemonMessage::LaunchFailed {
                        app_id: app_id.clone(),
                        message: "Another app is still open or starting.".into(),
                    });
                } else {
                    self.state(SessionState::Launching { app_id: app_id.clone() });
                }
            }
            UiMessage::Home | UiMessage::CloseApp { .. } => self.go_home(),
            UiMessage::Running => self.answer(DaemonMessage::Running { app_ids: Vec::new(), background: Vec::new() }),
            UiMessage::Display { text_scale, reduce_motion, lite } => {
                let now = &mut self.display;
                now.0 = text_scale.unwrap_or(now.0);
                now.1 = reduce_motion.unwrap_or(now.1);
                now.2 = lite.unwrap_or(now.2);
                let (text_scale, reduce_motion, lite) = self.display;
                self.answer(DaemonMessage::Display { text_scale, reduce_motion, lite });
            }
            UiMessage::Setup { id, .. } => self.answer(DaemonMessage::setup_ok(*id, &serde_json::Value::Null)),
            UiMessage::SaveApp { .. } | UiMessage::DeleteApp { .. } => self.config_changed(ConfigFile::Apps),
            UiMessage::SaveRows { .. } => self.config_changed(ConfigFile::Rows),
            _ => {}
        }
    }

    fn set_heartbeat(&mut self, on: bool) {
        self.heartbeat = on;
    }

    fn heartbeat(&self) -> bool {
        self.heartbeat
    }

    fn sent(&self) -> Vec<UiMessage> {
        self.sent.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link() -> (OfflineLink, Inbox, Replies) {
        let inbox: Inbox = Rc::default();
        let replies = Replies::default();
        (OfflineLink::scripted(inbox.clone(), 1.0, false, false, replies.clone()), inbox, replies)
    }

    fn states(inbox: &Inbox) -> Vec<SessionState> {
        inbox
            .borrow_mut()
            .drain(..)
            .filter_map(|m| match m {
                DaemonMessage::State { state } => Some(state),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn home_after_a_launch_goes_through_returning() {
        let (mut l, inbox, _) = link();
        l.send(&UiMessage::Home);
        assert_eq!(states(&inbox), [SessionState::Home]);
        l.send(&UiMessage::Launch { app_id: "stremio".into() });
        l.send(&UiMessage::Home);
        assert_eq!(
            states(&inbox),
            [SessionState::Launching { app_id: "stremio".into() }, SessionState::Returning, SessionState::Home]
        );
    }

    #[test]
    fn scripted_answers_replace_the_default_once() {
        let (mut l, inbox, replies) = link();
        let failed = DaemonMessage::LaunchFailed { app_id: "x".into(), message: "No.".into() };
        replies.push("launch", vec![failed.clone()]);
        l.send(&UiMessage::Launch { app_id: "x".into() });
        assert_eq!(inbox.borrow_mut().drain(..).collect::<Vec<_>>(), [failed]);
        l.send(&UiMessage::Launch { app_id: "x".into() });
        assert_eq!(states(&inbox), [SessionState::Launching { app_id: "x".into() }]);
    }
}

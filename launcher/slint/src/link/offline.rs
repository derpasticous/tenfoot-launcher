//! Offline mode: answers like a daemon (launcher/ui/src/core/link.ts
//! createMockLink) and records what was sent. Used by `--sample`, the
//! contract test and the screenshots.

use launcher_core::protocol::{DaemonMessage, SessionState, UiMessage};

use super::{DaemonLink, Inbox};

pub struct OfflineLink {
    inbox: Inbox,
    sent: Vec<UiMessage>,
    heartbeat: bool,
    /// The display settings the answers carry.
    display: (f64, bool, bool),
}

impl OfflineLink {
    pub fn new(inbox: Inbox, text_scale: f64, reduce_motion: bool, lite: bool) -> OfflineLink {
        OfflineLink { inbox, sent: Vec::new(), heartbeat: true, display: (text_scale, reduce_motion, lite) }
    }

    fn answer(&self, message: DaemonMessage) {
        self.inbox.borrow_mut().push_back(message);
    }
}

impl DaemonLink for OfflineLink {
    fn send(&mut self, message: &UiMessage) {
        self.sent.push(message.clone());
        match message {
            UiMessage::Ready { .. } => {
                self.answer(DaemonMessage::State { state: SessionState::Home });
                let (text_scale, reduce_motion, lite) = self.display;
                self.answer(DaemonMessage::Display { text_scale, reduce_motion, lite });
            }
            UiMessage::Launch { app_id } => {
                self.answer(DaemonMessage::State { state: SessionState::Launching { app_id: app_id.clone() } })
            }
            UiMessage::Home => self.answer(DaemonMessage::State { state: SessionState::Home }),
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

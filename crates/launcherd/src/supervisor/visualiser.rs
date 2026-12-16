//! The visualizer in the run loop: one listener while its picture is on
//! screen (`crate::visualiser`), none at any other time.

use launcher_core::protocol::{VisualiserReply, VisualiserRequest};

use super::*;
use crate::visualiser::{CANNOT_HEAR, listen};

impl<D: Desktop> Daemon<D> {
    pub(super) fn visualiser_request(&mut self, request: VisualiserRequest) {
        match request {
            VisualiserRequest::Listen { on: false } => self.visualiser_end(),
            VisualiserRequest::Listen { on: true } => self.visualiser_start(),
        }
    }

    fn visualiser_start(&mut self) {
        // The one before ends with its sender.
        self.visualiser = None;
        let (stop, stopped) = channel();
        let sound = self.services.played.clone();
        let spawned = self.services.jobs.clone().map(|tx| {
            std::thread::Builder::new()
                .name("visualizer-ear".into())
                .spawn(move || listen(sound.as_ref(), &stopped, &tx))
        });
        match spawned {
            Some(Ok(_)) => self.visualiser = Some(stop),
            _ => {
                self.send(DaemonMessage::Visualiser { reply: VisualiserReply::Failed { message: CANNOT_HEAR.into() } })
            }
        }
    }

    /// The picture is gone (closed, the screen restarted, an app starts).
    pub(super) fn visualiser_end(&mut self) {
        self.visualiser = None;
    }
}

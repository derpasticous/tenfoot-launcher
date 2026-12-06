//! JSON lines over a named pipe (plan §3.7). This file holds the line codec,
//! which both pipes use; the pipe servers themselves (`ipc/pipe.rs`) are built
//! in Wave 2 by the app-shell agent. Messages: `launcher_core::protocol`.

pub mod pipe;

use std::sync::mpsc::Sender;

use launcher_core::protocol::{CtlRequest, CtlResponse, DaemonMessage, MAX_LINE_BYTES, UiMessage};
use serde::{Serialize, de::DeserializeOwned};

/// What the pipe servers hand to the daemon's run loop (`supervisor.rs`),
/// over one `std::sync::mpsc` channel. The run loop answers UI messages
/// through [`UiOutbox`] and each control request through its `reply` sender.
#[derive(Debug)]
pub enum Incoming {
    UiConnected,
    Ui(UiMessage),
    UiDisconnected,
    Ctl { request: CtlRequest, reply: Sender<CtlResponse> },
}

/// Messages to the UI; the pipe server writes them as lines.
pub type UiOutbox = Sender<DaemonMessage>;

/// One message as one line, ending in `\n`.
pub fn encode<T: Serialize>(message: &T) -> String {
    // Serialising these plain enums cannot fail.
    let mut line = serde_json::to_string(message).unwrap_or_default();
    line.push('\n');
    line
}

/// Splits a byte stream into messages. A bad line is reported and skipped;
/// it never stops the stream (a broken UI must not break the daemon).
#[derive(Default)]
pub struct LineDecoder {
    buffer: Vec<u8>,
    discarding: bool,
}

impl LineDecoder {
    pub fn push<T: DeserializeOwned>(&mut self, bytes: &[u8]) -> Vec<Result<T, String>> {
        let mut out = Vec::new();
        for &b in bytes {
            if b == b'\n' {
                if self.discarding {
                    out.push(Err(format!("line longer than {MAX_LINE_BYTES} bytes skipped")));
                } else if !self.buffer.iter().all(u8::is_ascii_whitespace) {
                    out.push(serde_json::from_slice(&self.buffer).map_err(|e| format!("bad message: {e}")));
                }
                self.buffer.clear();
                self.discarding = false;
            } else if self.buffer.len() >= MAX_LINE_BYTES {
                self.discarding = true;
                self.buffer.clear();
            } else if !self.discarding {
                self.buffer.push(b);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use launcher_core::protocol::UiMessage;

    #[test]
    fn split_across_reads() {
        let mut d = LineDecoder::default();
        let line = encode(&UiMessage::Home);
        let (a, b) = line.as_bytes().split_at(5);
        assert!(d.push::<UiMessage>(a).is_empty());
        assert_eq!(d.push::<UiMessage>(b), vec![Ok(UiMessage::Home)]);
    }

    #[test]
    fn bad_lines_do_not_stop_the_stream() {
        let mut d = LineDecoder::default();
        let input = format!("garbage\n\n{}", encode(&UiMessage::Running));
        let out = d.push::<UiMessage>(input.as_bytes());
        assert_eq!(out.len(), 2);
        assert!(out[0].is_err());
        assert_eq!(out[1], Ok(UiMessage::Running));
    }

    #[test]
    fn overlong_line_is_skipped() {
        let mut d = LineDecoder::default();
        let long = vec![b'x'; MAX_LINE_BYTES + 10];
        assert!(d.push::<UiMessage>(&long).is_empty());
        let out = d.push::<UiMessage>(format!("\n{}", encode(&UiMessage::Home)).as_bytes());
        assert!(out[0].is_err());
        assert_eq!(out[1], Ok(UiMessage::Home));
    }
}

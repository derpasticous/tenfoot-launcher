//! `Sounds` for Windows: every media session (WinRT), not only the current
//! one `media.rs` follows. The manager is asked for each time and not kept,
//! so nothing of WinRT stays loaded while no radio plays.

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};

use super::media::{com, sentence};
use crate::platform::Sounds;

pub struct WinSounds;

fn playing_sessions() -> windows::core::Result<Vec<Session>> {
    com();
    let sessions = Manager::RequestAsync()?.join()?.GetSessions()?;
    // A session that closes meanwhile gives an error: it plays nothing.
    let plays = |s: &Session| s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|s| s == Status::Playing);
    Ok(sessions.into_iter().filter(plays).collect())
}

impl Sounds for WinSounds {
    fn playing(&self) -> Result<Vec<String>, String> {
        let sessions = playing_sessions().map_err(|e| sentence(&e))?;
        Ok(sessions.iter().filter_map(|s| s.SourceAppUserModelId().ok()).map(|id| id.to_string()).collect())
    }

    fn pause_all(&self) -> Result<(), String> {
        let mut refused = 0;
        for session in playing_sessions().map_err(|e| sentence(&e))? {
            if !session.TryPauseAsync().and_then(|op| op.join()).unwrap_or(false) {
                refused += 1;
            }
        }
        if refused > 0 { Err(format!("{refused} player(s) did not pause")) } else { Ok(()) }
    }
}

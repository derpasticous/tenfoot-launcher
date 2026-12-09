//! `MediaSessions` for Windows (basic now playing, 9 December 2026; spike
//! 0.12 showed the calls through PowerShell): the system media transport
//! controls' session manager through WinRT (`windows` crate), never PowerShell.
//!
//! - Read: the current session's app, title, artist, album, playback status,
//!   which buttons it allows, and its thumbnail stream.
//! - Events: the manager's session and current-session changes, and the
//!   current session's media-property and playback-info changes. A new
//!   current session is subscribed to on the next read (in the worker).
//! - Called only from the now-playing worker thread (`crate::media`), which
//!   joins the multithreaded COM apartment once. Tiny10 may lack the WinRT
//!   media classes: `watch` and `current` then fail with a sentence, and the
//!   home screen simply shows nothing. Needs device test on the Wyse.
#![allow(unsafe_code)] // CoInitializeEx only; the block has a SAFETY comment.

use std::cell::Cell;
use std::sync::Mutex;

use launcher_core::protocol::MediaRequest;
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Storage::Streams::DataReader;
use windows_sys::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

use crate::media::MAX_ART_BYTES;
use crate::platform::{MediaChanged, MediaSessions, MediaSnapshot, PlaybackState};

thread_local! {
    static COM_READY: Cell<bool> = const { Cell::new(false) };
}

/// Joins the multithreaded apartment on this thread, once.
fn com() {
    COM_READY.with(|ready| {
        if !ready.get() {
            // SAFETY: called on the worker thread before any WinRT call; a
            // thread already in an apartment gets an error code, which is
            // harmless (WinRT then uses the apartment the thread has).
            unsafe { CoInitializeEx(std::ptr::null(), COINIT_MULTITHREADED as u32) };
            ready.set(true);
        }
    });
}

/// The session whose events are subscribed to, and the tokens to remove them.
struct Subscribed {
    session: Session,
    properties: i64,
    playback: i64,
}

#[derive(Default)]
struct State {
    manager: Option<Manager>,
    /// The manager's two events (sessions, current session).
    manager_tokens: Option<(i64, i64)>,
    subscribed: Option<Subscribed>,
    changed: Option<MediaChanged>,
}

#[derive(Default)]
pub struct WinMediaSessions {
    state: Mutex<State>,
}

fn sentence(e: &windows::core::Error) -> String {
    format!("Windows media sessions: {} ({:#x})", e.message(), e.code().0)
}

impl WinMediaSessions {
    pub fn new() -> WinMediaSessions {
        WinMediaSessions::default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn manager(state: &mut State) -> windows::core::Result<Manager> {
        com();
        if let Some(m) = &state.manager {
            return Ok(m.clone());
        }
        let m = Manager::RequestAsync()?.join()?;
        state.manager = Some(m.clone());
        Ok(m)
    }

    /// Follows the current session's events (watching only).
    fn follow(state: &mut State, current: Option<&Session>) {
        let Some(changed) = state.changed.clone() else { return };
        let same = match (&state.subscribed, current) {
            (Some(s), Some(c)) => s.session == *c,
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        Self::drop_session(state);
        let Some(session) = current else { return };
        let on_properties = {
            let changed = changed.clone();
            TypedEventHandler::new(move |_, _| {
                changed();
                Ok(())
            })
        };
        let on_playback = TypedEventHandler::new(move |_, _| {
            changed();
            Ok(())
        });
        if let (Ok(properties), Ok(playback)) =
            (session.MediaPropertiesChanged(&on_properties), session.PlaybackInfoChanged(&on_playback))
        {
            state.subscribed = Some(Subscribed { session: session.clone(), properties, playback });
        }
    }

    fn drop_session(state: &mut State) {
        if let Some(s) = state.subscribed.take() {
            let _ = s.session.RemoveMediaPropertiesChanged(s.properties);
            let _ = s.session.RemovePlaybackInfoChanged(s.playback);
        }
    }

    fn current_session(state: &mut State) -> windows::core::Result<Option<Session>> {
        let manager = Self::manager(state)?;
        // No session at all is an error from GetCurrentSession (a null object).
        let session = manager.GetCurrentSession().ok();
        Self::follow(state, session.as_ref());
        Ok(session)
    }
}

fn read(session: &Session) -> windows::core::Result<MediaSnapshot> {
    let info = session.GetPlaybackInfo()?;
    let controls = info.Controls()?;
    let state = match info.PlaybackStatus()? {
        Status::Playing => PlaybackState::Playing,
        Status::Paused => PlaybackState::Paused,
        _ => PlaybackState::Stopped,
    };
    let properties = session.TryGetMediaPropertiesAsync()?.join()?;
    Ok(MediaSnapshot {
        source: session.SourceAppUserModelId().map(|s| s.to_string()).unwrap_or_default(),
        title: properties.Title().map(|s| s.to_string()).unwrap_or_default(),
        artist: properties.Artist().map(|s| s.to_string()).unwrap_or_default(),
        album: properties.AlbumTitle().map(|s| s.to_string()).unwrap_or_default(),
        state,
        can_play_pause: controls.IsPlayPauseToggleEnabled().unwrap_or(false),
        can_next: controls.IsNextEnabled().unwrap_or(false),
        can_previous: controls.IsPreviousEnabled().unwrap_or(false),
        can_seek: controls.IsPlaybackPositionEnabled().unwrap_or(false),
    })
}

fn thumbnail_of(session: &Session) -> windows::core::Result<Option<Vec<u8>>> {
    let properties = session.TryGetMediaPropertiesAsync()?.join()?;
    let Ok(reference) = properties.Thumbnail() else { return Ok(None) };
    let stream = reference.OpenReadAsync()?.join()?;
    let size = stream.Size()?;
    if size == 0 || size > MAX_ART_BYTES as u64 {
        return Ok(None);
    }
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    let loaded = reader.LoadAsync(size as u32)?.join()? as usize;
    let mut bytes = vec![0u8; loaded];
    reader.ReadBytes(&mut bytes)?;
    Ok(Some(bytes))
}

impl MediaSessions for WinMediaSessions {
    fn watch(&self, changed: MediaChanged) -> Result<(), String> {
        let mut state = self.lock();
        let manager = Self::manager(&mut state).map_err(|e| sentence(&e))?;
        if state.manager_tokens.is_none() {
            let sessions = manager.SessionsChanged(&TypedEventHandler::new({
                let changed = changed.clone();
                move |_, _| {
                    changed();
                    Ok(())
                }
            }));
            let current = manager.CurrentSessionChanged(&TypedEventHandler::new({
                let changed = changed.clone();
                move |_, _| {
                    changed();
                    Ok(())
                }
            }));
            match (sessions, current) {
                (Ok(a), Ok(b)) => state.manager_tokens = Some((a, b)),
                (a, b) => {
                    if let Ok(a) = a {
                        let _ = manager.RemoveSessionsChanged(a);
                    }
                    if let Ok(b) = b {
                        let _ = manager.RemoveCurrentSessionChanged(b);
                    }
                    return Err("Windows gives no media session events here".into());
                }
            }
        }
        state.changed = Some(changed);
        let _ = Self::current_session(&mut state);
        Ok(())
    }

    fn unwatch(&self) {
        let mut state = self.lock();
        Self::drop_session(&mut state);
        if let (Some(manager), Some((a, b))) = (state.manager.clone(), state.manager_tokens.take()) {
            let _ = manager.RemoveSessionsChanged(a);
            let _ = manager.RemoveCurrentSessionChanged(b);
        }
        state.changed = None;
        // Nothing of WinRT is kept while the feature is off.
        state.manager = None;
    }

    fn current(&self) -> Result<Option<MediaSnapshot>, String> {
        let mut state = self.lock();
        let session = Self::current_session(&mut state).map_err(|e| sentence(&e))?;
        match session {
            Some(s) => read(&s).map(Some).map_err(|e| sentence(&e)),
            None => Ok(None),
        }
    }

    fn thumbnail(&self) -> Option<Vec<u8>> {
        let mut state = self.lock();
        let session = Self::current_session(&mut state).ok()??;
        thumbnail_of(&session).ok().flatten()
    }

    fn control(&self, request: MediaRequest) -> Result<(), String> {
        let mut state = self.lock();
        let session = Self::current_session(&mut state)
            .map_err(|e| sentence(&e))?
            .ok_or_else(|| "nothing is playing".to_string())?;
        let done = match request {
            MediaRequest::PlayPause => session.TryTogglePlayPauseAsync(),
            MediaRequest::Play => session.TryPlayAsync(),
            MediaRequest::Pause => session.TryPauseAsync(),
            MediaRequest::Next => session.TrySkipNextAsync(),
            MediaRequest::Previous => session.TrySkipPreviousAsync(),
            MediaRequest::Stop => session.TryStopAsync(),
            MediaRequest::Seek { .. } => return Err("seeking is not offered".into()),
        };
        match done.and_then(|op| op.join()) {
            Ok(true) => Ok(()),
            Ok(false) => Err("the app refused".into()),
            Err(e) => Err(sentence(&e)),
        }
    }
}

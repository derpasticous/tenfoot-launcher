//! Feature C: automatic fullscreen takeover, as pure rules over a window list
//! (find the main window in the process tree for up to 15 s, bring it to the
//! front, make it fullscreen per the app's `FullscreenMode`, restore it when it
//! leaves fullscreen or loses focus, rate-limited; the Home button always wins).
//!
//! Owned by the launch-and-fullscreen agent in Wave 2. Tests use
//! `platform::fake::windows`.

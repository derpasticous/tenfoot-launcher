//! Weather cache and request (plan §4.12): Open-Meteo daily forecast, 5 days,
//! at most every 30 minutes, last answer kept on disk.
//!
//! Owned by the app-shell agent in Wave 2; the UI-side shape is
//! `launcher/ui/src/core/data/types.ts` (`Weather`), see `docs/contracts.md` §6.

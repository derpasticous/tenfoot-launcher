//! The games installed on this PC, read from each store's own files. Nothing
//! here changes a file, signs in or asks the internet. One module per store
//! (`docs/research/games-2026-12.md` says where each keeps its games); Steam
//! is the first.

pub mod steam;
mod vdf;

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::config::ConfigPaths;
use crate::files::JpegSize;

/// The store a game came from, and the one that starts it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GameStore {
    Steam,
}

/// One installed game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    pub store: GameStore,
    /// The store's own number or name for it.
    pub key: String,
    pub name: String,
    /// Where it is installed: the windows of programs in here are the game's.
    pub folder: PathBuf,
    /// The tall box picture, when the store has one on this PC.
    pub cover: Option<PathBuf>,
    /// Seconds since 1970; `None` when it was never played here.
    pub last_played: Option<u64>,
}

/// What every game's ID starts with, in `state`, `running`, `launchFailed`
/// and `appExited`. Not a possible ID of a tile.
const GAME_ID: &str = "@game:";

/// Whether an app ID is a game's ([`Game::id`]).
pub fn is_game(app_id: &str) -> bool {
    app_id.starts_with(GAME_ID)
}

impl GameStore {
    /// As people know it.
    pub fn title(self) -> &'static str {
        match self {
            GameStore::Steam => "Steam",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            GameStore::Steam => "steam",
        }
    }
}

/// A cover as the screen gets it: sharp on the Games wall, and small enough
/// that a hundred of them fit in memory.
const COVER: JpegSize = (300, 450);

impl Game {
    /// The same on every look, so a hidden or open game stays known.
    pub fn id(&self) -> String {
        format!("{GAME_ID}{}:{}", self.store.name(), self.key)
    }

    /// What Windows opens to start it.
    pub fn address(&self) -> Option<String> {
        match self.store {
            GameStore::Steam => steam::start_address(&self.key),
        }
    }

    /// Tenfoot's own small copy of the cover, when it was made already.
    pub fn small_cover(&self, paths: &ConfigPaths) -> Option<PathBuf> {
        let file = crate::files::small_copy_path(&paths.games_cache_dir(), self.cover.as_deref()?, COVER)?;
        file.is_file().then_some(file)
    }

    /// Makes [`Game::small_cover`]. The store's own file is only read.
    pub fn make_small_cover(&self, paths: &ConfigPaths) -> Result<PathBuf, String> {
        let cover = self.cover.as_deref().ok_or("no cover")?;
        crate::files::small_copy(&paths.games_cache_dir(), cover, COVER)
    }
}

/// The game played last first, then those never played, by name.
pub fn in_order(games: &mut [Game]) {
    games.sort_by_cached_key(|g| (std::cmp::Reverse(g.last_played), g.name.to_lowercase()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_played_game_is_first_and_the_rest_go_by_name() {
        let game = |name: &str, last_played| Game {
            store: GameStore::Steam,
            key: name.into(),
            name: name.into(),
            folder: PathBuf::new(),
            cover: None,
            last_played,
        };
        let mut games = [game("beta", None), game("Old", Some(5)), game("Alpha", None), game("New", Some(9))];
        in_order(&mut games);
        assert_eq!(games.map(|g| g.name), ["New", "Old", "Alpha", "beta"]);
    }
}

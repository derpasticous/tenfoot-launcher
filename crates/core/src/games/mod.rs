//! The games installed on this PC, read from each store's own files. Nothing
//! here changes a file, signs in or asks the internet. One module per store
//! (`docs/research/games-2026-12.md` says where each keeps its games); Steam
//! is the first.

pub mod steam;
mod vdf;

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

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

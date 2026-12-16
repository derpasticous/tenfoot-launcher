//! Steam's installed games: the library folders in `libraryfolders.vdf`, one
//! `appmanifest_<number>.acf` per game, and the box pictures Steam keeps for
//! its own library. Works with Steam closed and without an account.

use std::path::{Path, PathBuf};

use super::vdf::{self, Block, Value};
use super::{Game, GameStore};

/// `StateFlags`: the game is complete and can start (an update may wait).
const INSTALLED: u64 = 4;
/// Steamworks' shared files: the one entry that is never a game, by number.
const SHARED_FILES: &str = "228980";
/// Steam's own tools have no mark in these files: they go by their names.
const TOOLS: [&str; 4] = ["Steamworks ", "Steam Linux Runtime", "Proton ", "SteamVR"];

/// Whether the Steam in this folder can be read: its list of library folders
/// is missing (Steam was never opened) or makes sense.
pub fn readable(steam: &Path) -> bool {
    let list = steam.join("steamapps").join("libraryfolders.vdf");
    !list.exists() || read(&list).is_some_and(|l| l.block("libraryfolders").is_some())
}

/// Every installed game of the Steam in this folder. A file that does not
/// read is left out: Steam may be writing it, and the next look has it.
pub fn installed(steam: &Path) -> Vec<Game> {
    let mut games: Vec<Game> = Vec::new();
    for library in libraries(steam) {
        let apps = library.join("steamapps");
        let Ok(files) = std::fs::read_dir(&apps) else { continue };
        for file in files.flatten() {
            let name = file.file_name();
            let Some(name) = name.to_str() else { continue };
            if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                continue;
            }
            if let Some(game) = read(&file.path()).and_then(|f| game(&f, &apps, steam))
                && !games.iter().any(|g| g.key == game.key)
            {
                games.push(game);
            }
        }
    }
    super::in_order(&mut games);
    games
}

/// What Windows opens to start a game. `None` for anything but a number, so
/// nothing else can get into the address.
pub fn start_address(key: &str) -> Option<String> {
    is_number(key).then(|| format!("steam://rungameid/{key}"))
}

fn is_number(key: &str) -> bool {
    (1..=10).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_digit())
}

fn read(file: &Path) -> Option<Block> {
    vdf::parse(&String::from_utf8_lossy(&std::fs::read(file).ok()?))
}

/// Steam's own folder first, then the others it knows.
fn libraries(steam: &Path) -> Vec<PathBuf> {
    let mut found = vec![steam.to_path_buf()];
    let list = ["steamapps", "config"].iter().find_map(|f| read(&steam.join(f).join("libraryfolders.vdf")));
    let Some(list) = list else { return found };
    for (number, value) in list.block("libraryfolders").into_iter().flat_map(Block::pairs) {
        // Older Steams wrote the path itself; other keys there are not folders.
        let path = match value {
            Value::Block(folder) => folder.text("path"),
            Value::Text(path) if is_number(number) => Some(path.as_str()),
            Value::Text(_) => None,
        };
        let Some(path) = path.map(PathBuf::from) else { continue };
        if !found.iter().any(|f| same(f, &path)) {
            found.push(path);
        }
    }
    found
}

/// Windows writes the same folder with other capitals.
fn same(a: &Path, b: &Path) -> bool {
    a == b || (cfg!(windows) && a.as_os_str().eq_ignore_ascii_case(b.as_os_str()))
}

fn game(file: &Block, apps: &Path, steam: &Path) -> Option<Game> {
    let state = file.block("AppState")?;
    let key = state.text("appid").filter(|k| is_number(k))?;
    let name = state.text("name")?.trim();
    let complete = state.text("StateFlags")?.parse::<u64>().ok()? & INSTALLED != 0;
    if !complete || name.is_empty() || key == SHARED_FILES || TOOLS.iter().any(|t| name.starts_with(t)) {
        return None;
    }
    // One folder name: anything else could lead out of the library.
    let folder = state.text("installdir").filter(|d| !d.is_empty() && !d.contains(['/', '\\', ':']) && *d != "..")?;
    Some(Game {
        store: GameStore::Steam,
        key: key.into(),
        name: name.into(),
        folder: apps.join("common").join(folder),
        cover: cover(&steam.join("appcache").join("librarycache"), key),
        last_played: state.text("LastPlayed").and_then(|t| t.parse().ok()).filter(|&t| t > 0),
    })
}

/// The tall picture: `<number>/library_600x900.jpg`, in a folder with a long
/// name below that in newer Steams, `<number>_library_600x900.jpg` in old ones.
fn cover(cache: &Path, key: &str) -> Option<PathBuf> {
    const NAMES: [&str; 2] = ["library_600x900.jpg", "library_capsule.jpg"];
    let folder = cache.join(key);
    let in_folder = |f: &Path| NAMES.iter().map(|n| f.join(n)).find(|p| p.is_file());
    in_folder(&folder)
        .or_else(|| {
            let below = std::fs::read_dir(&folder).ok()?;
            below.flatten().map(|f| f.path()).filter(|p| p.is_dir()).find_map(|p| in_folder(&p))
        })
        .or_else(|| Some(cache.join(format!("{key}_{}", NAMES[0]))).filter(|p| p.is_file()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: PathBuf, text: &str) {
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
        std::fs::write(path, text).expect("the file");
    }

    fn manifest(library: &Path, key: &str, name: &str, flags: u64, dir: &str, played: u64) {
        write(
            library.join(format!("steamapps/appmanifest_{key}.acf")),
            &format!(
                "\"AppState\"\n{{\n\"appid\" \"{key}\"\n\"name\" \"{name}\"\n\"StateFlags\" \"{flags}\"\n\"installdir\" \"{dir}\"\n\"LastPlayed\" \"{played}\"\n}}"
            ),
        );
    }

    #[test]
    fn games_of_every_library_with_their_covers_and_no_tools() {
        let temp = std::env::temp_dir().join(format!("tenfoot-steam-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp);
        let (steam, other) = (temp.join("Steam"), temp.join("Games"));
        let path = |p: &Path| p.display().to_string().replace('\\', "\\\\");
        write(
            steam.join("steamapps/libraryfolders.vdf"),
            &format!(
                "\"libraryfolders\" {{ \"contentstatsid\" \"77\" \"0\" {{ \"path\" \"{}\" }} \"1\" {{ \"path\" \"{}\" }} \"2\" {{ \"path\" \"Z:\\\\gone\" }} }}",
                path(&steam),
                path(&other)
            ),
        );
        manifest(&steam, "10", "Harbour Lights", 4, "Harbour", 50);
        manifest(&steam, "228980", "Steamworks Common Redistributables", 4, "Steamworks Shared", 0);
        manifest(&steam, "11", "Proton 9.0", 4, "Proton 9.0", 0);
        manifest(&steam, "12", "Half Downloaded", 1026, "Half", 0);
        manifest(&other, "13", "Night Train", 6, "Train", 90);
        manifest(&other, "14", "Outside", 4, r"..\\..\\Windows", 0);
        manifest(&other, "10", "Harbour Lights", 4, "Harbour", 50);
        write(other.join("steamapps/appmanifest_15.acf"), "\"AppState\" { \"appid\"");
        let cache = steam.join("appcache/librarycache");
        write(cache.join("10/library_600x900.jpg"), "");
        write(cache.join("13/0a1b/library_600x900.jpg"), "");

        let games = installed(&steam);
        let names: Vec<_> = games.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["Night Train", "Harbour Lights"], "the last played first");
        assert_eq!(games[0].folder, other.join("steamapps").join("common").join("Train"));
        assert_eq!(games[0].cover.as_deref(), Some(&*cache.join("13").join("0a1b").join("library_600x900.jpg")));
        assert_eq!(games[1].cover.as_deref(), Some(&*cache.join("10").join("library_600x900.jpg")));
        assert!(installed(&temp.join("none")).is_empty());
        std::fs::remove_dir_all(&temp).expect("the folder goes");
    }

    #[test]
    fn only_a_number_gets_into_the_address() {
        assert_eq!(start_address("620").as_deref(), Some("steam://rungameid/620"));
        for bad in ["", "62 0", "620/../x", "-1", "12345678901", "٣"] {
            assert_eq!(start_address(bad), None, "{bad}");
        }
    }

    /// Reads a real Steam (`STEAM_DIR`) and prints only numbers.
    #[test]
    #[ignore = "needs a Steam: STEAM_DIR"]
    fn a_real_steam() {
        let games = installed(Path::new(&std::env::var("STEAM_DIR").expect("STEAM_DIR")));
        let (covers, folders) =
            (games.iter().filter(|g| g.cover.is_some()).count(), games.iter().filter(|g| g.folder.is_dir()).count());
        println!("{} games, {covers} covers, {folders} folders", games.len());
        assert!(!games.is_empty());
    }
}

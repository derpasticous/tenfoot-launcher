//! Packs that stopped working, remembered so the next start does not load the
//! same broken pack again (and fall back again) until the pack changes.
//!
//! The file is `shell-pack-failures.json` in the config folder, next to the
//! weather cache and the other state the launcher keeps there
//! (`%APPDATA%\tv-launcher`, or `TV_LAUNCHER_CONFIG`). One entry per pack
//! folder: a fingerprint of the folder's files (names, sizes and times
//! changed), the reason in plain words, and when. Any change to the pack's
//! files (a new version copied in, an edit) changes the fingerprint, and the
//! pack is tried again. Deleting the file forgets every failure.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use launcher_core::config::{read_json, write_json};
use serde::{Deserialize, Serialize};

pub const FILE: &str = "shell-pack-failures.json";
/// A guard against a folder full of files (a pack holds at most 64).
const MAX_ENTRIES: usize = 4096;

#[derive(Debug, Default, Serialize, Deserialize)]
struct Failures {
    packs: BTreeMap<String, Record>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Record {
    fingerprint: String,
    reason: String,
    /// Unix time in seconds.
    at: u64,
}

fn key(folder: &Path) -> String {
    let absolute = std::path::absolute(folder).unwrap_or_else(|_| folder.to_path_buf());
    super::load::normalize(&absolute).to_string_lossy().into_owned()
}

/// FNV-1a: small, and the same in every build (std's hasher may change).
fn fnv(hash: &mut u64, bytes: &[u8]) {
    for b in bytes {
        *hash ^= u64::from(*b);
        *hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
}

/// A fingerprint of every file in `folder`: its path in the pack, its size
/// and when it was last changed. None when the folder cannot be read.
pub fn fingerprint(folder: &Path) -> Option<String> {
    let mut files = Vec::new();
    let mut dirs = vec![folder.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).ok()?.flatten() {
            if files.len() + dirs.len() > MAX_ENTRIES {
                return None;
            }
            let path = entry.path();
            let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
            if meta.is_dir() {
                dirs.push(path);
                continue;
            }
            let changed = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).unwrap_or_default();
            let name = path.strip_prefix(folder).unwrap_or(&path).to_string_lossy().replace('\\', "/");
            files.push((name, meta.len(), changed.as_nanos()));
        }
    }
    files.sort();
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for (name, len, changed) in &files {
        fnv(&mut hash, name.as_bytes());
        fnv(&mut hash, &[0]);
        fnv(&mut hash, &len.to_le_bytes());
        fnv(&mut hash, &changed.to_le_bytes());
    }
    Some(format!("{hash:016x}"))
}

fn read(store: &Path) -> Failures {
    match read_json::<Failures>(store) {
        Ok(found) => found.unwrap_or_default(),
        Err(e) => {
            println!("The list of shell packs that stopped working could not be read ({e}); it starts again.");
            Failures::default()
        }
    }
}

/// Why the pack in `folder` stopped working, if it did and has not changed since.
pub fn remembered(store: &Path, folder: &Path) -> Option<String> {
    let record = read(store).packs.remove(&key(folder))?;
    (fingerprint(folder)? == record.fingerprint).then_some(record.reason)
}

/// Remembers that the pack in `folder`, as it is now, stopped working.
pub fn remember(store: &Path, folder: &Path, reason: &str) {
    let Some(fingerprint) = fingerprint(folder) else { return };
    let mut failures = read(store);
    let at = std::time::SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    failures.packs.insert(key(folder), Record { fingerprint, reason: reason.to_string(), at });
    if let Err(e) = write_json(store, &failures) {
        println!("Could not remember that the shell pack stopped working ({e}).");
    }
}

/// Where the list is kept: the config folder (None without one).
pub fn store() -> Option<PathBuf> {
    launcher_core::config::ConfigPaths::from_env().map(|p| p.root.join(FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tenfoot-failures-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("pack")).expect("a temp folder");
        dir
    }

    #[test]
    fn a_failure_is_remembered_until_the_pack_changes() {
        let dir = temp("changes");
        let (pack, store) = (dir.join("pack"), dir.join(FILE));
        std::fs::write(pack.join("shell.slint"), "export component Home {}").expect("written");
        assert_eq!(remembered(&store, &pack), None);
        remember(&store, &pack, "no item could take the focus");
        assert_eq!(remembered(&store, &pack).as_deref(), Some("no item could take the focus"));
        // A new file (or an edited one) is a different pack: try it again.
        std::fs::write(pack.join("README.md"), "fixed").expect("written");
        assert_eq!(remembered(&store, &pack), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_fingerprint_sees_sizes_and_names() {
        let dir = temp("fingerprint");
        let pack = dir.join("pack");
        std::fs::write(pack.join("a.slint"), "x").expect("written");
        let one = fingerprint(&pack);
        std::fs::write(pack.join("a.slint"), "xy").expect("written");
        let two = fingerprint(&pack);
        assert!(one.is_some() && one != two);
        assert_eq!(fingerprint(&dir.join("missing")), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_broken_list_starts_again() {
        let dir = temp("broken");
        let (pack, store) = (dir.join("pack"), dir.join(FILE));
        std::fs::write(&store, "not json").expect("written");
        assert_eq!(remembered(&store, &pack), None);
        remember(&store, &pack, "slow");
        assert_eq!(remembered(&store, &pack).as_deref(), Some("slow"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

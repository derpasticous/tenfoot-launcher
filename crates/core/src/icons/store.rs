//! The icon cache in the config folder (`docs/contracts.md` §3): `icons/auto/`
//! for icons found automatically, `icons/custom/` for the owner's choices.
//!
//! Files are `<app id>-<8 hex digits of the content>.png`, so a changed icon
//! gets a new name and the UI never shows a stale cached picture. Saving an
//! app's icon removes its older files in the same folder.

use std::fs;
use std::path::{Path, PathBuf};

use image::RgbaImage;

use super::picture;
use crate::config::ConfigPaths;

/// Which half of the cache.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shelf {
    Auto,
    Custom,
}

impl Shelf {
    fn folder(self) -> &'static str {
        match self {
            Shelf::Auto => "auto",
            Shelf::Custom => "custom",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconStore {
    root: PathBuf,
}

impl IconStore {
    pub fn new(paths: &ConfigPaths) -> IconStore {
        IconStore { root: paths.icons_dir() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Writes a square icon (at most 512 x 512) and returns its path inside the cache (`auto/x-1a2b3c4d.png`).
    pub fn save(&self, shelf: Shelf, id: &str, icon: &RgbaImage) -> Result<String, String> {
        if !crate::apps::is_valid_id(id) {
            return Err(format!("app ID \"{id}\" is not valid"));
        }
        let png = picture::encode_png(icon);
        let name = format!("{id}-{:08x}.png", fnv32(&png));
        let dir = self.root.join(shelf.folder());
        let fail = |e: std::io::Error| format!("the icon could not be saved in {} ({e})", dir.display());
        fs::create_dir_all(&dir).map_err(fail)?;
        let path = dir.join(&name);
        let tmp = dir.join(format!("{name}.tmp"));
        fs::write(&tmp, &png).map_err(fail)?;
        fs::rename(&tmp, &path).map_err(fail)?;
        self.remove_except(shelf, id, Some(&name));
        Ok(format!("{}/{name}", shelf.folder()))
    }

    /// Removes every cached icon of `id` on that shelf.
    pub fn remove(&self, shelf: Shelf, id: &str) {
        self.remove_except(shelf, id, None);
    }

    fn remove_except(&self, shelf: Shelf, id: &str, keep: Option<&str>) {
        let Ok(entries) = fs::read_dir(self.root.join(shelf.folder())) else { return };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if Some(name.as_str()) != keep && icon_owner(&name) == Some(id) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    /// The full path of a cache path from an app file. `None` for anything
    /// that tries to leave the cache (`..`, `\`, drive letters, other folders).
    pub fn path_of(&self, file: &str) -> Option<PathBuf> {
        let (shelf, name) = file.split_once('/')?;
        let safe_name = !name.is_empty()
            && !name.starts_with('.')
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
        (matches!(shelf, "auto" | "custom") && safe_name && !name.contains(".."))
            .then(|| self.root.join(shelf).join(name))
    }

    /// Reads a cached icon.
    pub fn load(&self, file: &str) -> Result<RgbaImage, String> {
        let path = self.path_of(file).ok_or_else(|| format!("\"{file}\" is not a path in the icon cache"))?;
        let bytes = fs::read(&path).map_err(|e| format!("{} could not be read ({e})", path.display()))?;
        picture::decode(&bytes)
    }
}

/// `"roku-channel-0a1b2c3d.png"` -> `Some("roku-channel")`.
fn icon_owner(name: &str) -> Option<&str> {
    let stem = name.strip_suffix(".png")?;
    let (id, hash) = stem.rsplit_once('-')?;
    (hash.len() == 8 && hash.bytes().all(|b| b.is_ascii_hexdigit())).then_some(id)
}

/// FNV-1a: a short content tag for file names (not a security hash).
pub fn fnv32(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5u32, |h, b| (h ^ u32::from(*b)).wrapping_mul(0x0100_0193))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use image::Rgba;

    pub(crate) fn temp_paths(name: &str) -> ConfigPaths {
        let dir = std::env::temp_dir().join(format!("tvl-icons-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        ConfigPaths::new(dir)
    }

    #[test]
    fn saves_replaces_and_removes() {
        let paths = temp_paths("store");
        let store = IconStore::new(&paths);
        let red = RgbaImage::from_pixel(8, 8, Rgba([255, 0, 0, 255]));
        let blue = RgbaImage::from_pixel(8, 8, Rgba([0, 0, 255, 255]));
        let first = store.save(Shelf::Custom, "tv", &red).unwrap();
        assert!(first.starts_with("custom/tv-") && first.ends_with(".png"), "{first}");
        // Another app whose ID starts the same way is never touched.
        let other = store.save(Shelf::Custom, "tv-news", &red).unwrap();
        let second = store.save(Shelf::Custom, "tv", &blue).unwrap();
        assert_ne!(first, second);
        assert!(store.path_of(&first).is_some_and(|p| !p.exists()), "the older file is gone");
        assert_eq!(store.load(&second).unwrap(), blue);
        assert!(store.path_of(&other).unwrap().exists());
        store.remove(Shelf::Custom, "tv");
        assert!(!store.path_of(&second).unwrap().exists());
        assert!(store.path_of(&other).unwrap().exists());
        assert!(store.save(Shelf::Auto, "../evil", &red).is_err());
        let _ = fs::remove_dir_all(&paths.root);
    }

    #[test]
    fn paths_cannot_leave_the_cache() {
        let store = IconStore::new(&ConfigPaths::new("C:/cfg"));
        assert!(store.path_of("auto/youtube-01234567.png").is_some());
        assert!(store.path_of("custom/youtube.png").is_some());
        for bad in [
            "../x.png",
            "auto/../x.png",
            "auto/..",
            "wallpapers/x.png",
            "auto/a\\b.png",
            "auto/c:x.png",
            "auto/",
            "x.png",
            "/auto/x.png",
        ] {
            assert!(store.path_of(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn owner_of_a_file_name() {
        assert_eq!(icon_owner("roku-channel-0a1b2c3d.png"), Some("roku-channel"));
        assert_eq!(icon_owner("roku-channel.png"), None);
        assert_eq!(icon_owner("tv-0a1b2c3d.png.tmp"), None);
    }
}

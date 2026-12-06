//! Tauri build script.
//!
//! The Windows resource compiler cannot read a path with an apostrophe in it:
//! tauri-winres canonicalizes the icon path and escapes `'` as `\'`, which the
//! compiler rejects. This repository may live under a folder such as
//! "...Children's Home...", so in that case the icon is first copied to a
//! scratch folder under the system temp folder and used from there.

use std::path::{Path, PathBuf};

fn main() {
    let icon = Path::new(env!("CARGO_MANIFEST_DIR")).join("icons").join("icon.ico");
    println!("cargo:rerun-if-changed={}", icon.display());
    let mut windows = tauri_build::WindowsAttributes::new();
    if let Some(copy) = apostrophe_free_copy(&icon) {
        windows = windows.window_icon_path(copy);
    }
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
        .expect("tauri build step failed");
}

fn apostrophe_free_copy(icon: &Path) -> Option<PathBuf> {
    if !icon.to_string_lossy().contains('\'') {
        return None;
    }
    let dir = std::env::temp_dir().join("tv-launcher-build");
    if dir.to_string_lossy().contains('\'') {
        return None;
    }
    std::fs::create_dir_all(&dir).ok()?;
    let copy = dir.join("spike-home-screen-icon.ico");
    std::fs::copy(icon, &copy).ok()?;
    Some(copy)
}

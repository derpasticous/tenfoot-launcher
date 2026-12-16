//! The person's pictures on screen: the daemon reads and shrinks them
//! (`files {action: picture}`) and names a file in Tenfoot's own cache; only
//! that folder is read here. Offline a drawn landscape stands in.

use std::path::Path;

use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

use crate::screens::Shared;

/// The picture the daemon made ready for `path`.
pub fn load(shared: &Shared, path: &str, file: &str) -> Option<Image> {
    if shared.offline {
        return Some(sample(path));
    }
    let (folder, file) = (shared.paths.as_ref()?.pictures_cache_dir(), Path::new(file));
    if file.parent() != Some(folder.as_path()) {
        return None;
    }
    Image::load_from_path(file).ok()
}

/// A game's cover the daemon made ready; offline a drawn one.
pub fn load_cover(shared: &Shared, name: &str, file: &str) -> Option<Image> {
    if shared.offline {
        return Some(sample(name));
    }
    let (folder, file) = (shared.paths.as_ref()?.games_cache_dir(), Path::new(file));
    if file.parent() != Some(folder.as_path()) {
        return None;
    }
    Image::load_from_path(file).ok()
}

/// Sky, sun and hills, a little different for every name.
fn sample(name: &str) -> Image {
    const W: u32 = 960;
    const H: u32 = 640;
    let seed = name.bytes().fold(7_u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    let part = |shift: u32| (seed >> shift & 15) as f32 / 15.0;
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t.clamp(0.0, 1.0));
    let (top, low) = ([38.0 + 60.0 * part(0), 92.0, 168.0], [250.0, 186.0 - 40.0 * part(4), 120.0 + 60.0 * part(8)]);
    let (sun_x, sun_y) = (0.2 + 0.6 * part(12), 0.34 + 0.2 * part(16));
    let mut pixels = SharedPixelBuffer::<Rgba8Pixel>::new(W, H);
    for (i, pixel) in pixels.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = ((i as u32 % W) as f32 / W as f32, (i as u32 / W) as f32 / H as f32);
        let mut c = mix(top, low, y / 0.72);
        let sun = ((x - sun_x) * 1.5).hypot(y - sun_y);
        c = mix(c, [255.0, 244.0, 214.0], (0.085 - sun) * 90.0);
        for (n, ink) in [[74.0, 96.0, 128.0], [44.0, 70.0, 84.0], [20.0, 38.0, 44.0]].into_iter().enumerate() {
            let n = n as f32;
            let wave = (x * (5.0 + 2.0 * n) + 6.0 * part(20) + n * 2.0).sin() * 0.045 + (x * 13.0 + n).sin() * 0.014;
            if y > 0.62 + 0.12 * n + wave {
                c = ink;
            }
        }
        *pixel = Rgba8Pixel::new(c[0] as u8, c[1] as u8, c[2] as u8, 255);
    }
    Image::from_rgba8(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_tenfoots_own_cache_is_read() {
        let paths = launcher_core::config::ConfigPaths::new(Path::new("does-not-exist"));
        let shared = Shared { paths: Some(paths), ..Shared::default() };
        assert!(load(&shared, r"E:\a.jpg", r"E:\a.jpg").is_none());
        assert!(load(&Shared::default(), r"E:\a.jpg", r"E:\a.jpg").is_none(), "no config folder");
        let offline = Shared { offline: true, ..Shared::default() };
        assert!(load(&offline, r"E:\a.jpg", "").is_some());
    }
}

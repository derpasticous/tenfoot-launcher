//! Crossbar's background, as the owner's design draws it: a slanted gradient
//! made from the skin's background colour, lighter by day than by night, and
//! two ribbons of fine lines with a few specks of light over it.
//!
//! The gradient is painted once (and again when its colour, size or hour
//! changes). The ribbons are a picture of their own, only as high as they
//! reach, painted 20 times a second while they move.

use std::cell::RefCell;
use std::f32::consts::{PI, TAU};
use std::rc::Rc;

use slint::{ComponentHandle, Image, Rgb8Pixel, Rgba8Pixel, SharedPixelBuffer};

use crate::{AppWindow, CrossbarState, NowPlaying, Tokens};

/// Never painted larger than this; a 4K screen stretches it.
const MOST: (u32, u32) = (1920, 1080);
/// Where the ribbons' picture lies, as shares of the height.
pub const TOP: f32 = 0.36;
pub const TALL: f32 = 0.5;
/// The moment of the still picture (ms).
const STILL: f32 = 9_000.0;
const LINES: usize = 16;
const SPECKS: u32 = 42;
/// The disc turns once in this long (ms).
const DISC_TURN: f32 = 8_000.0;
/// The glow breathes once in this long (ms).
const BREATH: f32 = 2_800.0;
/// The cover on the disc, in pixels.
const COVER: u32 = 96;

/// How light it is outside, 0 to 1: least at three at night.
fn day(hour: f32) -> f32 {
    0.5 - 0.5 * ((hour - 3.0) / 24.0 * TAU).cos()
}

fn now() -> f32 {
    use chrono::Timelike;
    let t = chrono::Local::now();
    // By the quarter hour: it is painted again only when this changes.
    (t.hour() as f32 * 4.0 + (t.minute() / 15) as f32) / 4.0
}

fn to_hsl([r, g, b]: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = [r, g, b].map(|v| f32::from(v) / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let (l, d) = ((max + min) / 2.0, max - min);
    if d < 1e-4 {
        return [0.0, 0.0, l * 100.0];
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-4);
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    [h * 60.0, s * 100.0, l * 100.0]
}

fn to_rgb([h, s, l]: [f32; 3]) -> [f32; 3] {
    let (s, l) = (s.clamp(0.0, 100.0) / 100.0, l.clamp(0.0, 100.0) / 100.0);
    let a = s * l.min(1.0 - l);
    [0.0, 8.0, 4.0].map(|n: f32| {
        let k = (n + h / 30.0).rem_euclid(12.0);
        (l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)) * 255.0
    })
}

/// The gradient: lighter at the top left, darker at the bottom right, with a
/// soft light over the top left corner. The design's top is 11 lighter; 4
/// keeps white words readable on every colour at noon.
fn gradient(w: u32, h: u32, base: [u8; 3], day: f32) -> SharedPixelBuffer<Rgb8Pixel> {
    const LIGHTER: f32 = 4.0;
    const DARKER: f32 = 13.0;
    const LIGHT: f32 = 0.04;
    /// A second, small light in the corner itself, where no words are.
    const CORNER: f32 = 0.75;
    let [hue, s, l] = to_hsl(base);
    let l = l * (0.74 + 0.3 * day);
    let stops = [
        to_rgb([hue - 4.0, s, l + LIGHTER * (l / 20.0).min(1.0)]),
        to_rgb([hue, s, l]),
        to_rgb([hue + 8.0, s * 0.9, (l - DARKER).max(l.min(4.0))]),
    ];
    let bright = to_rgb([hue - 8.0, s * 0.85, l + 22.0]);
    let (fw, fh) = (w as f32, h as f32);
    let (dx, dy) = (fw * 0.25, fh);
    let long = dx * dx + dy * dy;
    let (cx, cy, reach) = (fw * 0.12, fh * -0.15, fw * 0.95);
    let (kx, ky, near) = (fw * -0.04, fh * -0.16, fw * 0.37);
    let mut out = SharedPixelBuffer::<Rgb8Pixel>::new(w, h);
    let mut noise = 0x9E37_79B9_u32;
    for (i, p) in out.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = ((i as u32 % w) as f32, (i as u32 / w) as f32);
        let t = ((x * dx + y * dy) / long).clamp(0.0, 1.0) * 2.0;
        let (a, b, t) = if t < 1.0 { (stops[0], stops[1], t) } else { (stops[1], stops[2], t - 1.0) };
        let light = LIGHT * (1.0 - (x - cx).hypot(y - cy) / reach).max(0.0);
        let corner = CORNER * (1.0 - (x - kx).hypot(y - ky) / near).max(0.0).powi(2);
        // A grain of less than one step: no bands.
        noise ^= noise << 13;
        noise ^= noise >> 17;
        noise ^= noise << 5;
        let grain = (noise >> 24) as f32 / 256.0;
        let c = [0, 1, 2].map(|k| {
            let v = a[k] + (b[k] - a[k]) * t;
            let v = v + (bright[k] - v) * corner;
            (v + (255.0 - v) * light + grain) as u8
        });
        *p = Rgb8Pixel::new(c[0], c[1], c[2]);
    }
    out
}

/// White light on nothing, premultiplied.
struct Light<'a> {
    pixels: &'a mut [Rgba8Pixel],
    w: usize,
    h: usize,
}

impl Light<'_> {
    fn add(&mut self, x: usize, y: i32, strength: f32) {
        if x < self.w && (0..self.h as i32).contains(&y) {
            let p = &mut self.pixels[y as usize * self.w + x];
            let a = p.a.saturating_add((strength * 255.0 + 0.5) as u8);
            *p = Rgba8Pixel { r: a, g: a, b: a, a };
        }
    }
}

/// One of the two ribbons at `t` ms. `back`: the lower, fainter one.
fn ribbon(light: &mut Light, height: f32, t: f32, back: bool) {
    let (mid, tall, speed, waves, phase, fill, edge) =
        if back { (0.66, 0.07, -0.00013, 1.7, 2.0, 0.045, 0.16) } else { (0.6, 0.1, 0.0001, 2.3, 0.0, 0.07, 0.24) };
    let (mid, tall, top) = (mid * height, tall * height, TOP * height);
    let w = light.w;
    let half = LINES as f32 / 2.0;
    // Each line is the same two waves a little later: sin(a + b) taken apart
    // once, so a line costs no sine of its own.
    let turns: [[f32; 5]; LINES] = std::array::from_fn(|k| {
        let k = k as f32;
        let ((s1, c1), (s2, c2)) = ((k * 0.035).sin_cos(), (k * 0.09).sin_cos());
        [s1, c1, s2, c2, k - half]
    });
    let strength: [f32; LINES] = std::array::from_fn(|k| {
        let at = k as f32 / (LINES - 1) as f32;
        if k == 0 || k == LINES - 1 { edge } else { 0.035 + 0.05 * (at * PI).sin() }
    });
    for x in 0..w {
        let q = x as f32 / w as f32;
        let (s1, c1) = (q * waves * PI + t * speed + phase).sin_cos();
        let (s2, c2) = (q * PI * waves * 0.55 - t * speed * 1.6 + phase).sin_cos();
        let apart = height * 0.0045 * (1.0 + (t * 0.00008 + q * 4.0 + phase).sin());
        let at = |[ks1, kc1, ks2, kc2, k]: [f32; 5]| {
            mid + tall * (s1 * kc1 + c1 * ks1) + tall * 0.55 * (s2 * kc2 + c2 * ks2) + k * apart - top
        };
        let ends = (at(turns[0]), at(turns[LINES - 1]));
        for y in ends.0.min(ends.1).ceil() as i32..=ends.0.max(ends.1).floor() as i32 {
            let from = ((y as f32 + top - mid) / (tall * 2.2)).abs();
            light.add(x, y, fill * (1.0 - from).max(0.0));
        }
        for (turn, strength) in turns.iter().zip(strength) {
            let y = at(*turn);
            let (row, part) = (y.floor(), y - y.floor());
            light.add(x, row as i32, strength * (1.0 - part));
            light.add(x, row as i32 + 1, strength * part);
        }
    }
}

fn specks(light: &mut Light, height: f32, t: f32) {
    let width = light.w as f32;
    for i in 0..SPECKS {
        let part = |salt: u32| {
            let v = (i * 31 + 7 + salt * 977).wrapping_mul(0x9E37_79B1);
            ((v ^ (v >> 15)).wrapping_mul(0x85EB_CA77) >> 16) as f32 / 65536.0
        };
        let (x, y, size, phase, drift) =
            (part(1), 0.42 + part(2) * 0.4, 0.4 + part(3) * 1.1, part(4) * TAU, (part(5) - 0.5) * 0.000_024);
        let strength = 0.22 + 0.32 * (t * 0.0012 + phase * 3.0).sin();
        if strength <= 0.0 {
            continue;
        }
        let r = size * 1.4 * height / 1080.0;
        let (cx, cy) =
            ((x + t * drift).rem_euclid(1.0) * width, (y + (t * 0.0004 + phase).sin() * 0.02 - TOP) * height);
        for py in (cy - r - 1.0) as i32..=(cy + r + 1.0) as i32 {
            for px in ((cx - r - 1.0).max(0.0)) as usize..=(cx + r + 1.0) as usize {
                let inside = (r + 0.5 - (px as f32 - cx).hypot(py as f32 - cy)).clamp(0.0, 1.0);
                light.add(px, py, strength * inside);
            }
        }
    }
}

/// The ribbons and the specks at `t` ms, on a page of `w` by `h`.
fn waves(w: u32, h: u32, t: f32) -> SharedPixelBuffer<Rgba8Pixel> {
    let tall = (h as f32 * TALL).round() as u32;
    let mut out = SharedPixelBuffer::<Rgba8Pixel>::new(w, tall);
    let mut light = Light { pixels: out.make_mut_slice(), w: w as usize, h: tall as usize };
    light.pixels.fill(Rgba8Pixel::default());
    ribbon(&mut light, h as f32, t, true);
    ribbon(&mut light, h as f32, t, false);
    specks(&mut light, h as f32, t);
    out
}

/// The cover as a circle, turned by `turn` (0 to 1), from its small copy.
fn turned(small: &SharedPixelBuffer<Rgba8Pixel>, turn: f32) -> Image {
    let n = COVER as i32;
    let (sin, cos) = (turn * TAU).sin_cos();
    let middle = (COVER as f32 - 1.0) / 2.0;
    let from = small.as_slice();
    let mut out = SharedPixelBuffer::<Rgba8Pixel>::new(COVER, COVER);
    for (i, p) in out.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = ((i as i32 % n) as f32 - middle, (i as i32 / n) as f32 - middle);
        let inside = (middle + 0.5 - x.hypot(y)).clamp(0.0, 1.0);
        let (fx, fy) = (x * cos + y * sin + middle, y * cos - x * sin + middle);
        let at = |x: f32, y: f32| from[((y as i32).clamp(0, n - 1) * n + (x as i32).clamp(0, n - 1)) as usize];
        let (tx, ty) = (fx - fx.floor(), fy - fy.floor());
        let four = [
            (at(fx, fy), (1.0 - tx) * (1.0 - ty)),
            (at(fx + 1.0, fy), tx * (1.0 - ty)),
            (at(fx, fy + 1.0), (1.0 - tx) * ty),
            (at(fx + 1.0, fy + 1.0), tx * ty),
        ];
        let mix = |of: fn(&Rgba8Pixel) -> u8| four.iter().map(|(p, k)| f32::from(of(p)) * k).sum::<f32>() as u8;
        *p = Rgba8Pixel { r: mix(|p| p.r), g: mix(|p| p.g), b: mix(|p| p.b), a: (inside * 255.0) as u8 };
    }
    Image::from_rgba8(out)
}

#[derive(Default)]
struct Painter {
    size: (u32, u32),
    /// What the gradient was painted for.
    painted: Option<((u32, u32), [u8; 3], f32)>,
    cover: Option<SharedPixelBuffer<Rgba8Pixel>>,
    /// The disc's turn, and the last moment it was moved.
    turn: f32,
    last: Option<f32>,
}

impl Painter {
    fn paint(&mut self, ui: &AppWindow, w: i32, h: i32) {
        let state = ui.global::<CrossbarState>();
        if w < 0 {
            // The page is closed: nothing is kept.
            *self = Painter::default();
            state.set_backdrop(Image::default());
            state.set_wave(Image::default());
            state.set_cover(Image::default());
            return;
        }
        if w > 0 && h > 0 {
            let (w, h) = (w as f32, h as f32);
            let fit = (MOST.0 as f32 / w).min(MOST.1 as f32 / h).min(1.0);
            self.size = ((w * fit).round().max(1.0) as u32, (h * fit).round().max(1.0) as u32);
        }
        if self.size.0 == 0 {
            return;
        }
        let c = ui.global::<Tokens>().get_color_background();
        let want = (self.size, [c.red(), c.green(), c.blue()], day(now()));
        if self.painted != Some(want) {
            state.set_backdrop(Image::from_rgb8(gradient(want.0.0, want.0.1, want.1, want.2)));
            self.painted = Some(want);
        }
        state.set_wave_top(TOP);
        state.set_wave_tall(TALL);
        let player = ui.global::<NowPlaying>();
        let art = (player.get_shown() && player.get_has_art()).then(|| player.get_art());
        self.cover = art.and_then(|art| crate::core::pictures::square(&art, COVER));
        state.set_has_cover(self.cover.is_some());
        self.draw(ui, self.last.unwrap_or(STILL));
    }

    fn draw(&mut self, ui: &AppWindow, t: f32) {
        let state = ui.global::<CrossbarState>();
        if self.size.0 == 0 {
            return;
        }
        if state.get_waves() != "off" {
            state.set_wave(Image::from_rgba8_premultiplied(waves(self.size.0, self.size.1, t)));
        }
        if let Some(cover) = &self.cover {
            state.set_cover(turned(cover, self.turn));
        }
    }

    fn tick(&mut self, ui: &AppWindow, t: f32) {
        let passed = (t - self.last.unwrap_or(t)).max(0.0);
        self.last = Some(t);
        if ui.global::<NowPlaying>().get_playing() {
            self.turn = (self.turn + passed / DISC_TURN).fract();
        }
        ui.global::<CrossbarState>().set_breath(0.5 + 0.5 * (t / BREATH * TAU).cos());
        self.draw(ui, t);
    }
}

/// The page asks for its pictures through these.
pub fn wire(ui: &AppWindow) {
    let painter = Rc::new(RefCell::new(Painter::default()));
    let state = ui.global::<CrossbarState>();
    let (weak, p) = (ui.as_weak(), painter.clone());
    state.on_paint(move |w, h| {
        if let Some(ui) = weak.upgrade() {
            p.borrow_mut().paint(&ui, w, h);
        }
    });
    let weak = ui.as_weak();
    state.on_tick(move |now| {
        if let Some(ui) = weak.upgrade() {
            painter.borrow_mut().tick(&ui, now as f32);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use launcher_core::skin::HexColor;

    fn contrast_of_white(c: [u8; 3]) -> f32 {
        let l = c.map(|v| {
            let v = f32::from(v) / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        });
        1.05 / (0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2] + 0.05)
    }

    /// White words stay at least 7:1 on every colour set, at the lightest
    /// hour, wherever words are: anywhere but the top left corner.
    #[test]
    fn words_are_readable_on_every_colour() {
        let own = include_str!("../../../ui/screens/crossbar/skin.json");
        let own: launcher_core::skin::SkinV1 = serde_json::from_str(own).expect("the skin");
        let mut bases = vec![("own".to_string(), own.colors.background.clone())];
        bases.extend(
            launcher_core::theme::presets::presets("crossbar")
                .iter()
                .map(|p| (p.id.to_string(), p.roles().background.clone())),
        );
        assert!(bases.len() >= 10);
        let mut low = Vec::new();
        for (name, base) in bases {
            let base = rgb(&base);
            let picture = gradient(192, 108, base, 1.0);
            let worst = picture
                .as_slice()
                .iter()
                .enumerate()
                .filter(|(i, _)| i / 192 > 16 || i % 192 > 46)
                .map(|(_, p)| contrast_of_white([p.r, p.g, p.b]))
                .fold(f32::MAX, f32::min);
            if worst < 7.0 {
                low.push(format!("{name}: {worst:.2}"));
            }
        }
        assert!(low.is_empty(), "{low:?}");
    }

    fn rgb(c: &HexColor) -> [u8; 3] {
        let hex = c.as_str();
        [1, 3, 5].map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("a colour"))
    }

    #[test]
    fn colours_go_there_and_back() {
        for c in [[122, 31, 46], [0, 0, 0], [255, 255, 255], [20, 120, 200], [90, 90, 90]] {
            let back = to_rgb(to_hsl(c));
            for k in 0..3 {
                assert!((back[k] - f32::from(c[k])).abs() < 1.5, "{c:?}: {back:?}");
            }
        }
    }

    #[test]
    fn the_waves_move_and_stay_in_their_picture() {
        let (a, b) = (waves(960, 540, 0.0), waves(960, 540, 1_000.0));
        assert_eq!((a.width(), a.height()), (960, 270));
        assert!(a.as_slice() != b.as_slice(), "they move");
        for t in [0.0, 40_000.0, 900_000.0] {
            let p = waves(960, 540, t);
            let row = |y: usize| p.as_slice()[y * 960..(y + 1) * 960].iter().all(|p| p.a == 0);
            assert!(row(0) && row(269), "no line is cut off at {t}");
        }
    }

    #[test]
    fn night_is_darker_than_noon() {
        assert!(day(3.0) < 0.01 && day(15.0) > 0.99);
    }
}

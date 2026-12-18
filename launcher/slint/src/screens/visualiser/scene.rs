//! The visualizer's movement: levels in (`launcher_core::levels`), and what
//! is drawn out (ui/core/visualiser/picture.slint `VisualScene`). Pure math on
//! a clock it is given, so a film or a test draws the same picture each time,
//! and the same scene could fill a small widget one day.
//!
//! - Lights: circles that drift by themselves; each one lights up with a band
//!   of its own, large ones with the bass, small ones with the highs.
//! - Bars: the levels, with caps that hold, then fall.
//! - Rings: the levels around a circle, and a wave that runs out on each beat.
//! - Canyon: a land made by the music; painted in canyon.rs, only while shown.

use std::cell::RefCell;
use std::f32::consts::TAU;

use launcher_core::levels::{self, BANDS, Levels};
use slint::{Image, Model, ModelRc, Rgb8Pixel, SharedPixelBuffer, VecModel};

use super::canyon::{Canyon, Sound};
use super::dream::Dream;
use crate::{VisualLight, VisualScene};

/// How fast the picture follows new levels (they come 30 times a second, the
/// picture may be drawn more often).
const FOLLOW: f32 = 0.022;
/// A cap stays this long, then falls faster and faster (shares of the height).
const HOLD: f32 = 0.28;
const FALL: f32 = 1.9;
/// No levels for this long: the picture moves by itself.
const PATIENCE: f32 = 0.6;
/// How long a wave runs, and how many run at once.
const WAVE: f32 = 1.5;
const WAVES: usize = 5;
/// The circles, in all and in Lite mode.
const LIGHTS: usize = 30;
const LIGHTS_LITE: usize = 11;
/// The spokes of the ring: each band on both sides.
const SPOKES: usize = 2 * BANDS;
/// The picture the ring is drawn in is this wide and high.
const RING_BOX: f32 = 1000.0;
const RING_FROM: f32 = 218.0;
const RING_LENGTH: f32 = 250.0;

/// Canyon is never painted larger than this; a larger screen stretches it.
const MOST: (u32, u32) = (1280, 720);
const MOST_LITE: (u32, u32) = (640, 360);
/// The land has been there this long when the picture opens.
const BEFORE: f32 = 6.0;

/// One circle of light.
#[derive(Clone, Copy, Debug)]
struct Light {
    x: f32,
    y: f32,
    size: f32,
    band: usize,
    tone: f32,
    soft: bool,
    /// Its own way of drifting.
    speed: f32,
    turn: f32,
}

/// A number from 0 to 1 that is always the same for `i` and `salt`.
fn chance(i: usize, salt: f32) -> f32 {
    ((i as f32 * 12.9898 + salt * 78.233).sin() * 43_758.547).rem_euclid(1.0)
}

fn lights(count: usize) -> Vec<Light> {
    (0..count)
        .map(|i| {
            // Large, middle and small in turn, so Lite mode has some of each.
            let kind = [0, 1, 1, 2, 0, 2, 1][i % 7];
            let (from, to, low, high) = match kind {
                0 => (0.34, 0.62, 0, 7),
                1 => (0.15, 0.30, 7, 21),
                _ => (0.045, 0.11, 20, BANDS),
            };
            // Spread over the screen, not in a grid.
            let golden = (i as f32 * 0.618_034 + 0.11).fract();
            Light {
                x: golden,
                y: (i as f32 * 0.754_877 + 0.3 + 0.1 * chance(i, 2.0)).fract(),
                size: from + (to - from) * chance(i, 3.0),
                band: low + (chance(i, 4.0) * (high - low) as f32) as usize,
                tone: chance(i, 5.0),
                soft: chance(i, 6.0) < if kind == 0 { 0.35 } else { 0.25 },
                speed: 0.5 + chance(i, 7.0),
                turn: chance(i, 8.0),
            }
        })
        .collect()
}

/// Calm levels without any music: slow swells, no beat.
fn calm(seconds: f32) -> Levels {
    let wave = |x: f32, every: f32| 0.5 + 0.5 * (TAU * (seconds / every + x)).sin();
    let bands = std::array::from_fn(|i| {
        let x = i as f32 / BANDS as f32;
        0.10 + 0.22 * wave(x * 1.3, 9.0) * wave(0.4 - x * 0.7, 14.0)
    });
    Levels { bands, bass: 0.2 + 0.15 * wave(0.0, 8.0), mid: 0.25, high: 0.15 + 0.1 * wave(0.3, 11.0), beat: 0.0 }
}

/// The pictures painted in Rust, a whole picture each frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Painted {
    #[default]
    None,
    Canyon,
    Dream,
}

pub struct Scene {
    lite: bool,
    /// Made-up music while no levels come (`--sample`), instead of the calm.
    pub sample: bool,
    /// How fast the pictures move: 1 is the usual.
    pub speed: f32,
    /// The painted picture shown, if any: only it is painted.
    pub painted: Painted,
    /// The screen, in pixels.
    pub size: (u32, u32),
    canyon: RefCell<Canyon>,
    dream: RefCell<Dream>,
    /// Seconds since the picture opened.
    clock: f32,
    /// How far the circles have drifted: faster with the music.
    drift: f32,
    heard: Levels,
    /// When the last levels came.
    heard_at: f32,
    now: Levels,
    caps: [f32; BANDS],
    cap_since: [f32; BANDS],
    cap_speed: [f32; BANDS],
    lights: Vec<Light>,
    /// The age of each running wave.
    waves: Vec<f32>,
    shown_bands: std::rc::Rc<VecModel<f32>>,
    shown_caps: std::rc::Rc<VecModel<f32>>,
    shown_lights: std::rc::Rc<VecModel<VisualLight>>,
    shown_waves: std::rc::Rc<VecModel<VisualLight>>,
}

impl Scene {
    pub fn new(lite: bool, sample: bool) -> Scene {
        let lights = lights(if lite { LIGHTS_LITE } else { LIGHTS });
        let none = VisualLight::default();
        let waves = if lite { 2 } else { WAVES };
        Scene {
            lite,
            sample,
            speed: 1.0,
            painted: Painted::None,
            size: (0, 0),
            canyon: RefCell::default(),
            dream: RefCell::new(Dream::on_screen()),
            clock: 0.0,
            drift: 0.0,
            heard: Levels::default(),
            heard_at: f32::MIN,
            now: Levels::default(),
            caps: [0.0; BANDS],
            cap_since: [0.0; BANDS],
            cap_speed: [0.0; BANDS],
            shown_bands: std::rc::Rc::new(VecModel::from(vec![0.0; BANDS])),
            shown_caps: std::rc::Rc::new(VecModel::from(vec![0.0; BANDS])),
            shown_lights: std::rc::Rc::new(VecModel::from(vec![none.clone(); lights.len()])),
            shown_waves: std::rc::Rc::new(VecModel::from(vec![none; waves])),
            waves: Vec::new(),
            lights,
        }
    }

    /// New levels, from the daemon or a film.
    pub fn hear(&mut self, levels: Levels) {
        // A beat is never lost between two drawn frames.
        if levels.beat > self.heard.beat + 0.3 {
            if self.waves.len() == self.shown_waves.row_count() {
                self.waves.remove(0);
            }
            self.waves.push(0.0);
        }
        self.heard = levels;
        self.heard_at = self.clock;
    }

    /// The next moment, `seconds` after the last.
    pub fn advance(&mut self, seconds: f32) {
        let dt = seconds.clamp(0.0, 0.1);
        self.clock += dt;
        if self.clock - self.heard_at > PATIENCE {
            if self.sample {
                let at = self.heard_at;
                self.hear(levels::sample(self.clock));
                self.heard_at = at;
            } else {
                self.heard = calm(self.clock);
            }
        }
        let part = 1.0 - (-dt / FOLLOW).exp();
        let follow = |now: &mut f32, to: f32| *now += (to - *now) * part;
        for (now, to) in self.now.bands.iter_mut().zip(self.heard.bands) {
            follow(now, to);
        }
        follow(&mut self.now.bass, self.heard.bass);
        follow(&mut self.now.mid, self.heard.mid);
        follow(&mut self.now.high, self.heard.high);
        follow(&mut self.now.beat, self.heard.beat);
        self.drift += self.speed * dt * (0.55 + 0.9 * self.now.mid + 1.4 * self.now.beat);
        let sound = Sound { bands: self.now.bands, bass: self.now.bass, beat: self.now.beat };
        // Only the picture shown moves on: the other costs nothing.
        match self.painted {
            Painted::Canyon => self.canyon.get_mut().advance(dt, self.speed, &sound),
            Painted::Dream => self.dream.get_mut().advance(dt, self.speed, &sound),
            Painted::None => {}
        }
        for i in 0..BANDS {
            if self.now.bands[i] >= self.caps[i] {
                (self.caps[i], self.cap_since[i], self.cap_speed[i]) = (self.now.bands[i], 0.0, 0.0);
            } else {
                self.cap_since[i] += dt;
                if self.cap_since[i] > HOLD {
                    self.cap_speed[i] += FALL * dt;
                    self.caps[i] = (self.caps[i] - self.cap_speed[i] * dt).max(self.now.bands[i]);
                }
            }
        }
        for age in &mut self.waves {
            *age += dt;
        }
        self.waves.retain(|age| *age < WAVE);
    }

    /// Lets the land come to be, so that Canyon does not open on an empty one.
    pub fn settle_land(&mut self) {
        let canyon = self.canyon.get_mut();
        for i in 0..(BEFORE * 30.0) as usize {
            let l = calm(i as f32 / 30.0);
            canyon.advance(1.0 / 30.0, 1.0, &Sound { bands: l.bands.map(|b| 2.2 * b), bass: l.bass, beat: 0.0 });
        }
    }

    /// The painted picture's colors: all in turn, or always the same.
    pub fn set_colors(&mut self, fixed: Option<usize>) {
        match self.painted {
            Painted::Canyon => self.canyon.get_mut().fixed = fixed,
            Painted::Dream => self.dream.get_mut().fixed = fixed,
            Painted::None => {}
        }
    }

    fn land(&self) -> Image {
        let (w, h) = self.size;
        if self.painted == Painted::None || w == 0 || h == 0 {
            return Image::default();
        }
        let most = if self.lite { MOST_LITE } else { MOST };
        let fit = (most.0 as f32 / w as f32).min(most.1 as f32 / h as f32).min(1.0);
        let (w, h) = ((w as f32 * fit).round().max(16.0) as u32, (h as f32 * fit).round().max(16.0) as u32);
        let mut out = SharedPixelBuffer::<Rgb8Pixel>::new(w, h);
        let bytes = out.make_mut_bytes();
        match self.painted {
            Painted::Canyon => self.canyon.borrow_mut().picture(w as usize, h as usize, self.lite, bytes),
            Painted::Dream => self.dream.borrow_mut().picture(w as usize, h as usize, self.lite, bytes),
            Painted::None => {}
        }
        Image::from_rgb8(out)
    }

    /// One good moment, for a picture that stays still.
    pub fn still() -> Scene {
        let mut scene = Scene::new(false, true);
        for _ in 0..200 {
            scene.advance(1.0 / 60.0);
        }
        scene
    }

    /// What is drawn now. The lists keep their items, so only what changed is
    /// drawn again.
    pub fn show(&self) -> VisualScene {
        for i in 0..BANDS {
            self.shown_bands.set_row_data(i, self.now.bands[i]);
            self.shown_caps.set_row_data(i, self.caps[i]);
        }
        for (i, light) in self.lights.iter().enumerate() {
            self.shown_lights.set_row_data(i, self.place(light));
        }
        for i in 0..self.shown_waves.row_count() {
            let wave = self.waves.get(i).map_or_else(VisualLight::default, |age| {
                let t = age / WAVE;
                VisualLight {
                    x: 0.5,
                    y: 0.5,
                    size: 0.42 + 1.5 * (1.0 - (1.0 - t).powi(2)),
                    strength: 0.75 * (1.0 - t).powi(2),
                    tone: t,
                    soft: false,
                }
            });
            self.shown_waves.set_row_data(i, wave);
        }
        VisualScene {
            bands: ModelRc::from(self.shown_bands.clone()),
            caps: ModelRc::from(self.shown_caps.clone()),
            lights: ModelRc::from(self.shown_lights.clone()),
            waves: ModelRc::from(self.shown_waves.clone()),
            spokes: self.spokes(|level| (0.0, 0.03 + 0.97 * level)).into(),
            tips: if self.lite {
                String::new()
            } else {
                self.spokes(|level| (0.03 + 0.62 * level, 0.03 + 0.97 * level))
            }
            .into(),
            dots: if self.lite { String::new() } else { self.dots() }.into(),
            bass: self.now.bass,
            mid: self.now.mid,
            high: self.now.high,
            beat: self.now.beat,
            land: self.land(),
        }
    }

    fn place(&self, l: &Light) -> VisualLight {
        let level = self.now.bands[l.band];
        let t = self.drift * 0.045 * l.speed;
        // Upwards and round to the bottom again, out of sight; a slow sway.
        let room = 1.0 + l.size;
        let y = (l.y + l.size / 2.0 - t).rem_euclid(room) - l.size / 2.0;
        let x = l.x * 1.16 - 0.08 + 0.05 * (TAU * (t * 1.7 + l.turn)).sin();
        // The large ones are quiet glass until the bass lights them.
        let (least, most) = if l.size > 0.32 { (0.15, 0.80) } else { (0.20, 1.0) };
        VisualLight {
            x,
            y,
            size: l.size * (0.94 + 0.16 * level),
            strength: least + (most - least) * level.powf(1.15),
            tone: (l.tone * 0.8 + 0.2 * level).min(1.0),
            soft: l.soft,
        }
    }

    /// Where spoke `i` stands: the bass at the bottom, the highs at the top,
    /// the same on both sides; all of it turns slowly.
    fn spoke(&self, i: usize) -> (f32, usize) {
        let half = BANDS as f32;
        let band = if i < BANDS { i } else { SPOKES - 1 - i };
        let side = if i < BANDS { 1.0 } else { -1.0 };
        let angle = side * TAU / 2.0 * (band as f32 + 0.5) / half;
        (angle + 0.10 * (self.drift * 0.21).sin(), band)
    }

    /// The spokes as one path, from and to a share of the length.
    fn spokes(&self, ends: impl Fn(f32) -> (f32, f32)) -> String {
        use std::fmt::Write;
        let push = 1.0 + 0.05 * self.now.beat;
        let mut path = String::with_capacity(SPOKES * 40);
        for i in 0..SPOKES {
            let (angle, band) = self.spoke(i);
            let (sin, cos) = angle.sin_cos();
            let (from, to) = ends(self.now.bands[band]);
            let at = |share: f32| {
                let r = (RING_FROM + RING_LENGTH * share) * push;
                (RING_BOX / 2.0 + r * sin, RING_BOX / 2.0 + r * cos)
            };
            let ((x0, y0), (x1, y1)) = (at(from), at(to));
            let _ = write!(path, "M{x0:.1} {y0:.1}L{x1:.1} {y1:.1}");
        }
        path
    }

    /// The caps of the spokes: a short stroke across each.
    fn dots(&self) -> String {
        use std::fmt::Write;
        let push = 1.0 + 0.05 * self.now.beat;
        let mut path = String::with_capacity(SPOKES * 40);
        for i in 0..SPOKES {
            let (angle, band) = self.spoke(i);
            let r = (RING_FROM + RING_LENGTH * (0.07 + 0.97 * self.caps[band])) * push;
            let half = 4.5 / r;
            let at = |a: f32| (RING_BOX / 2.0 + r * a.sin(), RING_BOX / 2.0 + r * a.cos());
            let ((x0, y0), (x1, y1)) = (at(angle - half), at(angle + half));
            let _ = write!(path, "M{x0:.1} {y0:.1}L{x1:.1} {y1:.1}");
        }
        path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full(bands: f32, beat: f32) -> Levels {
        Levels { bands: [bands; BANDS], bass: bands, mid: bands, high: bands, beat }
    }

    fn run(scene: &mut Scene, seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            scene.advance(1.0 / 60.0);
        }
    }

    #[test]
    fn caps_hold_then_fall_onto_the_bars() {
        let mut s = Scene::new(false, false);
        s.hear(full(0.9, 0.0));
        run(&mut s, 0.2);
        assert!(s.caps[3] > 0.85);
        s.hear(full(0.1, 0.0));
        run(&mut s, 0.2);
        assert!(s.caps[3] > 0.85 && s.now.bands[3] < 0.15, "the cap stays a moment");
        for _ in 0..8 {
            s.hear(full(0.1, 0.0));
            run(&mut s, 0.25);
        }
        assert!((s.caps[3] - s.now.bands[3]).abs() < 0.02, "then lies on the bar: {}", s.caps[3]);
    }

    #[test]
    fn a_beat_sends_out_one_wave() {
        let mut s = Scene::new(false, false);
        for beat in [1.0, 0.8, 0.6, 0.4] {
            s.hear(full(0.5, beat));
            s.advance(1.0 / 30.0);
        }
        assert_eq!(s.waves.len(), 1);
        for _ in 0..20 {
            s.hear(full(0.5, 0.0));
            s.hear(full(0.5, 1.0));
        }
        assert_eq!(s.waves.len(), WAVES, "never more than fit");
        run(&mut s, 2.0);
        assert!(s.waves.is_empty());
    }

    #[test]
    fn without_levels_it_is_calm_and_has_no_beat() {
        let mut s = Scene::new(false, false);
        s.hear(full(1.0, 1.0));
        run(&mut s, 4.0);
        assert!(s.now.beat < 0.01 && s.now.bands.iter().all(|b| (0.05..0.4).contains(b)), "{:?}", s.now);
        assert!(s.waves.is_empty());
    }

    #[test]
    fn the_same_music_gives_the_same_picture() {
        let picture = || {
            let mut s = Scene::new(false, true);
            run(&mut s, 3.0);
            (s.spokes(|l| (0.0, l)), s.lights.iter().map(|l| s.place(l)).collect::<Vec<_>>())
        };
        assert_eq!(picture(), picture());
        let still = Scene::still();
        assert!(still.now.bands.iter().any(|b| *b > 0.4), "a still picture has something to see");
    }

    fn land_of(s: &Scene) -> Vec<u8> {
        s.land().to_rgb8().expect("a picture").as_bytes().to_vec()
    }

    #[test]
    fn canyon_is_made_by_the_music_and_only_while_shown() {
        let open = |levels: Levels, seconds: f32| {
            let mut s = Scene::new(false, false);
            (s.size, s.painted) = ((320, 180), Painted::Canyon);
            for _ in 0..(seconds * 30.0) as usize {
                s.hear(levels);
                s.advance(1.0 / 30.0);
            }
            s
        };
        let mut song = full(0.15, 0.0);
        song.bands[..5].fill(1.0);
        let (loud, silent) = (open(song, 2.0), open(Levels::default(), 2.0));
        assert_eq!(land_of(&loud), land_of(&open(song, 2.0)), "the same music, the same picture");
        // A mountain stands over the horizon in the middle, not in silence.
        let glow = |s: &Scene| -> u32 {
            let p = land_of(s);
            (18..50).map(|y| u32::from(p[(y * 320 + 160) * 3])).sum()
        };
        assert!(glow(&loud) > 2 * glow(&silent), "{} {}", glow(&loud), glow(&silent));
        let mut hidden = loud;
        hidden.painted = Painted::None;
        assert!(hidden.land().to_rgb8().is_none(), "nothing is painted for the others");
    }

    #[test]
    fn canyon_fits_every_screen_and_speed() {
        for (size, lite) in
            [((640, 480), false), ((3440, 1440), false), ((1080, 1920), false), ((3840, 2160), true), ((20, 20), false)]
        {
            let mut s = Scene::new(lite, true);
            (s.size, s.painted, s.speed) = (size, Painted::Canyon, 3.0);
            s.settle_land();
            run(&mut s, 2.0);
            let p = s.land().to_rgb8().expect("a picture");
            assert!(p.width() <= 1280 && p.height() <= 720, "{size:?}");
            let apart = (p.width() as f32 / p.height() as f32) / (size.0 as f32 / size.1 as f32);
            assert!((0.97..1.03).contains(&apart), "{size:?}: not stretched, {apart}");
            assert!(p.as_bytes().iter().any(|v| *v > 90), "{size:?}: something to see");
        }
    }

    #[test]
    fn lights_stay_about_the_screen() {
        let mut s = Scene::new(false, true);
        for _ in 0..40 {
            run(&mut s, 1.0);
            for l in &s.lights {
                let p = s.place(l);
                assert!((-0.2..1.2).contains(&p.x) && (-0.4..1.4).contains(&p.y), "{p:?}");
                assert!((0.0..=1.0).contains(&p.strength));
            }
        }
    }
}

//! Spike 0.13: the Living Room home screen in Slint (see RESULTS.md).
//!
//! tenfoot-slint [--skin <skin.json | theme-code.txt>]... [--lite] [--text 1.5]
//!               [--shell living-room|big-clear] [--css <pack.css>]
//!               [--size 1920x1080] [--fullscreen] [--keys down,right]
//!               [--shot <out.png>] [--bench-focus <moves>] [--exit-after <s>]
//! tenfoot-slint --make-code <skin.json>    print the skin as a TVL1- theme code
//!
//! Keys: arrows, Enter, Esc, Home; F5 next skin, F6 reload the style sheet,
//! F7 switch shell, F8 Lite mode on/off.
//! Prints `FIRST_FRAME epoch_ms=<ms> main_ms=<ms>` after the first frame (and
//! appends it to $TENFOOT_MARKER when set), for the start-up measurement.

mod data;
mod icons;
mod skin;
mod style;

use std::cell::RefCell;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use slint::{ComponentHandle, Image, PhysicalSize, Rgba8Pixel, SharedPixelBuffer, Timer, TimerMode};

slint::include_modules!();

#[derive(Default)]
struct Args {
    skins: Vec<PathBuf>,
    lite: bool,
    text: f32,
    shell: i32,
    css: Option<PathBuf>,
    size: (u32, u32),
    fullscreen: bool,
    keys: Vec<String>,
    shot: Option<PathBuf>,
    bench: u32,
    exit_after: Option<f64>,
    make_code: Option<PathBuf>,
}

fn args() -> Result<Args, String> {
    let mut a = Args { text: 1.0, size: (1920, 1080), ..Args::default() };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--skin" => a.skins.push(value()?.into()),
            "--lite" => a.lite = true,
            "--text" => a.text = value()?.parse().map_err(|_| "--text takes a number such as 1.5")?,
            "--shell" => a.shell = if value()? == "big-clear" { 1 } else { 0 },
            "--css" => a.css = Some(value()?.into()),
            "--size" => {
                let v = value()?;
                let (w, h) = v.split_once('x').ok_or("--size takes WIDTHxHEIGHT")?;
                a.size = (w.parse().map_err(|_| "bad width")?, h.parse().map_err(|_| "bad height")?);
            }
            "--fullscreen" => a.fullscreen = true,
            "--keys" => a.keys = value()?.split(',').map(str::to_owned).collect(),
            "--shot" => a.shot = Some(value()?.into()),
            "--bench-focus" => a.bench = value()?.parse().map_err(|_| "--bench-focus takes a count")?,
            "--exit-after" => a.exit_after = Some(value()?.parse().map_err(|_| "--exit-after takes seconds")?),
            "--make-code" => a.make_code = Some(value()?.into()),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok(a)
}

/// The repository root: the folder above this crate that holds themes/default.
fn repo_root() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let candidates = [std::env::current_dir().unwrap_or_default(), manifest.join("../..")];
    for start in candidates {
        let mut dir: Option<&Path> = Some(&start);
        while let Some(d) = dir {
            if d.join("themes/default/wallpapers").is_dir() {
                return d.to_path_buf();
            }
            dir = d.parent();
        }
    }
    manifest.join("../..")
}

/// The corner scrim (living-room/theme/tokens.css): an ellipse gradient at the
/// top-left corner, #000000b3 to 72 %, then fading out. One quarter, drawn once.
fn corner_scrim() -> Image {
    const N: u32 = 256;
    let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(N, N);
    for (i, px) in buf.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = ((i as u32 % N) as f32 + 0.5, (i as u32 / N) as f32 + 0.5);
        let d = ((x / N as f32).powi(2) + (y / N as f32).powi(2)).sqrt();
        let a = if d <= 0.72 {
            0.7
        } else if d >= 1.0 {
            0.0
        } else {
            0.7 * (1.0 - (d - 0.72) / 0.28)
        };
        *px = Rgba8Pixel { r: 255, g: 255, b: 255, a: (a * 255.0).round() as u8 };
    }
    Image::from_rgba8(buf)
}

fn epoch_ms() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
}

fn marker(line: &str) {
    println!("{line}");
    let _ = std::io::stdout().flush();
    if let Some(path) = std::env::var_os("TENFOOT_MARKER")
        && let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path)
    {
        let _ = writeln!(f, "{line}");
    }
}

fn save_png(path: &Path, buf: &SharedPixelBuffer<Rgba8Pixel>) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), buf.width(), buf.height());
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    w.write_image_data(buf.as_bytes()).map_err(|e| e.to_string())
}

/// A job to run once, after the first frame.
type AfterFirst = Rc<RefCell<Option<Box<dyn FnOnce()>>>>;

#[derive(Default)]
struct Frames {
    first_done: bool,
    started: Option<Instant>,
    /// (render start, render end) of every frame while recording.
    recording: bool,
    frames: Vec<(Instant, Instant)>,
}

fn stats(label: &str, mut v: Vec<f64>) -> String {
    if v.is_empty() {
        return format!("{label}: none");
    }
    v.sort_by(f64::total_cmp);
    let pick = |q: f64| v[((v.len() - 1) as f64 * q).round() as usize];
    format!("{label}: n={} p50={:.2} p95={:.2} max={:.2} ms", v.len(), pick(0.5), pick(0.95), pick(1.0))
}

fn main() {
    let t0 = Instant::now();
    let a = match args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    if let Some(path) = &a.make_code {
        match skin::load(path).and_then(|l| code_of(&l.skin)) {
            Ok(c) => println!("{c}"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if let Err(e) = run(a, t0) {
        eprintln!(
            "MISSING: a window for the home screen ({e})  How to fix: check the graphics driver, or try SLINT_BACKEND=winit-software"
        );
        std::process::exit(1);
    }
}

fn code_of(skin: &launcher_core::skin::SkinV1) -> Result<String, String> {
    launcher_core::theme::code::encode(skin, None).map_err(|e| e.message())
}

fn run(a: Args, t0: Instant) -> Result<(), slint::PlatformError> {
    let repo = repo_root();
    let mut skins = a.skins.clone();
    if skins.is_empty() {
        skins.push(repo.join("launcher/ui/src/shells/living-room/skin.json"));
    }
    let settings =
        Rc::new(RefCell::new(skin::Settings { repo, user_text_scale: a.text, lite: a.lite, css: a.css.clone() }));

    let app = AppWindow::new()?;
    println!("MARK window_created main_ms={}", t0.elapsed().as_millis());
    app.window().set_size(PhysicalSize::new(a.size.0, a.size.1));
    if a.fullscreen {
        app.window().set_fullscreen(true);
    }
    app.global::<Theme>().set_scrim_corner(corner_scrim());
    // The same prepared shadow picture as the React shell (plan §6.4 rule 4).
    let shadow = settings.borrow().repo.join("launcher/ui/src/shells/living-room/assets/focus-shadow.png");
    match Image::load_from_path(&shadow) {
        Ok(img) => app.global::<Theme>().set_focus_shadow(img),
        Err(_) => println!("MISSING: {}  How to fix: run from the repository", shadow.display()),
    }
    app.set_network_icon(icons::image(&icons::network()));
    app.set_gear_icon(icons::image(&icons::gear()));
    app.set_shell(a.shell);
    let (time, period, date) = data::clock();
    app.set_time(time.into());
    app.set_period(period.into());
    app.set_date(date.into());

    // Skins: F5 cycles through them without a restart.
    let current = Rc::new(RefCell::new(0usize));
    let folder = Rc::new(RefCell::new(PathBuf::new()));
    let load_skin = {
        let (app, settings, folder) = (app.as_weak(), settings.clone(), folder.clone());
        move |path: &Path| {
            let Some(app) = app.upgrade() else { return };
            match skin::load(path) {
                Ok(loaded) => {
                    let how = if loaded.from_code { "theme code" } else { "skin.json" };
                    println!("skin \"{}\" ({how}: {})", loaded.skin.name, path.display());
                    for note in skin::apply(&app, &loaded, &settings.borrow()) {
                        println!("  {note}");
                    }
                    *folder.borrow_mut() = loaded.folder;
                }
                Err(e) => println!("skin {}: {e} (the current look stays)", path.display()),
            }
        }
    };
    load_skin(&skins[0]);
    println!("MARK skin_applied main_ms={}", t0.elapsed().as_millis());
    let load_skin = Rc::new(load_skin);
    app.on_cycle_skin({
        let (load_skin, current, skins) = (load_skin.clone(), current.clone(), skins.clone());
        move || {
            let next = (*current.borrow() + 1) % skins.len();
            *current.borrow_mut() = next;
            load_skin(&skins[next]);
        }
    });
    app.on_reload_style({
        let (app, settings, folder) = (app.as_weak(), settings.clone(), folder.clone());
        move || {
            if let Some(app) = app.upgrade() {
                for note in skin::apply_style(&app, &folder.borrow(), &settings.borrow()) {
                    println!("  {note}");
                }
            }
        }
    });
    app.on_switch_shell({
        let app = app.as_weak();
        move || {
            if let Some(app) = app.upgrade() {
                app.set_shell(1 - app.get_shell());
            }
        }
    });
    app.on_toggle_lite({
        let (app, settings) = (app.as_weak(), settings.clone());
        move || {
            if let Some(app) = app.upgrade() {
                let lite = !settings.borrow().lite;
                settings.borrow_mut().lite = lite;
                app.global::<Theme>().set_lite(lite);
            }
        }
    });
    app.on_open(|id| println!("open {id} (the daemon would start it)"));
    app.on_back(|| println!("back"));
    for key in &a.keys {
        app.invoke_nav(key.as_str().into());
    }

    // The clock re-renders once a minute; nothing else runs while nothing changes.
    let clock = Timer::default();
    clock.start(TimerMode::Repeated, Duration::from_secs(60), {
        let app = app.as_weak();
        move || {
            if let Some(app) = app.upgrade() {
                let (time, period, date) = data::clock();
                app.set_time(time.into());
                app.set_period(period.into());
                app.set_date(date.into());
            }
        }
    });

    let frames = Rc::new(RefCell::new(Frames::default()));
    let after_first: AfterFirst = Rc::new(RefCell::new(None));
    let set_notifier = app.window().set_rendering_notifier({
        let (frames, after_first) = (frames.clone(), after_first.clone());
        move |state, _| {
            let mut f = frames.borrow_mut();
            match state {
                slint::RenderingState::RenderingSetup if !f.first_done => {
                    println!("MARK renderer_ready main_ms={}", t0.elapsed().as_millis());
                }
                slint::RenderingState::BeforeRendering => f.started = Some(Instant::now()),
                slint::RenderingState::AfterRendering => {
                    let end = Instant::now();
                    if f.recording
                        && let Some(s) = f.started
                    {
                        f.frames.push((s, end));
                    }
                    if !f.first_done {
                        f.first_done = true;
                        marker(&format!("FIRST_FRAME epoch_ms={} main_ms={}", epoch_ms(), t0.elapsed().as_millis()));
                        if let Some(job) = after_first.borrow_mut().take() {
                            drop(f);
                            job();
                        }
                    }
                }
                _ => {}
            }
        }
    });
    if let Err(e) = set_notifier {
        println!("no rendering notifier with this renderer ({e:?}); FIRST_FRAME comes from a timer instead");
        let t = Timer::default();
        let after_first = after_first.clone();
        t.start(TimerMode::SingleShot, Duration::ZERO, move || {
            marker(&format!("FIRST_FRAME epoch_ms={} main_ms={} (approx)", epoch_ms(), t0.elapsed().as_millis()));
            // The shot, the bench and --exit-after still run (the bench then has no frame times).
            if let Some(job) = after_first.borrow_mut().take() {
                job();
            }
        });
        std::mem::forget(t);
    }

    // Jobs that start after the first frame: a screenshot, the focus benchmark, exit.
    let jobs: Rc<RefCell<Vec<Timer>>> = Rc::default();
    {
        let (app, jobs2, frames) = (app.as_weak(), jobs.clone(), frames.clone());
        let (shot, bench, exit_after) = (a.shot.clone(), a.bench, a.exit_after);
        *after_first.borrow_mut() = Some(Box::new(move || {
            let mut jobs = jobs2.borrow_mut();
            if let Some(path) = shot {
                let t = Timer::default();
                let app = app.clone();
                t.start(TimerMode::SingleShot, Duration::from_millis(900), move || {
                    if let Some(app) = app.upgrade() {
                        match app.window().take_snapshot() {
                            Ok(buf) => match save_png(&path, &buf) {
                                Ok(()) => println!("shot {} ({}x{})", path.display(), buf.width(), buf.height()),
                                Err(e) => println!("shot failed: {e}"),
                            },
                            Err(e) => println!("shot failed: {e}"),
                        }
                    }
                    let _ = slint::quit_event_loop();
                });
                jobs.push(t);
            }
            if bench > 0 {
                let t = Timer::default();
                let app = app.clone();
                let moves = Rc::new(RefCell::new(0u32));
                let begun = Rc::new(RefCell::new(None::<Instant>));
                t.start(TimerMode::Repeated, Duration::from_millis(300), move || {
                    let Some(app) = app.upgrade() else { return };
                    let mut m = moves.borrow_mut();
                    if *m == 0 {
                        frames.borrow_mut().recording = true;
                        *begun.borrow_mut() = Some(Instant::now());
                    }
                    if *m < bench {
                        // Right, right, left, left: across the first row and back.
                        app.invoke_nav(if (*m / 2).is_multiple_of(2) { "right".into() } else { "left".into() });
                        *m += 1;
                        return;
                    }
                    let f = frames.borrow();
                    let render: Vec<f64> = f.frames.iter().map(|(s, e)| (*e - *s).as_secs_f64() * 1e3).collect();
                    let gaps: Vec<f64> = f
                        .frames
                        .windows(2)
                        .map(|w| (w[1].1 - w[0].1).as_secs_f64() * 1e3)
                        .filter(|g| *g < 100.0)
                        .collect();
                    let secs = begun.borrow().map(|b| b.elapsed().as_secs_f64()).unwrap_or(0.0);
                    marker(&format!("BENCH moves={bench} frames={} seconds={secs:.2}", f.frames.len()));
                    marker(&format!("BENCH {}", stats("render_cpu", render)));
                    marker(&format!("BENCH {}", stats("frame_interval_during_animation", gaps)));
                    let _ = slint::quit_event_loop();
                });
                jobs.push(t);
            }
            if let Some(secs) = exit_after {
                let t = Timer::default();
                t.start(TimerMode::SingleShot, Duration::from_secs_f64(secs), || {
                    let _ = slint::quit_event_loop();
                });
                jobs.push(t);
            }
        }));
    }

    app.run()
}

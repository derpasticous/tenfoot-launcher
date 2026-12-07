//! The Living Room's line icons (launcher/ui/src/shells/living-room/icons.tsx),
//! as SVG text that Slint rasterises at the size it draws them. One 24-unit
//! grid, one stroke weight (1.6), round joins. Weather icons carry the skin's
//! colours; the others are drawn white and tinted with `colorize`.

use std::f64::consts::PI;

#[derive(Clone, Copy, Debug)]
#[allow(dead_code, reason = "the React shell's full set; the sample forecast uses four")]
pub enum Weather {
    Clear,
    PartlyCloudy,
    Cloudy,
    Rain,
    Snow,
    Storm,
    Fog,
}

/// Colours for the weather icons: the text colour and the shell's sun and rain tokens.
pub struct WeatherInk<'a> {
    pub text: &'a str,
    pub sun: &'a str,
    pub rain: &'a str,
}

fn svg(body: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"##
    )
}

/// A cloud whose flat base sits on y = `base`.
fn cloud(base: f64) -> String {
    format!("M6.6 {base}h10.6a3.6 3.6 0 0 0 .5-7.17 5.2 5.2 0 0 0-10.05-.9A4.05 4.05 0 0 0 6.6 {base}z")
}

fn rays(cx: f64, cy: f64, inner: f64, outer: f64, count: u32) -> String {
    (0..count)
        .map(|i| {
            let a = f64::from(i) * 2.0 * PI / f64::from(count);
            let p = |r: f64| format!("{:.2} {:.2}", cx + r * a.cos(), cy + r * a.sin());
            format!("M{}L{}", p(inner), p(outer))
        })
        .collect()
}

pub fn weather(kind: Weather, ink: &WeatherInk) -> String {
    let (t, sun, rain) = (ink.text, ink.sun, ink.rain);
    let cloud_at = |base: f64| format!(r#"<path stroke="{t}" d="{}"/>"#, cloud(base));
    let body = match kind {
        Weather::Clear => {
            format!(
                r#"<g stroke="{sun}"><circle cx="12" cy="12" r="4.2"/><path d="{}"/></g>"#,
                rays(12.0, 12.0, 6.8, 9.4, 8)
            )
        }
        Weather::PartlyCloudy => format!(
            r#"<g stroke="{sun}"><circle cx="8.4" cy="8" r="3"/><path d="{}"/></g>{}"#,
            rays(8.4, 8.0, 4.9, 6.6, 6),
            cloud_at(20.0)
        ),
        Weather::Cloudy => cloud_at(18.5),
        Weather::Rain => {
            format!(r#"{}<path stroke="{rain}" d="M8.6 18l-1 3M12.6 18l-1 3M16.6 18l-1 3"/>"#, cloud_at(15.0))
        }
        Weather::Snow => format!(
            r#"{}<path stroke="{t}" stroke-width="3.2" d="M8 19.2h.01M12 21h.01M16 19.2h.01M10 22.6h.01M14 22.6h.01"/>"#,
            cloud_at(15.0)
        ),
        Weather::Storm => format!(r#"{}<path stroke="{sun}" d="M12.8 16l-2.6 3.8h3.2l-2 3.4"/>"#, cloud_at(15.0)),
        Weather::Fog => format!(r#"{}<path stroke="{t}" d="M4 17h16M6 20.5h12"/>"#, cloud_at(13.5)),
    };
    svg(&body)
}

/// An eight-tooth gear outline.
pub fn gear() -> String {
    let teeth = 8.0;
    let pitch = 2.0 * PI / teeth;
    let pt = |r: f64, a: f64| format!("{:.2} {:.2}", 12.0 + r * a.cos(), 12.0 + r * a.sin());
    let mut parts = Vec::new();
    for i in 0..8 {
        let a = f64::from(i) * pitch;
        parts.extend([
            pt(7.1, a - pitch * 0.3),
            pt(9.6, a - pitch * 0.17),
            pt(9.6, a + pitch * 0.17),
            pt(7.1, a + pitch * 0.3),
        ]);
    }
    svg(&format!(r#"<path d="M{}z"/><circle cx="12" cy="12" r="2.8"/>"#, parts.join("L")))
}

pub fn network() -> String {
    svg(
        r#"<path d="M2.8 9.2a13.4 13.4 0 0 1 18.4 0M6 12.6a8.8 8.8 0 0 1 12 0M9.2 16a4.2 4.2 0 0 1 5.6 0"/><path stroke-width="3.2" d="M12 19.4h.01"/>"#,
    )
}

pub fn add() -> String {
    svg(r#"<path d="M12 4.5v15M4.5 12h15"/>"#)
}

pub fn picture() -> String {
    svg(
        r#"<rect x="3" y="4.5" width="18" height="15" rx="2.2"/><circle cx="15.5" cy="9.5" r="1.8"/><path d="M3.5 17.5l5.2-5.4 4.3 4.4 2.2-2.2 4.8 4.6"/>"#,
    )
}

pub fn themes() -> String {
    svg(
        r#"<path d="M12 3.4c-4.9 0-8.6 3.7-8.6 8.4s3.8 8.6 8.2 8.6c1.2 0 1.8-.8 1.8-1.7 0-.5-.2-.9-.5-1.3-.3-.3-.5-.8-.5-1.3 0-1 .8-1.8 1.8-1.8h2.1c2.6 0 4.3-1.9 4.3-4.3 0-3.7-3.8-6.6-8.6-6.6z"/><circle cx="7.6" cy="11.4" r="1.2"/><circle cx="10.4" cy="7.4" r="1.2"/><circle cx="15" cy="7.6" r="1.2"/>"#,
    )
}

pub fn image(svg_text: &str) -> slint::Image {
    slint::Image::load_from_svg_data(svg_text.as_bytes()).unwrap_or_default()
}

//! OKLCH maths, gamut fitting and WCAG contrast.

use std::f64::consts::TAU;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lch {
    pub l: f64,
    pub c: f64,
    pub h: f64,
}

impl fmt::Display for Rgb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }
}

pub fn wrap(h: f64) -> f64 {
    h.rem_euclid(360.0)
}

/// Shortest distance between two hues, in degrees.
pub fn hue_distance(a: f64, b: f64) -> f64 {
    let d = (wrap(a) - wrap(b)).abs();
    d.min(360.0 - d)
}

/// Signed turn from `from` to `to`, between -180 and 180.
pub fn turn(from: f64, to: f64) -> f64 {
    wrap(to - from + 180.0) - 180.0
}

pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

pub fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub fn to_gamma(c: f64) -> f64 {
    if c <= 0.0031308 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

fn lab_to_linear(l: f64, a: f64, b: f64) -> [f64; 3] {
    let x = (l + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let y = (l - 0.1055613458 * a - 0.0638541728 * b).powi(3);
    let z = (l - 0.0894841775 * a - 1.291485548 * b).powi(3);
    [
        4.0767416621 * x - 3.3077115913 * y + 0.2309699292 * z,
        -1.2684380046 * x + 2.6097574011 * y - 0.3413193965 * z,
        -0.0041960863 * x - 0.7034186147 * y + 1.707614701 * z,
    ]
}

/// Builds a colour from lightness, chroma and hue. If it does not exist in
/// sRGB, only the chroma gives way: lightness carries the contrast.
pub fn lch(l: f64, c: f64, h: f64) -> Rgb {
    let (sin, cos) = (h * TAU / 360.0).sin_cos();
    let at = |c: f64| lab_to_linear(l, c * cos, c * sin);
    let fits = |v: [f64; 3]| v.iter().all(|x| (-0.0005..=1.0005).contains(x));
    let mut v = at(c);
    if !fits(v) {
        let (mut lo, mut hi) = (0.0, c);
        for _ in 0..24 {
            let mid = (lo + hi) / 2.0;
            if fits(at(mid)) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        v = at(lo);
    }
    let byte = |x: f64| (to_gamma(x.clamp(0.0, 1.0)).clamp(0.0, 1.0) * 255.0).round() as u8;
    Rgb(byte(v[0]), byte(v[1]), byte(v[2]))
}

impl Rgb {
    pub fn parse(s: &str) -> Option<Rgb> {
        let s = s.trim().trim_start_matches('#');
        if s.len() != 6 || !s.is_ascii() {
            return None;
        }
        let v = u32::from_str_radix(s, 16).ok()?;
        Some(Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
    }

    fn linear(self) -> [f64; 3] {
        [self.0, self.1, self.2].map(|v| to_linear(v as f64 / 255.0))
    }

    pub fn lch(self) -> Lch {
        let [r, g, b] = self.linear();
        let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
        let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
        let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
        let a = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
        let bb = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
        Lch {
            l: 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
            c: a.hypot(bb),
            h: wrap(bb.atan2(a) * 360.0 / TAU),
        }
    }

    /// Relative luminance, as WCAG defines it.
    pub fn luminance(self) -> f64 {
        let [r, g, b] = self.linear();
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    /// `t` = 0 keeps this colour, 1 gives `other`.
    pub fn mix(self, other: Rgb, t: f64) -> Rgb {
        let f = |a: u8, b: u8| lerp(a as f64, b as f64, t).round() as u8;
        Rgb(f(self.0, other.0), f(self.1, other.1), f(self.2, other.2))
    }
}

/// WCAG contrast ratio, from 1 to 21.
pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (x, y) = (a.luminance(), b.luminance());
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

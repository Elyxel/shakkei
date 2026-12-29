//! Reading the view: which light a wallpaper throws into the house.

use crate::color::{hue_distance, smooth, wrap, Rgb};
use anyhow::{Context, Result};
use std::f64::consts::TAU;
use std::path::Path;

const BINS: usize = 72;

/// A colour found in the wallpaper.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub hue: f64,
    pub chroma: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct View {
    /// The light that fills the picture. `None` for a picture without colour.
    pub main: Option<Light>,
    /// A small warm light far away, if the picture is otherwise not warm.
    pub lantern: Option<Light>,
    /// Luminance of the bright areas, used for the density of glass.
    pub bright: f64,
}

impl View {
    pub fn open(path: &Path) -> Result<View> {
        let image = image::ImageReader::open(path)
            .with_context(|| format!("cannot open {}", path.display()))?
            .with_guessed_format()?
            .decode()
            .with_context(|| format!("cannot decode {}", path.display()))?;
        let small = image.thumbnail(160, 160).to_rgba8();
        let pixels: Vec<Rgb> = small
            .pixels()
            .filter(|p| p[3] > 127)
            .map(|p| Rgb(p[0], p[1], p[2]))
            .collect();
        Ok(View::read(&pixels))
    }

    pub fn from_color(color: Rgb) -> View {
        let c = color.lch();
        let main = (c.c > 0.03).then_some(Light {
            hue: c.h,
            chroma: c.c,
        });
        View {
            main,
            lantern: None,
            bright: color.luminance(),
        }
    }

    pub fn read(pixels: &[Rgb]) -> View {
        if pixels.is_empty() {
            return View::default();
        }
        let n = pixels.len() as f64;
        let seen: Vec<_> = pixels.iter().map(|p| p.lch()).collect();
        let quantile = |mut v: Vec<f64>, q: f64| {
            v.sort_by(f64::total_cmp);
            v[((q * v.len() as f64) as usize).min(v.len() - 1)]
        };
        let bright = quantile(pixels.iter().map(|p| p.luminance()).collect(), 0.95);
        // A night view is judged by its own light: its brightest parts count as bright.
        let peak = quantile(seen.iter().map(|c| c.l).collect(), 0.97);
        let gain = 1.0 / (peak / 0.75).clamp(0.3, 1.0);

        let (mut weight, mut vivid) = ([0.0; BINS], [0.0; BINS]);
        let (mut xs, mut ys, mut cs) = ([0.0; BINS], [0.0; BINS], [0.0; BINS]);
        for c in &seen {
            let chroma = c.c * gain;
            let w = smooth(0.03, 0.12, chroma)
                * smooth(0.16, 0.5, c.l * gain)
                * (1.0 - 0.7 * smooth(0.88, 0.99, c.l));
            if w <= 0.0 {
                continue;
            }
            let i = (c.h / 5.0) as usize % BINS;
            let (sin, cos) = (c.h * TAU / 360.0).sin_cos();
            weight[i] += w;
            vivid[i] += smooth(0.07, 0.16, chroma) * smooth(0.45, 0.7, c.l * gain);
            xs[i] += w * cos;
            ys[i] += w * sin;
            cs[i] += w * chroma.min(0.32);
        }
        if weight.iter().sum::<f64>() / n < 0.012 {
            return View {
                bright,
                ..View::default()
            };
        }

        let near = |i: usize| (0..9).map(move |k| ((i + BINS + k - 4) % BINS, k as f64 - 4.0));
        let blur = |a: &[f64; BINS]| -> Vec<f64> {
            (0..BINS)
                .map(|i| near(i).map(|(j, d)| a[j] * (-(d * d) / 5.0).exp()).sum())
                .collect()
        };
        let peak_of = |a: &[f64], allowed: &dyn Fn(f64) -> bool| {
            (0..BINS).filter(|i| allowed(*i as f64 * 5.0 + 2.5)).fold(
                None,
                |best: Option<usize>, i| match best {
                    Some(b) if a[b] >= a[i] => Some(b),
                    _ => Some(i),
                },
            )
        };
        let around = |i: usize| {
            let sum = |a: &[f64; BINS]| near(i).map(|(j, _)| a[j]).sum::<f64>();
            let w = sum(&weight);
            Light {
                hue: wrap(sum(&ys).atan2(sum(&xs)) * 360.0 / TAU),
                chroma: if w > 0.0 { sum(&cs) / w } else { 0.0 },
            }
        };
        let main = peak_of(&blur(&weight), &|_| true).map(around);
        let sparks = blur(&vivid);
        let lantern = main.and_then(|m| {
            peak_of(&sparks, &|h| {
                hue_distance(h, 65.0) <= 40.0 && hue_distance(h, m.hue) >= 70.0
            })
            .filter(|&i| sparks[i] / n > 0.0015)
            .map(around)
        });
        View {
            main,
            lantern,
            bright,
        }
    }
}

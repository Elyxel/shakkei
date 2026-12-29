//! The rules of the house: how any borrowed light turns into a Shinkiro palette.

use crate::color::{contrast, hue_distance, lch, lerp, smooth, to_gamma, turn, wrap, Rgb};
use crate::view::View;
use clap::ValueEnum;
use serde::Deserialize;
use std::f64::consts::TAU;

pub const SUMIRE_DEEP: Rgb = Rgb(0x4a, 0x2b, 0xb4);
pub const SUMIRE: Rgb = Rgb(0x76, 0x50, 0xe2);
pub const SUMIRE_BRIGHT: Rgb = Rgb(0xa1, 0x84, 0xfa);
pub const GLOW: Rgb = Rgb(0xa9, 0xdb, 0xff);

/// Hue of washi paper: all text is a barely warm white.
const PAPER: f64 = 85.0;

/// Which light of the wallpaper is taken.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum LightChoice {
    /// The light that fills the wallpaper.
    #[default]
    Main,
    /// The small warm light far away. Falls back to `main` when there is none.
    Lantern,
}

/// How the colour of the wallpaper sounds in the accent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Spectrum {
    /// Every wallpaper keeps a colour of its own, quieter the further it is from Sumire.
    #[default]
    Gentle,
    /// The colour nearly as it is, at full strength.
    Free,
    /// Only the arc from indigo through Sumire to plum.
    Violet,
}

/// The six colours of the terminal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Terminal {
    /// Red and green are full, blue leans to violet, yellow and cyan are quieter.
    #[default]
    Calm,
    /// All six at full strength.
    Clear,
}

/// Everything a person can choose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    pub light: LightChoice,
    pub spectrum: Spectrum,
    pub terminal: Terminal,
    /// 0: surfaces keep the ink of the house. 1: they follow the wallpaper.
    pub borrow: f64,
}

impl Default for Rules {
    fn default() -> Self {
        Rules {
            light: LightChoice::Main,
            spectrum: Spectrum::Gentle,
            terminal: Terminal::Calm,
            borrow: 0.5,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    pub void: Rgb,
    pub surface: Rgb,
    pub container: Rgb,
    pub container_high: Rgb,
    pub container_highest: Rgb,
    pub line: Rgb,
    pub outline: Rgb,
    pub text: Rgb,
    pub text_muted: Rgb,
    pub text_dim: Rgb,
    pub accent: Rgb,
    pub on_accent: Rgb,
    pub accent_deep: Rgb,
    pub accent_bright: Rgb,
    pub accent_soft: Rgb,
    pub on_accent_soft: Rgb,
    pub bubble: Rgb,
    pub on_bubble: Rgb,
    pub error: Rgb,
    pub warning: Rgb,
    pub ok: Rgb,
    pub info: Rgb,
    pub led: Rgb,
    pub term: [Rgb; 16],
    pub glass: f64,
    pub glass_window: f64,
    /// Strength of the light that falls on surfaces.
    pub light: f64,
}

/// Red wallpapers up to this hue turn to plum, warmer ones to amber.
/// The gap keeps the accent away from red, which only ever means an error.
const JUMP: f64 = 38.0;

/// Hue of the view, hue of the accent, and chroma with lightness; `None` is the full voice of Sumire.
type Row = (f64, f64, Option<(f64, f64)>);

/// Blue is deep, never the light sky blue; warm colours are muted like wood and tea.
fn gentle(house: f64) -> [Row; 15] {
    [
        (38.0, 56.0, Some((0.085, 0.70))),
        (70.0, 68.0, Some((0.088, 0.715))),
        (95.0, 80.0, Some((0.085, 0.73))),
        (125.0, 128.0, Some((0.072, 0.72))),
        (150.0, 156.0, Some((0.072, 0.71))),
        (180.0, 188.0, Some((0.066, 0.665))),
        (200.0, 222.0, Some((0.085, 0.60))),
        (216.0, 254.0, Some((0.135, 0.55))),
        (232.0, 264.0, Some((0.18, 0.53))),
        (246.0, 267.0, Some((0.20, 0.52))),
        (258.0, 268.5, Some((0.21, 0.515))),
        (276.0, 277.5, Some((0.205, 0.535))),
        (house, house, None),
        (330.0, 304.0, Some((0.20, 0.55))),
        (398.0, 313.0, Some((0.185, 0.55))),
    ]
}

fn violet(house: f64) -> [Row; 9] {
    [
        (215.0, 273.0, None),
        (255.0, 275.0, None),
        (275.0, 277.5, None),
        (house, house, None),
        (330.0, 304.0, None),
        (372.0, 312.0, None),
        (430.0, 307.0, None),
        (475.0, 294.0, None),
        (575.0, 273.0, None),
    ]
}

/// The accent for a hue: its own hue, chroma and lightness.
fn voice(hue: f64, spectrum: Spectrum) -> (f64, f64, f64) {
    let h = wrap(hue);
    let sumire = SUMIRE.lch();
    let full = (sumire.c, sumire.l);
    let along = |rows: &[Row]| {
        let x = if h < rows[0].0 { h + 360.0 } else { h };
        let i = rows
            .iter()
            .position(|r| x <= r.0)
            .unwrap_or(rows.len() - 1)
            .max(1);
        let (p, q) = (rows[i - 1], rows[i]);
        let t = (x - p.0) / (q.0 - p.0);
        let (from, to) = (p.2.unwrap_or(full), q.2.unwrap_or(full));
        (
            lerp(p.1, q.1, t),
            lerp(from.0, to.0, t),
            lerp(from.1, to.1, t),
        )
    };
    match spectrum {
        Spectrum::Gentle => along(&gentle(sumire.h)),
        Spectrum::Violet => along(&violet(sumire.h)),
        Spectrum::Free => {
            let (past_violet, past_red) = (wrap(h - 296.0), wrap(h - JUMP));
            if past_violet < 102.0 {
                return (lerp(296.0, 312.0, past_violet / 102.0), full.0, full.1);
            }
            let h = if past_red < 37.0 {
                lerp(58.0, 75.0, past_red / 37.0)
            } else {
                h
            };
            if h > 222.0 && h < 330.0 {
                (h, full.0, full.1)
            } else {
                (
                    h,
                    lerp(0.125, 0.155, bump(h, 75.0, 55.0)),
                    lerp(0.67, 0.78, bump(h, 92.0, 60.0)),
                )
            }
        }
    }
}

/// A soft bell over the hue circle: 1 at `at`, 0 from `width` degrees away.
fn bump(h: f64, at: f64, width: f64) -> f64 {
    let d = hue_distance(h, at) / width;
    if d >= 1.0 {
        0.0
    } else {
        ((d * TAU / 2.0).cos() + 1.0) / 2.0
    }
}

/// The same tone at the full strength of a lamp.
fn full(c: Rgb) -> Rgb {
    let k = 255.0 / c.0.max(c.1).max(c.2).max(1) as f64;
    let f = |v: u8| (v as f64 * k).round() as u8;
    Rgb(f(c.0), f(c.1), f(c.2))
}

fn polar(l: f64, c: f64, h: f64) -> (f64, f64, f64) {
    let (sin, cos) = (h * TAU / 360.0).sin_cos();
    (l, c * cos, c * sin)
}

impl Palette {
    pub fn new(view: &View, rules: Rules) -> Palette {
        let house = SUMIRE.lch().h;
        let source = match rules.light {
            LightChoice::Lantern => view.lantern.or(view.main),
            LightChoice::Main => view.main,
        };
        let own = source.is_none();
        let calm = source.map_or(1.0, |s| lerp(0.84, 1.0, smooth(0.04, 0.13, s.chroma)));
        let sumire = SUMIRE.lch();
        let (h, mut c, mut l) = source.map_or((house, sumire.c, sumire.l), |s| {
            voice(s.hue, rules.spectrum)
        });

        // Surfaces: the house's own violet ink, lit by the view. Evening shade
        // stays cool: a warm view colours the light, not the wood.
        let (tint_h, tint_c) = view.main.map_or((house, 0.024), |m| {
            let h = m.hue;
            let c = lerp(0.020, 0.036, smooth(0.03, 0.14, m.chroma));
            (h, c * (1.0 - 0.7 * bump(h, 75.0, 85.0)))
        });
        let (_, ha, hb) = polar(0.0, 0.024, house);
        let (_, ta, tb) = polar(0.0, tint_c, tint_h);
        let (a, b) = (lerp(ha, ta, rules.borrow), lerp(hb, tb, rules.borrow));
        let (ink_c, ink_h) = (a.hypot(b), wrap(b.atan2(a) * 360.0 / TAU));
        let ink = |l: f64, k: f64| lch(l, ink_c * k, ink_h);

        let surface = ink(0.17, 1.0);
        let container_high = ink(0.25, 1.1);
        let text_muted = lch(0.79, 0.5 * ink_c + 0.006, ink_h);
        let text_dim = lch(0.665, 0.7 * ink_c + 0.006, ink_h);

        // The accent: any hue placed on the ladder of Sumire, light from inside.
        let (body, up, down) = (SUMIRE.lch(), SUMIRE_BRIGHT.lch(), SUMIRE_DEEP.lch());
        // Deep accents carry paper-white labels, light ones carry ink.
        let light_label = l < 0.62;
        c *= calm;
        let warm = if light_label {
            0.0
        } else {
            bump(h, 85.0, 55.0)
        };
        let back = turn(body.h, down.h) - 14.0 * warm;
        let fore = turn(body.h, up.h);
        let paper = lch(0.985, 0.006, PAPER);
        let mut accent = lch(l, c, h);
        while light_label && contrast(paper, accent) < 4.6 && l > 0.3 {
            l -= 0.004;
            accent = lch(l, c, h);
        }
        let bright = |l: f64| lch(l, c * up.c / body.c, h + fore);
        let mut bright_l = (l + 0.1).max(up.l);
        let mut accent_bright = bright(bright_l);
        while contrast(accent_bright, container_high) < 5.2 && bright_l < 0.95 {
            bright_l += 0.004;
            accent_bright = bright(bright_l);
        }
        let on_bubble = lch(0.965, 0.008, PAPER);
        let mut bubble_l = 0.43;
        let mut bubble = lch(bubble_l, c * 0.66, h + back);
        while contrast(on_bubble, bubble) < 7.0 && bubble_l > 0.2 {
            bubble_l -= 0.005;
            bubble = lch(bubble_l, c * 0.66, h + back);
        }

        // Terminal: every colour keeps its own hue, leaning at most 8 degrees to the accent.
        let tilt = |at: f64| {
            if own {
                at
            } else {
                wrap(at + turn(at, h).clamp(-8.0, 8.0))
            }
        };
        let solve = |hue: f64, c: f64, ratio: f64| {
            let mut l = 0.4;
            let mut v = lch(l, c, hue);
            while contrast(v, surface) < ratio && l < 0.97 {
                l += 0.003;
                v = lch(l, c, hue);
            }
            v
        };
        // Hue, chroma, contrast with the background: the normal row, then the bright one.
        #[rustfmt::skip]
        let [red, rest @ ..] = match rules.terminal {
            Terminal::Clear => [
                (27.0, 0.19, 4.3), (150.0, 0.13, 7.0), (85.0, 0.13, 8.2), (262.0, 0.19, 4.3), (304.0, 0.19, 4.3), (205.0, 0.10, 7.4),
                (25.0, 0.15, 7.0), (150.0, 0.13, 9.6), (88.0, 0.13, 11.0), (258.0, 0.13, 7.4), (304.0, 0.13, 7.4), (205.0, 0.10, 10.0),
            ],
            Terminal::Calm => [
                (26.0, 0.185, 4.3), (150.0, 0.125, 7.0), (80.0, 0.105, 8.0), (268.0, 0.19, 4.3), (298.0, 0.185, 4.3), (215.0, 0.068, 7.2),
                (25.0, 0.148, 7.0), (150.0, 0.122, 9.6), (82.0, 0.105, 11.0), (270.0, 0.135, 7.4), (300.0, 0.135, 7.4), (215.0, 0.066, 10.0),
            ],
        };
        // Red stays put: it means an error everywhere.
        let still = |(h, c, k): (f64, f64, f64)| solve(h, c, k);
        let lean = |(h, c, k): (f64, f64, f64)| solve(tilt(h), c, k);
        let [green, yellow, blue, magenta, cyan, bright_red, bright_rest @ ..] = rest;
        let [g2, y2, b2, m2, c2] = bright_rest.map(lean);
        #[rustfmt::skip]
        let term = [
            ink(0.265, 1.1), still(red), lean(green), lean(yellow), lean(blue), lean(magenta), lean(cyan), lch(0.93, 0.010, PAPER),
            solve(ink_h, ink_c * 0.8 + 0.01, 4.6), still(bright_red), g2, y2, b2, m2, c2, lch(0.97, 0.008, PAPER),
        ];

        // Glass: as clear as readable text allows over this wallpaper.
        let w = (to_gamma(view.bright.clamp(0.0, 1.0)) * 255.0).round() as u8;
        let wall = Rgb(w, w, w);
        let mut glass = 80;
        while glass < 96 {
            let pane = wall.mix(surface, glass as f64 / 100.0);
            if contrast(text_muted, pane) >= 5.5 && contrast(text_dim, pane) >= 4.5 {
                break;
            }
            glass += 1;
        }

        // Light on surfaces: as strong as the muted text on them can bear.
        let pane = wall.mix(surface, glass as f64 / 100.0);
        let mut light = 30;
        while light > 6 && contrast(text_muted, pane.mix(accent, light as f64 / 100.0)) < 4.5 {
            light -= 1;
        }

        Palette {
            light: light as f64 / 100.0,
            void: ink(0.125, 1.0),
            surface,
            container: ink(0.21, 1.05),
            container_high,
            container_highest: ink(0.295, 1.15),
            line: ink(0.36, 1.15),
            outline: ink(0.52, 1.1),
            text: lch(0.945, 0.010, PAPER),
            text_muted,
            text_dim,
            accent,
            on_accent: if light_label { paper } else { surface },
            accent_deep: lch(l + down.l - body.l, c * down.c / body.c, h + back),
            accent_bright,
            accent_soft: lch(0.33, c * 0.52, h + back),
            on_accent_soft: lch(0.93, 0.03, h),
            bubble,
            on_bubble,
            error: lch(0.68, 0.19, 27.0),
            warning: lch(0.82, 0.14, 80.0),
            ok: lch(0.77, 0.13, 155.0),
            info: lch(0.77, 0.115, 274.0),
            led: full(lch(if light_label { 0.52 } else { 0.7 }, 0.4, h)),
            term,
            glass: glass as f64 / 100.0,
            glass_window: (glass + 6).min(100) as f64 / 100.0,
        }
    }

    /// Every single colour with the name templates use for it.
    pub fn named(&self) -> Vec<(&'static str, Rgb)> {
        vec![
            ("void", self.void),
            ("surface", self.surface),
            ("container", self.container),
            ("container_high", self.container_high),
            ("container_highest", self.container_highest),
            ("line", self.line),
            ("outline", self.outline),
            ("text", self.text),
            ("text_muted", self.text_muted),
            ("text_dim", self.text_dim),
            ("accent", self.accent),
            ("on_accent", self.on_accent),
            ("accent_deep", self.accent_deep),
            ("accent_bright", self.accent_bright),
            ("accent_soft", self.accent_soft),
            ("on_accent_soft", self.on_accent_soft),
            ("bubble", self.bubble),
            ("on_bubble", self.on_bubble),
            ("error", self.error),
            ("warning", self.warning),
            ("ok", self.ok),
            ("info", self.info),
            ("sumire", SUMIRE),
            ("sumire_deep", SUMIRE_DEEP),
            ("sumire_bright", SUMIRE_BRIGHT),
            ("glow", GLOW),
            ("led", self.led),
        ]
    }

    /// The promises of the theme: what is measured, the ratio, and the least it may be.
    pub fn checks(&self, view: &View) -> Vec<(&'static str, f64, f64)> {
        let w = (to_gamma(view.bright.clamp(0.0, 1.0)) * 255.0).round() as u8;
        let pane = Rgb(w, w, w).mix(self.surface, self.glass);
        let least = |on: Rgb, ids: &[usize]| {
            ids.iter()
                .map(|&i| contrast(on, self.term[i]))
                .fold(f64::MAX, f64::min)
        };
        vec![
            ("text on glass", contrast(self.text, pane), 7.0),
            ("muted text on glass", contrast(self.text_muted, pane), 5.5),
            ("dim text on glass", contrast(self.text_dim, pane), 4.4),
            (
                "label on accent",
                contrast(self.on_accent, self.accent),
                4.5,
            ),
            (
                "accent as a shape",
                contrast(self.accent, self.surface),
                3.0,
            ),
            (
                "accent as text",
                contrast(self.accent_bright, self.container_high),
                4.5,
            ),
            (
                "label on soft accent",
                contrast(self.on_accent_soft, self.accent_soft),
                7.0,
            ),
            ("chat bubble", contrast(self.on_bubble, self.bubble), 7.0),
            (
                "muted text in the light",
                contrast(self.text_muted, pane.mix(self.accent, self.light)),
                4.4,
            ),
            ("error text", contrast(self.error, self.container_high), 4.5),
            (
                "terminal colours as text",
                least(self.surface, &[1, 2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 13, 14]),
                4.25,
            ),
            (
                "light text on red, blue, magenta",
                least(self.term[7], &[1, 4, 5]),
                3.5,
            ),
            (
                "black text on green, yellow, cyan",
                least(self.term[0], &[2, 3, 6]),
                4.5,
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::Light;

    const SPECTRA: [Spectrum; 3] = [Spectrum::Gentle, Spectrum::Free, Spectrum::Violet];

    fn view(hue: f64, chroma: f64, bright: f64) -> View {
        View {
            main: Some(Light { hue, chroma }),
            lantern: None,
            bright,
        }
    }

    #[test]
    fn sumire_in_sumire_out() {
        for spectrum in SPECTRA {
            let rules = Rules {
                spectrum,
                ..Rules::default()
            };
            let p = Palette::new(&view(SUMIRE.lch().h, 0.2, 0.3), rules);
            assert_eq!(
                [p.accent_deep, p.accent, p.accent_bright],
                [SUMIRE_DEEP, SUMIRE, SUMIRE_BRIGHT]
            );
            assert_eq!(Palette::new(&View::default(), rules).accent, SUMIRE);
        }
    }

    #[test]
    fn promises_hold_for_every_wallpaper() {
        for spectrum in SPECTRA {
            for hue in 0..360 {
                for chroma in [0.035, 0.08, 0.14, 0.2, 0.3] {
                    for bright in [0.0, 0.3, 0.7, 1.0] {
                        for borrow in [0.0, 0.5, 1.0] {
                            let terminal = if hue % 2 == 0 {
                                Terminal::Clear
                            } else {
                                Terminal::Calm
                            };
                            let v = view(hue as f64, chroma, bright);
                            let p = Palette::new(
                                &v,
                                Rules {
                                    spectrum,
                                    terminal,
                                    borrow,
                                    ..Rules::default()
                                },
                            );
                            for (name, got, least) in p.checks(&v) {
                                assert!(got >= least, "{name}: {got:.2} at hue {hue}, chroma {chroma}, bright {bright}, borrow {borrow}, {spectrum:?}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn red_only_means_error() {
        for spectrum in SPECTRA {
            for hue in 0..360 {
                let p = Palette::new(
                    &view(hue as f64, 0.2, 0.3),
                    Rules {
                        spectrum,
                        ..Rules::default()
                    },
                );
                let h = p.accent.lch().h;
                assert!(
                    hue_distance(h, 27.0) > 25.0,
                    "hue {hue} gives an accent at {h:.0} in {spectrum:?}"
                );
            }
        }
    }

    /// The preview page runs the same rules in JavaScript; both must agree.
    #[test]
    fn matches_the_preview_page() {
        let golden: serde_json::Value =
            serde_json::from_str(include_str!("../tests/golden.json")).unwrap();
        for case in golden.as_array().unwrap() {
            let num = |k: &str| case[k].as_f64().unwrap();
            let text = |k: &str| case[k].as_str().unwrap();
            let rules = Rules {
                light: LightChoice::Main,
                spectrum: Spectrum::from_str(text("spectrum"), true).unwrap(),
                terminal: Terminal::from_str(text("terminal"), true).unwrap(),
                borrow: num("borrow"),
            };
            let p = Palette::new(&view(num("hue"), num("chroma"), num("bright")), rules);
            let mut ours: Vec<String> = p.named().iter().map(|(_, c)| c.to_string()).collect();
            ours.extend(p.term.iter().map(|c| c.to_string()));
            ours.push(format!("{:.2} {:.2}", p.glass, p.light));
            let theirs: Vec<String> = case["colors"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| c.as_str().unwrap().into())
                .collect();
            assert_eq!(ours, theirs, "{rules:?} at hue {}", num("hue"));
        }
    }
}

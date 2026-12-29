//! The picture behind the chats of Telegram: an SVG in the colours of the palette,
//! packed together with the theme, the way Telegram expects it.

use anyhow::{Context, Result};
use image::codecs::jpeg::JpegEncoder;
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Resolvers, Tree};
use std::path::Path;

/// The longer side. Telegram makes anything above 2960 smaller.
const LONG_SIDE: f32 = 2560.0;
const QUALITY: u8 = 96;

/// Stands at the end of the archive and tells what it was made from,
/// so the same picture is never drawn twice.
fn mark(colors: &str, svg: &str) -> String {
    let mut hash = crc32fast::Hasher::new();
    for part in [env!("CARGO_PKG_VERSION"), colors, svg] {
        hash.update(part.as_bytes());
        hash.update(&[0]);
    }
    format!("shakkei {:08x}", hash.finalize())
}

pub fn is_current(theme: &Path, colors: &str, svg: &str) -> bool {
    std::fs::read(theme).is_ok_and(|old| old.ends_with(mark(colors, svg).as_bytes()))
}

/// A theme with its background.
pub fn theme(colors: &str, svg: &str) -> Result<Vec<u8>> {
    let picture = draw(svg).context("cannot draw the background")?;
    let files = [
        ("colors.tdesktop-theme", colors.as_bytes()),
        ("background.jpg", &picture),
    ];
    pack(&files, &mark(colors, svg))
}

fn draw(svg: &str) -> Result<Vec<u8>> {
    let tree = Tree::from_str(svg, &Options::default(), &Resolvers::default())?;
    let size = tree.size();
    let scale = LONG_SIDE / size.width().max(size.height());
    let width = (size.width() * scale).round() as u32;
    let height = (size.height() * scale).round() as u32;
    let mut canvas = Pixmap::new(width, height).context("the picture has no size")?;
    let transform = Transform::from_scale(scale, scale);
    resvg::render(&tree, transform, &mut canvas.as_mut());

    let pixels = soften(canvas.data(), width as usize, height as usize);
    let mut jpeg = Vec::new();
    let color = image::ExtendedColorType::Rgb8;
    JpegEncoder::new_with_quality(&mut jpeg, QUALITY).encode(&pixels, width, height, color)?;
    Ok(jpeg)
}

/// Dark gradients in 8 bits fall apart into stripes. Every pixel of a smooth area takes the mean
/// of four neighbours at a random distance and gets a fine grain, like paper. Edges stay sharp.
fn soften(rgba: &[u8], width: usize, height: usize) -> Vec<u8> {
    const REACH: i32 = 31;
    const SMOOTH: u8 = 2;
    let mut seed = 0x9e37_79b9_u32;
    let mut random = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    let at = |x: i32, y: i32| {
        let x = x.clamp(0, width as i32 - 1) as usize;
        let y = y.clamp(0, height as i32 - 1) as usize;
        &rgba[(y * width + x) * 4..][..3]
    };
    let mut out = Vec::with_capacity(width * height * 3);
    for y in 0..height as i32 {
        for x in 0..width as i32 {
            let dice = random();
            let dx = (dice & 63) as i32 - REACH;
            let dy = (dice >> 6 & 63) as i32 - REACH;
            let own = at(x, y);
            let near = [(dx, dy), (-dx, -dy), (dy, -dx), (-dy, dx)].map(|(i, j)| at(x + i, y + j));
            let smooth = near.iter().all(|other| {
                let pairs = other.iter().zip(own);
                pairs.fold(true, |ok, (a, b)| ok & (a.abs_diff(*b) <= SMOOTH))
            });
            for channel in 0..3 {
                // In quarters of a step, with a triangular grain of up to one step.
                let sum = match smooth {
                    true => near.iter().map(|other| i32::from(other[channel])).sum(),
                    false => i32::from(own[channel]) * 4,
                };
                let shift = 12 + channel * 4;
                let grain = (dice >> shift & 3) as i32 + (dice >> (shift + 2) & 3) as i32 - 3;
                out.push(((sum + grain + 2) >> 2).clamp(0, 255) as u8);
            }
        }
    }
    out
}

/// A zip archive without compression: the picture is compressed already.
fn pack(files: &[(&str, &[u8])], comment: &str) -> Result<Vec<u8>> {
    let (mut out, mut index) = (Vec::new(), Vec::new());
    for (name, data) in files {
        let (crc, size) = (crc32fast::hash(data), u32::try_from(data.len())?);
        let mut about = Vec::new();
        // version 1.0, no flags, stored, midnight of 1 January 1980
        for value in [10_u16, 0, 0, 0, 0x21] {
            about.extend(value.to_le_bytes());
        }
        for value in [crc, size, size] {
            about.extend(value.to_le_bytes());
        }
        about.extend((name.len() as u16).to_le_bytes());
        about.extend(0_u16.to_le_bytes());

        index.extend(b"PK\x01\x02\x0a\x00");
        index.extend(&about);
        index.extend([0; 10]); // no comment, first disk, no attributes
        index.extend(u32::try_from(out.len())?.to_le_bytes());
        index.extend(name.as_bytes());

        out.extend(b"PK\x03\x04");
        out.extend(&about);
        out.extend(name.as_bytes());
        out.extend(*data);
    }
    let (start, count) = (out.len() as u32, files.len() as u16);
    out.extend(&index);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend(count.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend((index.len() as u32).to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend((comment.len() as u16).to_le_bytes());
    out.extend(comment.as_bytes());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 10"><rect width="16" height="10" fill="#204060"/></svg>"##;

    #[test]
    fn a_theme_holds_the_colours_and_a_picture_telegram_accepts() {
        let theme = theme("windowBg: #101010;\n", SVG).unwrap();
        assert!(theme.starts_with(b"PK\x03\x04"));
        assert!(theme.len() < 5 * 1024 * 1024);
        let start = theme.windows(3).position(|w| w == b"\xff\xd8\xff").unwrap();
        let picture = image::load_from_memory(&theme[start..]).unwrap().to_rgb8();
        assert_eq!(picture.dimensions(), (2560, 1600));
        let middle = picture.get_pixel(1280, 800).0;
        for (got, want) in middle.into_iter().zip([0x20_u8, 0x40, 0x60]) {
            assert!(got.abs_diff(want) <= 6, "{middle:?}");
        }
    }

    #[test]
    fn the_same_picture_is_not_drawn_twice() {
        let file = std::env::temp_dir().join(format!("shakkei-theme-{}", std::process::id()));
        assert!(!is_current(&file, "a", SVG));
        std::fs::write(&file, theme("a", SVG).unwrap()).unwrap();
        assert!(is_current(&file, "a", SVG));
        assert!(!is_current(&file, "b", SVG));
        assert!(!is_current(&file, "a", &SVG.replace("204060", "204061")));
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn stripes_disappear_and_edges_stay() {
        // Two flat halves one step apart, then a black square with a sharp edge.
        let (w, h) = (256_usize, 64_usize);
        let mut rgba = vec![255; w * h * 4];
        for (i, pixel) in rgba.chunks_mut(4).enumerate() {
            let x = i % w;
            pixel[..3].fill(match x {
                0..96 => 40,
                96..192 => 41,
                _ => 200,
            });
        }
        let out = soften(&rgba, w, h);
        let mean = |from: usize, to: usize| {
            let cells = (0..h).flat_map(|y| (from..to).map(move |x| (y * w + x) * 3));
            cells.map(|i| f64::from(out[i])).sum::<f64>() / ((to - from) * h) as f64
        };
        let middle = mean(94, 98);
        assert!((40.3..40.7).contains(&middle), "{middle}");
        assert!((mean(188, 192) - 41.0).abs() < 0.3 && (mean(192, 196) - 200.0).abs() < 0.3);
    }

    #[test]
    fn a_broken_svg_is_an_error() {
        assert!(theme("a", "<svg").is_err());
    }
}

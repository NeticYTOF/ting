//! Image -> half-block glyph renderer.
//!
//! Pixels are packed two-per-cell (top = foreground, bottom = background)
//! and emitted with truecolor SGR sequences, one line per terminal row.

use image::imageops::FilterType;
use lofty::file::TaggedFileExt;
use std::path::Path;
pub fn render_path(path: &str, cols: u16, rows: u16) -> Result<Vec<String>, String> {
    let path = path.trim();
    if path.is_empty() {
        return Err("no art path given".into());
    }
    let img = load_image(path)?;
    let cols = cols.max(2) as u32;
    let rows = rows.max(2) as u32;
    // Fit inside the cell grid without stretching. A cell is about twice as
    // tall as wide, so the grid is cols x (rows * 2) square-ish pixels.
    let (iw, ih) = (img.width().max(1) as f64, img.height().max(1) as f64);
    let scale = (cols as f64 / iw).min((rows * 2) as f64 / ih);
    let fw = ((iw * scale).round() as u32).clamp(1, cols);
    let mut fh = ((ih * scale).round() as u32).clamp(2, rows * 2);
    fh &= !1; // whole cells only
    let fh = fh.max(2);
    // Area-averaged downscale, then a per-cell choice between a half
    // block and a two-colour quadrant: whichever reconstructs the cell
    // with less error wins. Quadrants carry four pixels per cell, so
    // curves step at half-cell width instead of full.
    // Two pixels per cell horizontally (quadrants), two vertically (the
    // half-block pair): a cell owns a 2×2 patch of the source.
    let px_w = (fw * 2).min(cols * 2);
    let px_h = fh & !1;
    let resized = img.resize_exact(px_w, px_h, FilterType::Triangle);
    let rgba = resized.to_rgba8();
    let (w, h) = rgba.dimensions();
    let cells_w = (w / 2).max(1);
    let pad = ((cols - cells_w) / 2) as usize;

    #[derive(Clone, Copy, Default)]
    struct Rgb {
        r: f64,
        g: f64,
        b: f64,
    }
    impl Rgb {
        fn of(p: &image::Rgba<u8>) -> Self {
            Self {
                r: p[0] as f64,
                g: p[1] as f64,
                b: p[2] as f64,
            }
        }
        fn avg(items: &[&image::Rgba<u8>]) -> Self {
            let n = items.len().max(1) as f64;
            let mut c = Self::default();
            for p in items {
                c.r += p[0] as f64;
                c.g += p[1] as f64;
                c.b += p[2] as f64;
            }
            Self {
                r: c.r / n,
                g: c.g / n,
                b: c.b / n,
            }
        }
        fn dist2(self, p: &image::Rgba<u8>) -> f64 {
            let dr = self.r - p[0] as f64;
            let dg = self.g - p[1] as f64;
            let db = self.b - p[2] as f64;
            dr * dr + dg * dg + db * db
        }
        fn ansi(self, layer: u8) -> String {
            format!(
                "\x1b[{};2;{};{};{}m",
                layer,
                self.r.round() as u8,
                self.g.round() as u8,
                self.b.round() as u8
            )
        }
    }

    const QUADRANT: [char; 16] = [
        ' ', '▘', '▝', '▀', '▖', '▌', '▞', '▛', '▗', '▚', '▐', '▜', '▄', '▙', '▟', '█',
    ];

    let mut lines = Vec::with_capacity((h / 2) as usize);
    for cy in 0..(h / 2) {
        let y0 = cy * 2;
        let y1 = cy * 2 + 1;
        let mut line = String::with_capacity(w as usize * 24 + pad);
        line.push_str(&" ".repeat(pad));
        for x in 0..cells_w {
            let x0 = x * 2;
            let x1 = x0 + 1;
            let (tl, tr, bl, br) = (
                *rgba.get_pixel(x0, y0),
                *rgba.get_pixel(x1.min(w - 1), y0),
                *rgba.get_pixel(x0, y1),
                *rgba.get_pixel(x1.min(w - 1), y1),
            );
            // Half block: the two-row split the old renderer used.
            let half_fg = Rgb::avg(&[&tl, &tr]);
            let half_bg = Rgb::avg(&[&bl, &br]);
            let half_err = half_fg.dist2(&tl)
                + half_fg.dist2(&tr)
                + half_bg.dist2(&bl)
                + half_bg.dist2(&br);

            // Quadrant: split the 2×2 patch into two colour groups.
            let pixels = [tl, tr, bl, br];
            let seed_a = Rgb::of(&pixels[0]);
            let seed_b = Rgb::of(&pixels[3]);
            let mut mask = 0usize;
            for (i, p) in pixels.iter().enumerate() {
                if seed_a.dist2(p) <= seed_b.dist2(p) {
                    mask |= 1 << i;
                }
            }
            let mut group_a: Vec<&image::Rgba<u8>> = Vec::new();
            let mut group_b: Vec<&image::Rgba<u8>> = Vec::new();
            for (i, p) in pixels.iter().enumerate() {
                if mask & (1 << i) != 0 {
                    group_a.push(p);
                } else {
                    group_b.push(p);
                }
            }
            let quad_err = if group_a.is_empty() || group_b.is_empty() {
                f64::MAX
            } else {
                let a = Rgb::avg(&group_a);
                let b = Rgb::avg(&group_b);
                group_a.iter().map(|p| a.dist2(p)).sum::<f64>()
                    + group_b.iter().map(|p| b.dist2(p)).sum::<f64>()
            };
            if quad_err <= half_err {
                let a = Rgb::avg(&group_a);
                let b = Rgb::avg(&group_b);
                line.push_str(&a.ansi(38));
                line.push_str(&b.ansi(48));
                line.push(QUADRANT[mask]);
            } else {
                line.push_str(&half_fg.ansi(38));
                line.push_str(&half_bg.ansi(48));
                line.push('\u{2580}');
            }
        }
        line.push_str("\x1b[0m");
        lines.push(line);
    }
    Ok(lines)
}

/// Dominant-color palette for the album theme: the most vibrant color
/// from a quantized histogram becomes the accent; the background is a
/// darkened, desaturated cousin of it. Contrast between the two is
/// enforced via WCAG relative luminance.
type Palette = ((u8, u8, u8), (u8, u8, u8));

pub fn palette_path(path: &str) -> Result<Palette, String> {
    let img = load_image(path)?;
    // Downsample hard: color statistics don't need many pixels.
    let small = img.resize_exact(48, 48, FilterType::Nearest);
    let rgba = small.to_rgba8();
    Ok(palette_from_pixels(&rgba))
}

/// Core palette math over raw RGBA pixels — testable without image files.
pub fn palette_from_pixels(rgba: &[u8]) -> Palette {
    // 6-bit-per-channel quantized histogram, weighted by saturation so
    // vibrant art colors beat muddy grays even when grays dominate.
    let mut buckets = std::collections::HashMap::<u32, (f32, f32, f32, f32)>::new();
    #[allow(clippy::chunks_exact_to_as_chunks)]
    for px in rgba.chunks_exact(4) {
        let [r, g, b, a] = [px[0], px[1], px[2], px[3]];
        if a < 32 {
            continue; // transparent pixels carry no color
        }
        let key: u32 = (u32::from(r >> 2) << 12) | (u32::from(g >> 2) << 6) | u32::from(b >> 2);
        let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
        let sat = (mx.saturating_sub(mn)) as f32 / 255.0;
        let weight = 0.3 + sat * 2.7; // vibrancy bias
        let e = buckets.entry(key).or_insert((0.0, 0.0, 0.0, 0.0));
        e.0 += weight;
        e.1 += r as f32 * weight;
        e.2 += g as f32 * weight;
        e.3 += b as f32 * weight;
    }

    // Score = weight × saturation²; keep the best bucket's mean color.
    let mut best: (f32, u8, u8, u8) = (0.0, 0, 0, 0);
    for (count, rs, gs, bs) in buckets.values() {
        let r = (rs / count) as u8;
        let g = (gs / count) as u8;
        let b = (bs / count) as u8;
        let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
        let sat = (mx.saturating_sub(mn)) as f32 / 255.0;
        let score = count * sat * sat;
        if score > best.0 {
            best = (score, r, g, b);
        }
    }
    // Grayscale art has no vibrant bucket: use a gentle neutral palette
    // rather than an invisible black accent.
    let (cr, cg, cb) = if best.0 < 0.01 {
        (150, 165, 190)
    } else {
        (best.1, best.2, best.3)
    };

    // Background: the accent hue, squashed dark and low-saturation.
    let tinge = 0.24;
    let base = 10.0;
    let bgr = (base + cr as f32 * tinge) as u8;
    let bgg = (base + cg as f32 * tinge) as u8;
    let bgb = (base + cb as f32 * tinge) as u8;

    // Enforce contrast: scale the accent's channels proportionally so its
    // hue and saturation survive; only the luminance rises.
    let mut ar = cr;
    let mut ag = cg;
    let mut ab = cb;
    for step in 0..24 {
        if contrast_ratio((ar, ag, ab), (bgr, bgg, bgb)) >= 4.5 {
            break;
        }
        let gain = 1.0 + 0.12 + step as f32 * 0.02;
        ar = (cr as f32 * gain).min(255.0) as u8;
        ag = (cg as f32 * gain).min(255.0) as u8;
        ab = (cb as f32 * gain).min(255.0) as u8;
    }
    ((ar, ag, ab), (bgr, bgg, bgb))
}

/// WCAG relative luminance + contrast ratio.
fn contrast_ratio(a: (u8, u8, u8), b: (u8, u8, u8)) -> f32 {
    let lum = |c: (u8, u8, u8)| -> f32 {
        let f = |v: u8| {
            let s = v as f32 / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(c.0) + 0.7152 * f(c.1) + 0.0722 * f(c.2)
    };
    let (la, lb) = (lum(a), lum(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

fn load_image(path: &str) -> Result<image::DynamicImage, String> {
    let p = Path::new(path);
    if !p.exists() {
        return Err(format!("file not found: {path}"));
    }
    // Try direct image first.
    if let Ok(reader) = image::ImageReader::open(p) {
        if let Ok(img) = reader.decode() {
            return Ok(img);
        }
    }
    let tagged = lofty::probe::Probe::open(p)
        .map_err(|e| format!("cannot open: {e}"))?
        .read()
        .map_err(|e| format!("cannot read: {e}"))?;
    let mut picture = None;
    for tag in tagged.tags() {
        if let Some(pic) = tag.pictures().first() {
            picture = Some(pic.clone());
            break;
        }
    }
    let picture = picture.ok_or("no cover art found")?;
    image::load_from_memory(picture.data()).map_err(|e| format!("cover art unreadable: {e}"))
}

#[cfg(test)]
mod palette_tests {
    use super::*;

    fn pixels(colors: &[(u8, u8, u8)]) -> Vec<u8> {
        let mut out = Vec::new();
        for (r, g, b) in colors {
            out.extend_from_slice(&[*r, *g, *b, 255]);
        }
        out
    }

    fn luminance(c: (u8, u8, u8)) -> f32 {
        let f = |v: u8| {
            let s = v as f32 / 255.0;
            if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * f(c.0) + 0.7152 * f(c.1) + 0.0722 * f(c.2)
    }

    fn ratio(a: (u8, u8, u8), b: (u8, u8, u8)) -> f32 {
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    #[test]
    fn very_dark_cover_still_gets_a_visible_accent() {
        let (accent, bg) = palette_from_pixels(&pixels(&[(12, 14, 20), (16, 18, 24), (10, 12, 18)]));
        assert!(ratio(accent, bg) >= 4.5, "dark cover contrast {:.2}", ratio(accent, bg));
        assert!(u32::from(accent.0) + u32::from(accent.1) + u32::from(accent.2) > 120, "accent not black: {accent:?}");
    }

    #[test]
    fn very_bright_cover_gets_a_dark_tint() {
        let (accent, bg) = palette_from_pixels(&pixels(&[(250, 248, 245), (255, 255, 255), (240, 244, 250)]));
        assert!(ratio(accent, bg) >= 4.5, "bright cover contrast {:.2}", ratio(accent, bg));
        assert!(u32::from(bg.0) + u32::from(bg.1) + u32::from(bg.2) < 260, "background stays dark: {bg:?}");
    }

    #[test]
    fn grayscale_cover_gets_a_neutral_fallback() {
        let (accent, bg) = palette_from_pixels(&pixels(&[(60, 60, 60), (128, 128, 128), (200, 200, 200)]));
        assert!(ratio(accent, bg) >= 4.5, "grayscale contrast {:.2}", ratio(accent, bg));
        assert!(u32::from(accent.0) + u32::from(accent.1) + u32::from(accent.2) > 200, "neutral accent visible: {accent:?}");
    }

    fn visible_cells(line: &str) -> usize {
        line.matches('\u{2580}').count()
    }

    #[test]
    fn wide_cover_is_fitted_not_stretched() {
        let dir = std::env::temp_dir().join("ting-art-fit-test");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("wide.png");
        image::RgbaImage::from_pixel(200, 100, image::Rgba([200, 40, 40, 255]))
            .save(&path)
            .unwrap();
        // 2:1 picture in a 40x20 cell grid (40x40 pixels): width 40 -> 20 px tall -> 10 rows.
        let lines = render_path(path.to_str().unwrap(), 40, 20).unwrap();
        assert_eq!(lines.len(), 10);
        assert!(lines.iter().all(|l| visible_cells(l) == 40));
        // Square cover keeps the full square.
        let sq = dir.join("sq.png");
        image::RgbaImage::from_pixel(64, 64, image::Rgba([40, 40, 200, 255]))
            .save(&sq)
            .unwrap();
        let lines = render_path(sq.to_str().unwrap(), 40, 20).unwrap();
        assert_eq!(lines.len(), 20);
        assert!(lines.iter().all(|l| visible_cells(l) == 40));
    }
}

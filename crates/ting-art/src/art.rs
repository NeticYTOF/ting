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
    let resized = img.resize_exact(cols, rows * 2, FilterType::CatmullRom);
    let rgba = resized.to_rgba8();
    let (w, h) = rgba.dimensions();

    let mut lines = Vec::with_capacity(rows as usize);
    for cy in 0..rows {
        let y0 = (cy * 2).min(h.saturating_sub(1));
        let y1 = (cy * 2 + 1).min(h - 1);
        let mut line = String::with_capacity(w as usize * 24);
        for x in 0..w {
            let top = rgba.get_pixel(x, y0);
            let bot = rgba.get_pixel(x, y1);
            let tr = contrast(top[0]);
            let tg = contrast(top[1]);
            let tb = contrast(top[2]);
            let br = contrast(bot[0]);
            let bg = contrast(bot[1]);
            let bb = contrast(bot[2]);
            line.push_str(&format!(
                "\x1b[38;2;{tr};{tg};{tb};48;2;{br};{bg};{bb}m\u{2580}"
            ));
        }
        line.push_str("\x1b[0m");
        lines.push(line);
    }
    Ok(lines)
}

/// Slight punch so dark covers still read on dark themes.
fn contrast(v: u8) -> u8 {
    let f = (v as f32 / 255.0).powf(0.85);
    (f * 255.0).round() as u8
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

    // 6-bit-per-channel quantized histogram, weighted by saturation so
    // vibrant art colors beat muddy grays even when grays dominate.
    let mut buckets = std::collections::HashMap::<u32, (f32, f32, f32, f32)>::new();
    for (_, _, px) in rgba.enumerate_pixels() {
        let [r, g, b, a] = px.0;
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
    let (cr, cg, cb) = (best.1, best.2, best.3);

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
    Ok(((ar, ag, ab), (bgr, bgg, bgb)))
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

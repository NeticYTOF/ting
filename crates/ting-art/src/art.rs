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

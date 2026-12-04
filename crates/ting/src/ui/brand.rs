//! The splash brand: a glowing vinyl disc and the ting wordmark, drawn as
//! real pixels through half blocks — every cell carries two vertical
//! pixels (▀ keeps its own foreground and background colours), and the
//! letterforms are vector shapes supersampled 4×4, so edges stay sharp
//! instead of appearing as block-letter staircases.

use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};

type Rgb = (u8, u8, u8);

const SKY: (f32, f32, f32) = (138.0, 212.0, 255.0);
const LAVENDER: (f32, f32, f32) = (183.0, 156.0, 255.0);
const STEEL: (f32, f32, f32) = (96.0, 128.0, 168.0);

fn mix(a: (f32, f32, f32), b: (f32, f32, f32), t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    (
        (a.0 + (b.0 - a.0) * t).round() as u8,
        (a.1 + (b.1 - a.1) * t).round() as u8,
        (a.2 + (b.2 - a.2) * t).round() as u8,
    )
}

fn theme_bg() -> Rgb {
    let (r, g, b) = crate::ui::THEME.read().bg;
    (r, g, b)
}

/// The wordmark's two gradient endpoints (tests and the tagline reuse it).
pub fn wordmark_gradient() -> [Color; 2] {
    let a = mix(SKY, LAVENDER, 0.0);
    let b = mix(SKY, LAVENDER, 1.0);
    [Color::Rgb(a.0, a.1, a.2), Color::Rgb(b.0, b.1, b.2)]
}

// ---- pixel canvas ---------------------------------------------------------

/// One pixel of coverage over a colour: 0 = background, 255 = full ink.
type Pixel = (u8, u8, u8, u8);

fn over(bg: Rgb, px: Pixel) -> Color {
    let a = px.3 as f32 / 255.0;
    let r = (px.0 as f32 * a + bg.0 as f32 * (1.0 - a)).round() as u8;
    let g = (px.1 as f32 * a + bg.1 as f32 * (1.0 - a)).round() as u8;
    let b = (px.2 as f32 * a + bg.2 as f32 * (1.0 - a)).round() as u8;
    Color::Rgb(r, g, b)
}

/// Turn a pixel grid into half-block lines: each cell shows two vertical
/// pixels (▀ with independent fg/bg), empty cells stay background.
fn to_lines(px: &[Vec<Pixel>]) -> Vec<Line<'static>> {
    let bg = theme_bg();
    let bg_color = Color::Rgb(bg.0, bg.1, bg.2);
    let mut out = Vec::with_capacity(px.len().div_ceil(2));
    let mut row = 0;
    while row < px.len() {
        let top_row = &px[row];
        let bottom_row = px.get(row + 1);
        let mut spans = Vec::with_capacity(top_row.len());
        for (x, top) in top_row.iter().enumerate() {
            let bottom = bottom_row
                .and_then(|r| r.get(x))
                .copied()
                .unwrap_or((0, 0, 0, 0));
            let top_ink = top.3 > 0;
            let bottom_ink = bottom.3 > 0;
            if !top_ink && !bottom_ink {
                spans.push(Span::styled(" ", Style::new().bg(bg_color)));
            } else {
                spans.push(Span::styled(
                    "▀",
                    Style::new().fg(over(bg, *top)).bg(over(bg, bottom)),
                ));
            }
        }
        out.push(Line::from(spans));
        row += 2;
    }
    out
}

/// Composite the pixel grid down to opaque RGB over the theme bg.
fn grid_to_rgb(grid: &[Vec<Pixel>]) -> Vec<u8> {
    let bg = theme_bg();
    let mut out = Vec::with_capacity(grid.len() * grid.first().map_or(0, |r| r.len()) * 3);
    for row in grid {
        for px in row {
            let a = px.3 as f32 / 255.0;
            out.push((px.0 as f32 * a + bg.0 as f32 * (1.0 - a)).round() as u8);
            out.push((px.1 as f32 * a + bg.1 as f32 * (1.0 - a)).round() as u8);
            out.push((px.2 as f32 * a + bg.2 as f32 * (1.0 - a)).round() as u8);
        }
    }
    out
}

/// Half-block lines from the RGB raster: each cell keeps two vertical
/// pixels (▀ foreground = top, background = bottom).
fn rgb_to_lines(rgb: &[u8], px_w: usize, px_h: usize) -> Vec<Line<'static>> {
    if rgb.len() < px_w * px_h * 3 {
        return Vec::new();
    }
    let bg = theme_bg();
    let bg_color = Color::Rgb(bg.0, bg.1, bg.2);
    let px = |x: usize, y: usize| -> Color {
        let k = (y * px_w + x) * 3;
        Color::Rgb(rgb[k], rgb[k + 1], rgb[k + 2])
    };
    let mut out = Vec::with_capacity(px_h.div_ceil(2));
    let mut row = 0;
    while row < px_h {
        let mut spans = Vec::with_capacity(px_w);
        for x in 0..px_w {
            let top = px(x, row);
            let bottom = if row + 1 < px_h {
                px(x, row + 1)
            } else {
                bg_color
            };
            spans.push(Span::styled(
                "▀",
                Style::new().fg(top).bg(bottom),
            ));
        }
        out.push(Line::from(spans));
        row += 2;
    }
    out
}

fn blank_grid(w: usize, h: usize) -> Vec<Vec<Pixel>> {
    vec![vec![(0, 0, 0, 0); w]; h]
}

// ---- the wordmark ---------------------------------------------------------

/// A capsule (line segment with radius) and its signed distance.
fn capsule(p: (f32, f32), a: (f32, f32), b: (f32, f32), r: f32) -> f32 {
    let (px, py) = (p.0 - a.0, p.1 - a.1);
    let (bx, by) = (b.0 - a.0, b.1 - a.1);
    let len2 = bx * bx + by * by;
    let t = if len2 > 0.0 {
        ((px * bx + py * by) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (dx, dy) = (px - bx * t, py - by * t);
    (dx * dx + dy * dy).sqrt() - r
}

fn circle(p: (f32, f32), c: (f32, f32), r: f32) -> f32 {
    let (dx, dy) = (p.0 - c.0, p.1 - c.1);
    (dx * dx + dy * dy).sqrt() - r
}

/// An annulus sector: the bowl of the g.
fn arc(p: (f32, f32), c: (f32, f32), r_outer: f32, r_inner: f32, y_min: f32) -> f32 {
    let d = circle(p, c, (r_outer + r_inner) * 0.5).abs() - (r_outer - r_inner) * 0.5;
    if p.1 < y_min {
        // Below the cut line only the ring's sides remain.
        let cut = y_min - p.1;
        d.max(cut)
    } else {
        d
    }
}

/// Coverage of the four letters at one point, in letter-space units
/// (baseline at y = 0, ascenders up, x-height 1.0).
fn wordmark_sdf(p: (f32, f32)) -> f32 {
    let stroke = 0.105;
    // t: stem, crossbar near the x-height and a soft foot.
    let t_stem = capsule(p, (0.06, 0.02), (0.06, 1.30), stroke);
    let t_bar = capsule(p, (-0.24, 1.00), (0.40, 1.00), stroke * 0.9);
    let t_foot = capsule(p, (0.06, 0.07), (0.30, 0.18), stroke * 0.8);
    let t = t_stem.min(t_bar).min(t_foot);
    // i: stem and dot, offset past the t.
    let ix = 0.88;
    let i_stem = capsule(p, (ix, 0.0), (ix, 1.0), stroke);
    let i_dot = circle(p, (ix, 1.28), stroke);
    let i = i_stem.min(i_dot);
    // n: left stem, right stem and the arch over them.
    let nx = 1.38;
    let n_left = capsule(p, (nx, 0.0), (nx, 1.0), stroke);
    let n_right = capsule(p, (nx + 0.72, 0.0), (nx + 0.72, 0.66), stroke);
    let n_arch = arc(p, (nx + 0.36, 0.60), 0.36 + stroke, 0.36 - stroke, 0.60);
    let n = n_left.min(n_right).min(n_arch);
    // g: bowl ring, right stem and the descender hook.
    let gx = 2.55;
    let g_bowl = circle(p, (gx + 0.36, 0.40), 0.40).abs() - stroke;
    let g_stem = capsule(p, (gx + 0.76, 0.80), (gx + 0.76, -0.34), stroke);
    let g_hook = capsule(p, (gx + 0.76, -0.34), (gx + 0.38, -0.34), stroke);
    let g_tail = capsule(p, (gx + 0.38, -0.34), (gx + 0.28, -0.14), stroke * 0.9);
    let g = g_bowl.min(g_stem).min(g_hook).min(g_tail);
    t.min(i).min(n).min(g)
}

const WORDMARK_W: f32 = 3.74;
const WORDMARK_H: f32 = 1.76; // ascender top (1.41) + descender bottom (0.35)

/// The ting wordmark at `px_w` × `px_h` pixels, ready as half-block lines.
pub fn wordmark_lines(px_w: usize, px_h: usize) -> Vec<Line<'static>> {
    let rgb = wordmark_rgb(px_w, px_h);
    rgb_to_lines(&rgb, px_w, px_h)
}

/// The wordmark as straight RGB (composited over the theme background),
/// row-major — the same raster the half-block path and the graphics
/// protocol both use, so the two paths can never drift apart.
pub fn wordmark_rgb(px_w: usize, px_h: usize) -> Vec<u8> {
    if px_w < 8 || px_h < 4 {
        return Vec::new();
    }
    let scale = (px_w as f32 / WORDMARK_W)
        .min(px_h as f32 / WORDMARK_H)
        .max(0.1);
    let used_w = WORDMARK_W * scale;
    let used_h = WORDMARK_H * scale;
    let ox = (px_w as f32 - used_w) * 0.5;
    // The vertical box runs from the ascender top down to the descender
    // bottom: baseline sits ASC_DESC_DESC px above the canvas bottom.
    let oy = (px_h as f32 - used_h) * 0.5;
    const DESC: f32 = 0.36;
    const ASC: f32 = 1.40;
    let mut grid = blank_grid(px_w, px_h);
    const SS: usize = 4;
    for (y, row) in grid.iter_mut().enumerate() {
        for (x, cell) in row.iter_mut().enumerate() {
            let mut hits = 0u32;
            for sy in 0..SS {
                for sx in 0..SS {
                    let fx = x as f32 + (sx as f32 + 0.5) / SS as f32;
                    let fy = y as f32 + (sy as f32 + 0.5) / SS as f32;
                    // Into letter space: canvas top = ascender, bottom =
                    // descender, baseline in between.
                    let lx = (fx - ox) / scale;
                    let ly = ASC - (fy - oy) / scale;
                    if wordmark_sdf((lx, ly)) <= 0.0 {
                        hits += 1;
                    }
                }
            }
            if hits > 0 {
                let alpha = (hits as f32 / (SS * SS) as f32 * 255.0) as u8;
                let t = x as f32 / px_w.max(1) as f32;
                let (r, g, b) = mix(SKY, LAVENDER, t);
                *cell = (r, g, b, alpha);
            }
        }
    }
    grid_to_rgb(&grid)
}

// ---- the disc -------------------------------------------------------------

/// A vinyl disc: a soft steel body, a brighter rim, one groove ring and a
/// punched centre — every edge antialiased by supersampling.
pub fn disc_lines(px_w: usize, px_h: usize) -> Vec<Line<'static>> {
    let rgb = disc_rgb(px_w, px_h);
    rgb_to_lines(&rgb, px_w, px_h)
}

/// The disc as straight RGB, row-major (see `wordmark_rgb`).
pub fn disc_rgb(px_w: usize, px_h: usize) -> Vec<u8> {
    if px_w < 8 || px_h < 6 {
        return Vec::new();
    }
    let cx = px_w as f32 * 0.5;
    let cy = px_h as f32 * 0.5;
    let radius = (px_w.min(px_h) as f32 * 0.5 - 0.5).max(1.0);
    let mut grid = blank_grid(px_w, px_h);
    const SS: usize = 3;
    for (y, row) in grid.iter_mut().enumerate() {
        for (x, cell) in row.iter_mut().enumerate() {
            let mut ink = 0.0f32;
            for sy in 0..SS {
                for sx in 0..SS {
                    let fx = x as f32 + (sx as f32 + 0.5) / SS as f32;
                    let fy = y as f32 + (sy as f32 + 0.5) / SS as f32;
                    let d = circle((fx, fy), (cx, cy), radius);
                    let r = 1.0 - d / radius.max(1.0); // 1 at centre, 0 at rim
                    if d <= 0.0 {
                        // Rim line.
                        let rim = 1.0 - (-d).abs() / 0.9;
                        let body = 0.16 + 0.10 * (1.0 - r);
                        // One groove ring at ~72% of the radius.
                        let groove_d = circle((fx, fy), (cx, cy), radius * 0.72);
                        let groove = 1.0 - groove_d.abs() / 0.8;
                        let hole = circle((fx, fy), (cx, cy), radius * 0.22);
                        let mut a = body.max(rim.max(0.0) * 0.55).max(groove.max(0.0) * 0.22);
                        if hole <= 0.0 {
                            a = 0.0;
                        }
                        // Gentle top-light shading.
                        let shade =
                            0.75 + 0.25 * (1.0 - (fy - (cy - radius)).max(0.0) / (2.0 * radius));
                        ink += a.clamp(0.0, 1.0) * shade;
                    }
                }
            }
            if ink > 0.0 {
                let alpha = (ink / (SS * SS) as f32 * 255.0).clamp(0.0, 255.0) as u8;
                let tint = 0.35
                    + 0.25
                        * (1.0
                            - ((y as f32 - cy).powi(2) + (x as f32 - cx).powi(2)).sqrt()
                                / radius.max(1.0));
                let (r, g, b) = mix(STEEL, SKY, tint);
                *cell = (r, g, b, alpha);
            }
        }
    }
    grid_to_rgb(&grid)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bg_color() -> Color {
        let bg = theme_bg();
        Color::Rgb(bg.0, bg.1, bg.2)
    }

    /// Rows that carry at least one pixel differing from the background.
    fn inked_rows(lines: &[Line<'static>]) -> usize {
        let bg = bg_color();
        lines
            .iter()
            .filter(|l| {
                l.spans.iter().any(|s| {
                    s.style.fg.is_some_and(|c| c != bg)
                        || s.style.bg.is_some_and(|c| c != bg)
                })
            })
            .count()
    }

    #[test]
    fn wordmark_draws_dense_pixels_with_a_gradient() {
        let lines = wordmark_lines(40, 16);
        assert!(inked_rows(&lines) >= 6, "the mark needs vertical detail");
        // The wash runs left to right: the leftmost and rightmost inked
        // foreground colours must differ.
        let bg = bg_color();
        let mut first: Option<Color> = None;
        let mut last: Option<Color> = None;
        for l in &lines {
            for s in &l.spans {
                if let Some(fg) = s.style.fg {
                    if fg != bg {
                        if first.is_none() {
                            first = Some(fg);
                        }
                        last = Some(fg);
                    }
                }
            }
        }
        assert!(first.is_some() && last.is_some());
        assert_ne!(first, last, "sky → lavender wash");
    }

    #[test]
    fn disc_is_a_ring_with_a_punched_centre() {
        let lines = disc_lines(40, 20);
        assert!(inked_rows(&lines) >= 8, "the disc covers most rows");
        // The centre cell is the punched hole: both halves sit on the
        // background colour.
        let bg = bg_color();
        let mid = &lines[lines.len() / 2];
        let cell = &mid.spans[mid.spans.len() / 2];
        assert_eq!(cell.style.fg, Some(bg), "top pixel of the hole");
        assert_eq!(cell.style.bg, Some(bg), "bottom pixel of the hole");
    }
}

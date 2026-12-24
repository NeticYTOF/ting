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

/// The page colour the raster is composited over (and the sixel encoder
/// treats as transparent). Same source the cells paint behind the art.
pub fn page_bg() -> (u8, u8, u8) {
    theme_bg()
}

/// The same hues, deep enough to be seen on light paper.
fn on_page((r, g, b): Rgb) -> Rgb {
    if !crate::ui::THEME.read().light() {
        return (r, g, b);
    }
    let deep = |v: u8| (v as f32 * 0.62) as u8;
    (deep(r), deep(g), deep(b))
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


fn blank_grid(w: usize, h: usize) -> Vec<Vec<Pixel>> {
    vec![vec![(0, 0, 0, 0); w]; h]
}

/// Composite a coverage grid over the background into a packed RGB
/// raster: the one source the glyph, kitty and sixel outputs all read.
fn grid_to_rgb(grid: &[Vec<Pixel>]) -> Vec<u8> {
    let bg = theme_bg();
    let h = grid.len();
    let w = grid.first().map(|r| r.len()).unwrap_or(0);
    let mut out = Vec::with_capacity(w * h * 3);
    for row in grid {
        for &(r, g, b, a) in row {
            let t = a as f32 / 255.0;
            out.push((r as f32 * t + bg.0 as f32 * (1.0 - t)).round() as u8);
            out.push((g as f32 * t + bg.1 as f32 * (1.0 - t)).round() as u8);
            out.push((b as f32 * t + bg.2 as f32 * (1.0 - t)).round() as u8);
        }
    }
    out
}

/// True for any glyph the artwork fallback can emit (braille dots or a
/// solid block): tests use this instead of matching a single character.
pub fn is_ink_char(c: char) -> bool {
    matches!(c, '█' | '▀' | '▌' | '▐' | '▘' | '▝' | '▖' | '▗' | '▚' | '▞' | '▛' | '▜' | '▙' | '▟')
        || ('\u{2801}'..='\u{28FF}').contains(&c)
}

/// Braille-block lines: each cell carries a 2×4 dot patch — square dots
/// (a cell is twice as tall as it is wide, so 2×4 dots are physically
/// square) with a single foreground colour per cell. Eight dots per cell
/// keep curves smooth: the outline steps at dot size, not cell size.
/// The vector source is supersampled, so edges stay anti-aliased.
pub fn rgb_to_lines(rgb: &[u8], px_w: usize, px_h: usize) -> Vec<Line<'static>> {
    if px_w < 2 || px_h < 4 || rgb.len() < px_w * px_h * 3 {
        return Vec::new();
    }
    let bg = theme_bg();
    let bg_color = Color::Rgb(bg.0, bg.1, bg.2);
    let px = |x: usize, y: usize| -> (u8, u8, u8) {
        let k = (y * px_w + x) * 3;
        (rgb[k], rgb[k + 1], rgb[k + 2])
    };
    let is_ink = |c: (u8, u8, u8)| -> bool {
        let d = (c.0 as i32 - bg.0 as i32).abs()
            + (c.1 as i32 - bg.1 as i32).abs()
            + (c.2 as i32 - bg.2 as i32).abs();
        d > 18
    };
    let cells_w = px_w / 2;
    let cells_h = px_h / 4;
    let mut out = Vec::with_capacity(cells_h);
    for cy in 0..cells_h {
        let mut spans = Vec::with_capacity(cells_w);
        for cx in 0..cells_w {
            let mut mask = 0u32;
            let mut sum = (0u32, 0u32, 0u32);
            let mut n = 0u32;
            for dy in 0..4 {
                for dx in 0..2 {
                    let c = px(cx * 2 + dx, cy * 4 + dy);
                    if is_ink(c) {
                        // Braille bit order: dots 1,2,3,7 down the left
                        // column then 4,5,6,8 down the right.
                        let bit = match (dx, dy) {
                            (0, 0) => 0,
                            (0, 1) => 1,
                            (0, 2) => 2,
                            (0, 3) => 6,
                            (1, 0) => 3,
                            (1, 1) => 4,
                            (1, 2) => 5,
                            _ => 7,
                        };
                        mask |= 1 << bit;
                        sum.0 += c.0 as u32;
                        sum.1 += c.1 as u32;
                        sum.2 += c.2 as u32;
                        n += 1;
                    }
                }
            }
            if n == 0 {
                spans.push(Span::styled(" ", Style::new().bg(bg_color)));
            } else {
                let avg = |s: u32| s.checked_div(n).unwrap_or(0) as u8;
                let fg = Color::Rgb(avg(sum.0), avg(sum.1), avg(sum.2));
                let ch = char::from_u32(0x2800 + mask).unwrap_or(' ');
                spans.push(Span::styled(ch.to_string(), Style::new().fg(fg).bg(bg_color)));
            }
        }
        out.push(Line::from(spans));
    }
    out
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
///
/// This is a NEW wordmark, not the old one: a heavy rounded monoline
/// with wide tracking — a long-barred t over a curled foot, a round dot
/// on the i, an n built from one continuous arch, and a single-storey g
/// whose bowl sits high and whose tail curls back under it. Stroke and
/// spacing are deliberately heavier than the old mark so it reads at
/// six rows of braille as well as at full pixel size.
fn wordmark_sdf(p: (f32, f32)) -> f32 {
    // Thin, even strokes: the face is shown huge (18 rows), so weight
    // comes from size, not thickness — a fat g reads as a blob.
    let stroke = 0.10;
    // t: stem, long bar, small foot.
    let t = capsule(p, (0.20, 0.02), (0.20, 1.34), stroke)
        .min(capsule(p, (-0.14, 1.02), (0.58, 1.02), stroke))
        .min(capsule(p, (0.20, 0.04), (0.40, 0.14), stroke * 0.9));

    // i: stem and a round dot.
    let ix = 1.00;
    let i = capsule(p, (ix, 0.0), (ix, 1.0), stroke)
        .min(circle(p, (ix, 1.34), stroke * 1.3));

    // n: two stems with one continuous shoulder.
    let nx = 1.58;
    let n = capsule(p, (nx, 0.0), (nx, 1.0), stroke)
        .min(arc(p, (nx + 0.40, 0.60), 0.40 + stroke, 0.40 - stroke, 0.60))
        .min(capsule(p, (nx + 0.80, 0.0), (nx + 0.80, 0.60), stroke));

    // g: open single-storey bowl (a real counter, not a blob), a right
    // stem and a tail that curls left under the bowl.
    let gx = 2.86;
    let g = (circle(p, (gx + 0.40, 0.52), 0.40).abs() - stroke)
        .min(capsule(p, (gx + 0.80, 0.92), (gx + 0.80, -0.28), stroke))
        .min(capsule(p, (gx + 0.80, -0.28), (gx + 0.44, -0.38), stroke))
        .min(capsule(p, (gx + 0.44, -0.38), (gx + 0.28, -0.22), stroke * 0.9));

    t.min(i).min(n).min(g)
}

const WORDMARK_W: f32 = 3.98;
const WORDMARK_H: f32 = 1.84; // ascender top (1.44) + descender bottom (0.40)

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
                let (r, g, b) = on_page(mix(SKY, LAVENDER, t));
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
                let (r, g, b) = on_page(mix(STEEL, SKY, tint));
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
        let lines = wordmark_lines(40, 32);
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
        let lines = disc_lines(44, 88);
        // Soft edges fade into the background by design; the body still
        // spans the middle band of the disc.
        assert!(
            inked_rows(&lines) >= 12,
            "the disc covers most rows: {}",
            inked_rows(&lines)
        );
        // The centre cell is the punched hole: its glyph is blank.
        let mid = &lines[lines.len() / 2];
        let cell = &mid.spans[mid.spans.len() / 2];
        assert!(
            cell.content.trim().is_empty(),
            "centre cell is the hole, got {:?}",
            cell.content
        );
    }

    #[test]
    fn each_cell_carries_eight_square_dots() {
        // 44×48 dots → 22×12 cells: eight square dots per cell, four
        // times the detail of a half-block and twice a quadrant.
        let lines = wordmark_lines(44, 48);
        assert_eq!(lines.len(), 12);
        assert_eq!(lines[0].spans.len(), 22);
        // Dots, not bars: an edge cell is a partial braille glyph.
        let partial = lines
            .iter()
            .flat_map(|l| l.spans.iter())
            .any(|s| {
                s.content
                    .chars()
                    .next()
                    .is_some_and(|c| ('\u{2801}'..='\u{28FF}').contains(&c))
            });
        assert!(partial, "curved edges must land on braille dots");
    }
}

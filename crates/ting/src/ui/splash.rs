//! The landing screen, rebuilt from scratch.
//!
//! One composition, top to bottom: an info strip, a centred art stack
//! (disc · ready line · wordmark · tagline), the two menu pills and a
//! progress row. The art is a fixed design measured in cells at the
//! reference cell of 10x20 — a 14x7 disc (140x140 device pixels) and a
//! 24x6 wordmark — and it only ever scales down PROPORTIONALLY, from a
//! single factor, so the disc stays a circle and the letters keep their
//! shape on any window.

use crate::app::App;
use crate::ui::{ACCENT, BG, DIM};
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Block, Paragraph};
use ratatui::Frame;

/// Design widths, in cells, of the landing art.
const DISC_COLS: u16 = 14;
const DISC_ROWS: u16 = 7;
/// The wordmark is plain text now; the constant only feeds the legacy
/// accessor used by layout tests.
const MARK_ROWS: u16 = 6;

/// Header rows (now playing / artist / type) and menu rows (pills, air,
/// progress) the art never intrudes on.
const HEADER_ROWS: u16 = 3;
const MENU_ROWS: u16 = 3;

pub fn draw(f: &mut Frame, app: &mut App) {
    let area = f.area();
    app.gfx.disc = None;
    app.gfx.logo = None;

    let header = Rect::new(area.x, area.y, area.width, HEADER_ROWS.min(area.height));
    draw_info(f, app, header);

    let menu_h = MENU_ROWS.min(area.height.saturating_sub(header.height));
    let menu = Rect::new(
        area.x,
        area.bottom().saturating_sub(menu_h),
        area.width,
        menu_h,
    );
    let body = Rect::new(
        area.x,
        area.y + header.height,
        area.width,
        menu.y.saturating_sub(area.y + header.height),
    );

    draw_art_stack(f, app, body);
    draw_menu(f, app, menu);
}

// ---------------------------------------------------------------- header

fn draw_info(f: &mut Frame, app: &App, area: Rect) {
    if area.height == 0 {
        return;
    }
    let width = area.width.saturating_sub(2) as usize;
    let status = app.audio_status.borrow().clone();
    let missing = app
        .settings
        .music_dirs
        .iter()
        .find(|p| !p.as_os_str().is_empty() && !p.is_dir());

    let (label, value) = if let Some(path) = missing {
        ("folder", path.to_string_lossy().to_string())
    } else if let Some(track) = &status.now_playing {
        ("now playing", track.title.clone())
    } else if let Some(track) = app.library.read().tracks.first() {
        ("next up", track.title.clone())
    } else {
        ("library", "point ting at your music with o".to_string())
    };
    let detail = if missing.is_some() {
        "press o to add or change the music folder".to_string()
    } else if let Some(track) = &status.now_playing {
        track.artist.clone()
    } else {
        let n = app.library.read().tracks.len();
        format!("{n} {} ready", if n == 1 { "track" } else { "tracks" })
    };

    let lines = vec![
        row(label, &value, width, ACCENT()),
        row("artist", &detail, width, DIM()),
        row(
            "type",
            if status.now_playing.is_some() {
                "playing"
            } else {
                "library"
            },
            width,
            DIM(),
        ),
    ];
    f.render_widget(
        Paragraph::new(lines).style(Style::new().bg(BG())),
        Rect::new(area.x + 1, area.y, area.width.saturating_sub(2), area.height),
    );
}

fn row(label: &str, value: &str, width: usize, ink: ratatui::style::Color) -> ratatui::text::Line<'static> {
    use ratatui::text::{Line, Span};
    let label_w = 13;
    Line::from(vec![
        Span::styled(format!("{label:<label_w$}"), Style::new().fg(DIM())),
        Span::styled(
            clip(value, width.saturating_sub(label_w)),
            Style::new().fg(ink),
        ),
    ])
}

// ------------------------------------------------------------------ art

/// The whole art stack: return the y just past it, or the plain word's
/// row on frames too small for pixels.
fn draw_art_stack(f: &mut Frame, app: &mut App, body: Rect) -> u16 {
    let frame_w = f.area().width;

    // The tour box owns the top of the body while it is open.
    let top = app
        .tour_step
        .map(|step| {
            let r = crate::ui::tour_rect(f.area(), step);
            (r.bottom() + 1).max(body.y)
        })
        .unwrap_or(body.y);
    let usable_h = body.bottom().saturating_sub(top);
    let centre_x = f.area().width / 2;

    let ready = app.audio_status.borrow().now_playing.is_none()
        && !app.library.read().tracks.is_empty();

    // The banner takes the width it can get: about 6.2:1.72 in letter
    // space, doubled vertically for the 1:2 cell. It shrinks to whatever
    // the body can actually hold — disc, gaps and tagline first.
    let max_w = body.width.saturating_sub(4) as f32;
    let want_rows = (max_w / (2.0 * FACE_W / FACE_H)).round() as u16;
    let fixed = 1 + u16::from(ready) + 1 + 1 + 1; // gaps + tagline + air
    let banner_avail = usable_h.saturating_sub(DISC_ROWS + fixed + 1);
    let word_rows = want_rows
        .min(banner_avail)
        .clamp(4, WORD_DOT_MAX_ROWS);
    let word_cols = ((word_rows as f32 * 2.0 * FACE_W / FACE_H).round() as u16)
        .min(body.width.saturating_sub(2));
    // Design stack, in rows: disc · air · ready? · air · name · air ·
    // tagline.
    let design_h = DISC_ROWS + 1 + u16::from(ready) + 1 + word_rows + 1 + 1;

    if frame_w < 40 || usable_h < 12 {
        // Too small for a composition: one centred word above the menu.
        let y = (top + usable_h.saturating_sub(1) / 2).min(body.bottom().saturating_sub(1));
        f.render_widget(
            Paragraph::new("ting")
                .style(Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD))
                .alignment(Alignment::Center),
            Rect::new(body.x, y, body.width, 1),
        );
        return y + 1;
    }

    // One scale factor for both images: 1.0 is the full design.
    let scale = if usable_h >= design_h {
        1.0
    } else {
        usable_h as f32 / design_h as f32
    };
    let disc_rows = ((DISC_ROWS as f32 * scale).round() as u16).clamp(4, DISC_ROWS);
    let disc_cols = (disc_rows * 2).min(DISC_COLS).min(body.width);

    let stack_h = disc_rows + 1 + u16::from(ready) + 1 + word_rows + 1 + 1;
    if stack_h > usable_h {
        // Still too tall after scaling: the plain word owns the screen.
        let y = (top + usable_h.saturating_sub(1) / 2).min(body.bottom().saturating_sub(1));
        f.render_widget(
            Paragraph::new("ting")
                .style(Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD))
                .alignment(Alignment::Center),
            Rect::new(body.x, y, body.width, 1),
        );
        return y + 1;
    }
    let mut y = top + usable_h.saturating_sub(stack_h) / 2;

    // Disc.
    let disc = Rect::new(
        centre_x.saturating_sub(disc_cols / 2),
        y,
        disc_cols,
        disc_rows,
    );
    paint_art(f, app, disc, true);
    y += disc_rows + 1;

    // Ready line.
    if ready {
        let n = app.library.read().tracks.len();
        text(
            f,
            Rect::new(body.x, y, body.width, 1),
            &format!("{n} {} ready · ENTER or P", if n == 1 { "track" } else { "tracks" }),
            DIM(),
        );
        y += 2;
    }

    // The name is a big dithered ASCII mark: block letters filled with
    // an ordered-dither ramp, so the type itself carries a gradient.
    let art = wordmark_dots(word_cols, word_rows);
    let word = Rect::new(body.x, y, body.width, word_rows);
    f.render_widget(
        Paragraph::new(
            art.into_iter()
                .map(ratatui::text::Line::from)
                .collect::<Vec<_>>(),
        )
        .style(Style::new().fg(ACCENT()))
        .alignment(Alignment::Center),
        word,
    );
    y += word_rows + 1;

    // Tagline.
    let caption = "Some \"ting\" to listen to music.";
    text(
        f,
        Rect::new(body.x, y, body.width, 1),
        caption,
        DIM(),
    );
    y + 2
}

/// Draw one art rect: real pixels when the terminal speaks them, braille
/// glyphs otherwise. Both derive from the same RGB raster.
fn paint_art(f: &mut Frame, app: &mut App, rect: Rect, disc: bool) {
    f.render_widget(Block::new().style(Style::new().bg(BG())), rect);
    if crate::ui::gfx::graphics_active() {
        if disc {
            app.gfx.disc = Some(rect);
        } else {
            app.gfx.logo = Some(rect);
        }
        return;
    }
    let (w, h) = (rect.width as usize * 2, rect.height as usize * 4);
    let lines = if disc {
        crate::ui::brand::disc_lines(w, h)
    } else {
        crate::ui::brand::wordmark_lines(w, h)
    };
    f.render_widget(
        Paragraph::new(lines).style(Style::new().bg(BG())),
        rect,
    );
}

fn text(f: &mut Frame, rect: Rect, value: &str, ink: ratatui::style::Color) {
    f.render_widget(
        Paragraph::new(value)
            .style(Style::new().fg(ink).bg(BG()))
            .alignment(Alignment::Center),
        rect,
    );
}

// ----------------------------------------------------------------- menu

fn draw_menu(f: &mut Frame, app: &mut App, area: Rect) {
    if area.height >= 1 {
        let pills = crate::ui::motif::pills(app.pill_index);
        let w = pills.width() as u16;
        f.render_widget(
            pills,
            Rect::new(
                area.x + area.width.saturating_sub(w) / 2,
                area.y,
                w.min(area.width),
                1,
            ),
        );
    }
    if area.height >= 3 {
        draw_progress(
            f,
            app,
            Rect::new(area.x + 1, area.y + 2, area.width.saturating_sub(2), 1),
        );
    }
}

/// A thin progress row: elapsed · a brick bar · total, or the library's
/// readiness when nothing is loaded.
fn draw_progress(f: &mut Frame, app: &App, area: Rect) {
    use ratatui::text::{Line, Span};
    if area.width < 20 {
        return;
    }
    let status = app.audio_status.borrow().clone();
    let (elapsed, total, frac) = match &status.now_playing {
        Some(_) if status.total_secs > 0.0 => (
            mmss(status.elapsed_secs),
            mmss(status.total_secs),
            (status.elapsed_secs / status.total_secs).clamp(0.0, 1.0),
        ),
        _ => {
            let n = app.library.read().tracks.len();
            (
                "0:00".to_string(),
                format!("{n}"),
                0.0,
            )
        }
    };
    let bar_w = area.width.saturating_sub(18) as usize;
    let filled = (frac * bar_w as f64).round() as usize;
    let bar: String = std::iter::repeat_n('█', filled)
        .chain(std::iter::repeat_n('─', bar_w.saturating_sub(filled)))
        .collect();
    let line = Line::from(vec![
        Span::styled(format!(" {elapsed} "), Style::new().fg(DIM())),
        Span::styled(
            bar,
            Style::new().fg(if filled > 0 { ACCENT() } else { DIM() }),
        ),
        Span::styled(format!(" {total} "), Style::new().fg(DIM())),
    ]);
    f.render_widget(
        Paragraph::new(line).style(Style::new().bg(BG())),
        area,
    );
}

/// Rows of the dotted name at its tallest.
const WORD_DOT_MAX_ROWS: u16 = 14;

/// 8x8 Bayer matrix for the dot dither.
const BAYER8: [[u8; 8]; 8] = [
    [0, 32, 8, 40, 2, 34, 10, 42],
    [48, 16, 56, 24, 50, 18, 58, 26],
    [12, 44, 4, 36, 14, 46, 6, 38],
    [60, 28, 52, 20, 62, 30, 54, 22],
    [3, 35, 11, 43, 1, 33, 9, 41],
    [51, 19, 59, 27, 49, 17, 57, 25],
    [15, 47, 7, 39, 13, 45, 5, 37],
    [63, 31, 55, 23, 61, 29, 53, 21],
];

/// A wide, heavy techno face — expanded letterforms, thick monoline
/// strokes, a slight forward lean — sampled straight onto the character
/// grid and dithered into DOTS: no ASCII art, just halftone.
///
/// Letter space: x-height 1.0, ascender 1.32, descender -0.40; the face
/// is 5.6 units wide, so it fills a wide terminal without towering.
const FACE_W: f32 = 6.20;
const FACE_H: f32 = 1.72;

fn sdf_capsule(p: (f32, f32), a: (f32, f32), b: (f32, f32), r: f32) -> f32 {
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

fn sdf_circle(p: (f32, f32), c: (f32, f32), r: f32) -> f32 {
    let (dx, dy) = (p.0 - c.0, p.1 - c.1);
    (dx * dx + dy * dy).sqrt() - r
}

/// An arc band (the n's shoulder, the g's bowl), cut below `y_min`.
fn sdf_arc(p: (f32, f32), c: (f32, f32), r: f32, stroke: f32, y_min: f32) -> f32 {
    let d = sdf_circle(p, c, r).abs() - stroke * 0.5;
    if p.1 < y_min {
        d.max(y_min - p.1)
    } else {
        d
    }
}

/// Coverage of the word at one point of letter space. Wide slots, thin
/// but firm strokes: the letters must stay separated once dotted.
fn face_sdf(p: (f32, f32)) -> f32 {
    let s = 0.16;
    // t — stem, long bar, short foot.
    let t = sdf_capsule(p, (0.42, 0.02), (0.42, 1.30), s)
        .min(sdf_capsule(p, (0.02, 1.02), (0.86, 1.02), s * 0.95))
        .min(sdf_capsule(p, (0.42, 0.04), (0.72, 0.16), s * 0.9));
    // i — stem and dot.
    let ix = 1.58;
    let i = sdf_capsule(p, (ix, 0.0), (ix, 1.0), s)
        .min(sdf_circle(p, (ix, 1.32), s * 1.1));
    // n — two stems, one continuous shoulder.
    let nx = 2.42;
    let n = sdf_capsule(p, (nx, 0.0), (nx, 1.0), s)
        .min(sdf_capsule(p, (nx + 1.02, 0.0), (nx + 1.02, 0.52), s))
        .min(sdf_arc(p, (nx + 0.51, 0.52), 0.51, s * 2.0, 0.52));
    // g — wide bowl, stem, curled tail; the counter stays open.
    let gx = 4.28;
    let g = sdf_circle(p, (gx + 0.54, 0.48), 0.54)
        .abs()
        .min(sdf_capsule(p, (gx + 1.08, 0.86), (gx + 1.08, -0.26), s))
        .min(sdf_capsule(p, (gx + 1.08, -0.26), (gx + 0.58, -0.38), s * 0.95))
        .min(sdf_capsule(p, (gx + 0.58, -0.38), (gx + 0.38, -0.18), s * 0.9))
        .min(sdf_arc(p, (gx + 0.54, 0.22), 0.54, s * 1.2, 0.22));
    t.min(i).min(n).min(g)
}

/// The word as dots: the face sampled onto the character grid with a
/// 2x2 supersample, then ordered-dithered — a cell lights up when its
/// coverage beats the Bayer threshold, so edges soften into a halftone.
fn wordmark_dots(cols: u16, rows: u16) -> Vec<String> {
    let cols = cols.max(8) as usize;
    let rows = rows.max(4) as usize;
    let scale = (cols as f32 / FACE_W).min((rows * 2) as f32 / FACE_H);
    let used_w = FACE_W * scale;
    let used_h = FACE_H * scale;
    let ox = (cols as f32 - used_w) * 0.5;
    let oy = (rows as f32 * 2.0 - used_h) * 0.5;
    // Letter-space top = ascender.
    const ASC: f32 = 1.34;
    let mut out = Vec::with_capacity(rows);
    for y in 0..rows {
        let mut line = String::with_capacity(cols);
        for x in 0..cols {
            let mut hits = 0u32;
            for sy in 0..2 {
                for sx in 0..2 {
                    let fx = x as f32 + (sx as f32 + 0.5) / 2.0;
                    let fy = y as f32 * 2.0 + (sy as f32 + 0.5);
                    let lx = (fx - ox) / scale;
                    let ly = ASC - (fy - oy) / scale;
                    // Cyberpunk lean: shear the sample, not the canvas.
                    let lx = lx + 0.14 * ly;
                    if face_sdf((lx, ly)) <= 0.0 {
                        hits += 1;
                    }
                }
            }
            let coverage = hits as f32 / 4.0;
            let threshold = BAYER8[y % 8][x % 8] as f32 / 64.0;
            line.push(if coverage > threshold { '•' } else { ' ' });
        }
        out.push(line.trim_end().to_string());
    }
    out
}

fn mmss(secs: f64) -> String {
    let s = secs.max(0.0) as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

// ------------------------------------------------------------ public API

/// Width of the branding group for a frame. Kept for the layout tests.
pub fn branding_width(area: Rect) -> u16 {
    if area.width >= 160 && area.height >= 40 {
        44
    } else if area.width < 110 {
        30
    } else {
        36
    }
}

/// The group rectangle centred on the frame.
pub fn branding_rect(area: Rect) -> Rect {
    let w = area.width.min(branding_width(area));
    Rect::new(
        area.x + (area.width.saturating_sub(w)) / 2,
        area.y,
        w,
        area.height,
    )
}

/// The wordmark's height in rows at a given frame: the design 6 rows,
/// four when the screen cannot hold it.
pub fn wordmark_cell_rows(width: u16, height: u16) -> u16 {
    if width < 40 || height < 20 {
        4
    } else {
        MARK_ROWS
    }
}

pub fn wordmark_gradient() -> [ratatui::style::Color; 2] {
    crate::ui::brand::wordmark_gradient()
}

fn clip(s: &str, max: usize) -> String {
    if max == 0 {
        return String::new();
    }
    if s.chars().count() <= max {
        return s.to_string();
    }
    let t: String = s.chars().take(max.saturating_sub(1)).collect();
    format!("{}…", t.trim_end())
}

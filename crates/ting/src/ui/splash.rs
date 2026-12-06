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

    let word_rows = WORD_ART_ROWS;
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
    let art = wordmark_ascii();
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

/// The name is a 7-row ASCII banner: chunky letters, solid strokes, and
/// a three-level dither ("*" → "#" → "@") that shades the word from
/// light on the left to heavy on the right without breaking the strokes.
const WORD_ART_ROWS: u16 = 7;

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

fn wordmark_ascii() -> Vec<String> {
    // 7x7 glyphs, '#' = ink.
    const T: [&str; 7] = [
        "...#...",
        "...#...",
        ".#####.",
        "...#...",
        "...#...",
        "...#...",
        "...##..",
    ];
    const I: [&str; 7] = [
        "..##...",
        ".......",
        "..##...",
        "...#...",
        "...#...",
        "...#...",
        "..###..",
    ];
    const N: [&str; 7] = [
        ".......",
        "##.###.",
        "#..#..#",
        "#..#..#",
        "#..#..#",
        "#..#..#",
        "#..#..#",
    ];
    const G: [&str; 7] = [
        ".......",
        ".####..",
        "#....#.",
        "#....#.",
        ".####..",
        ".....#.",
        ".####..",
    ];
    // Dense ramp only: every ink cell stays solid, the dither moves
    // between these three weights.
    const RAMP: [char; 3] = ['*', '#', '@'];
    let glyphs = [T, I, N, G];
    // A cell is twice as tall as wide, so each font pixel is written as
    // two characters: square letters, strokes two cells thick.
    let px = 2usize;
    let glyph_w = 7 * px;
    let gap = px;
    let width = glyphs.len() * glyph_w + (glyphs.len() - 1) * gap;
    let rows_n = WORD_ART_ROWS as usize;
    let mut rows = vec![vec![' '; width]; rows_n];
    for (gi, glyph) in glyphs.iter().enumerate() {
        let x0 = gi * (glyph_w + gap);
        for (y, line) in glyph.iter().enumerate() {
            for (x, c) in line.chars().enumerate() {
                if c != '#' {
                    continue;
                }
                let col0 = x0 + x * px;
                for dx in 0..px {
                    let col = col0 + dx;
                    let t = col as f32 / width.max(1) as f32;
                    let lv = t * 1.25; // spread the three weights across the word
                    let base = (lv.floor() as usize).min(2);
                    let frac = lv - lv.floor();
                    let threshold = BAYER8[y % 8][col % 8] as f32 / 64.0;
                    let idx = if frac > threshold {
                        (base + 1).min(2)
                    } else {
                        base
                    };
                    rows[y][col] = RAMP[idx];
                }
            }
        }
    }
    rows.into_iter()
        .map(|r| r.into_iter().collect::<String>().trim_end().to_string())
        .collect()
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

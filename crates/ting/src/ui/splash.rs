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
    let dirs = if app.settings.session_dirs.is_empty() {
        &app.settings.music_dirs
    } else {
        &app.settings.session_dirs
    };
    let missing = dirs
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
    let n = app.library.read().tracks.len();
    let mut lines = vec![row(label, &value, width, ACCENT())];
    if missing.is_some() {
        let text = "not found — press o to add or change the music folder";
        lines.push(row("", text, width, DIM()));
    } else if let Some(track) = &status.now_playing {
        lines.push(row("artist", &track.artist, width, DIM()));
        lines.push(row("album", &track.album, width, DIM()));
    } else if n > 0 {
        let count = format!("{n} {} ready", if n == 1 { "track" } else { "tracks" });
        lines.push(row("library", &count, width, DIM()));
    }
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
            crate::ui::look::fit(value, width.saturating_sub(label_w)),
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
    // Dots, not ASCII art: the word is rendered as braille dot-matrix
    // from a vector face — 2x4 dots per cell, so it scales huge without
    // breaking up, and the existing sky-to-lavender wash shades it.
    let art = crate::ui::brand::wordmark_lines(
        word_cols as usize * 2,
        word_rows as usize * 4,
    );
    f.render_widget(
        Paragraph::new(art).style(Style::new().bg(BG())),
        Rect::new(centre_x.saturating_sub(word_cols / 2), y, word_cols, word_rows),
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
        let x = area.x + area.width.saturating_sub(w) / 2;
        let mut at = x;
        for (i, name) in [" PLAYER ", " SETTINGS "].iter().enumerate() {
            let w = name.len() as u16;
            app.fx.hit(Rect::new(at, area.y, w, 1), crate::ui::fx::Hit::HomePill(i));
            at += w + 2;
        }
        f.render_widget(pills, Rect::new(x, area.y, w.min(area.width), 1));
    }
    if area.height >= 3 {
        draw_progress(
            f,
            app,
            Rect::new(area.x + 1, area.y + 2, area.width.saturating_sub(2), 1),
        );
    }
}

/// The player's own progress line, elapsed and total on either side.
fn draw_progress(f: &mut Frame, app: &mut App, area: Rect) {
    let status = app.audio_status.borrow().clone();
    if area.width < 20 {
        return;
    }
    let p = crate::ui::look::Palette::now();
    let known = status.now_playing.is_some() && status.total_secs > 0.0;
    let time = |v: f64| ting_core::format_mmss(if known { v } else { 0.0 });
    let (at, total) = (time(status.elapsed_secs), time(status.total_secs));
    let id = status.now_playing.as_ref().map(|t| t.id.as_str());
    let pct = app.fx.seek_position(id, status.elapsed_secs, status.total_secs);
    let buf = f.buffer_mut();
    let x = crate::ui::look::put(buf, area.x + 1, area.y, 8, &at, p.quiet()) + 1;
    let end = area.right() - 2 - total.len() as u16;
    let bar = Rect::new(x, area.y, end.saturating_sub(x), 1);
    crate::ui::player::progress(buf, app, &status, bar, pct as f32, &p);
    crate::ui::look::put(buf, end + 1, area.y, 8, &total, p.quiet());
    if known {
        app.wave_rect = Some(bar);
        app.fx.hit(bar, crate::ui::fx::Hit::Seek);
    }
}

/// Rows the dotted banner may grow to.
const WORD_DOT_MAX_ROWS: u16 = 18;
/// Aspect of the vector face the dots are sampled from (wide grotesk).
const FACE_W: f32 = 4.05;
const FACE_H: f32 = 1.74;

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

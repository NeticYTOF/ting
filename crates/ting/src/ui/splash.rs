//! Splash / home screen (layout A): branding right, info left,
//! menu pills bottom-left, braille waveform progress across the bottom.
use crate::ui::{ACCENT, BG, DIM};

use crate::app::App;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

pub fn draw(f: &mut ratatui::Frame, app: &mut App) {
    let area = f.area();
    let rows = Layout::vertical([
        Constraint::Length(
            if app
                .scan_warnings
                .iter()
                .any(|w| w.contains("couldn't open"))
            {
                5
            } else {
                4
            },
        ), // top info
        Constraint::Min(8),    // branding
        Constraint::Length(6), // menu + progress
    ])
    .split(area);

    draw_info(f, app, rows[0]);
    let block_bottom = draw_branding(f, app, rows[1]);
    // The nav pills ride one air row under the block itself (G1): no
    // dead band between the tagline and the chips at any size, and the
    // air row keeps the tagline off the tab strip at small sizes.
    let menu_y = (block_bottom + 2).min(area.bottom().saturating_sub(6));
    let menu_area = Rect::new(rows[2].x, menu_y, rows[2].width, 6);
    draw_menu_and_progress(f, app, menu_area);
}

fn draw_info(f: &mut ratatui::Frame, app: &App, area: Rect) {
    let status = app.audio_status.borrow().clone();
    let lib = app.library.read();
    let missing = app
        .settings
        .music_dirs
        .iter()
        .find(|p| !p.as_os_str().is_empty() && !p.is_dir());
    let lines = if let Some(path) = missing {
        let shown = path.to_string_lossy();
        let max = area.width.saturating_sub(2) as usize;
        let clipped: String = if shown.chars().count() <= max {
            shown.to_string()
        } else {
            shown
                .chars()
                .take(max.saturating_sub(1))
                .collect::<String>()
                .trim_end()
                .to_string()
                + "…"
        };
        vec![
            Line::from(Span::styled(
                "folder not found",
                Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(clipped, Style::new().fg(Color::Gray))),
            Line::from(Span::styled(
                "press o to add or change the music folder",
                Style::new().fg(DIM()),
            )),
        ]
    } else {
        match &status.now_playing {
            Some(t) => vec![
                Line::from(vec![
                    Span::styled("now playing  ", Style::new().fg(DIM())),
                    Span::styled(
                        &t.title,
                        Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
                    ),
                ]),
                Line::from(vec![
                    Span::styled("artist       ", Style::new().fg(DIM())),
                    Span::raw(&t.artist),
                ]),
                Line::from(vec![
                    Span::styled("type         ", Style::new().fg(DIM())),
                    Span::raw("local track"),
                ]),
            ],
            None if !lib.tracks.is_empty() => vec![Line::from("")],
            None => vec![
                Line::from(""),
                Line::from(Span::styled(
                    "welcome to ting",
                    Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    "1. press F and paste a music link, or",
                    Style::new().fg(Color::Gray),
                )),
                Line::from(Span::styled(
                    "2. press o to point ting at your music folders",
                    Style::new().fg(Color::Gray),
                )),
                Line::from(Span::styled(
                    "everything else works from there · press ? any time",
                    Style::new().fg(DIM()),
                )),
            ],
        }
    };
    drop(lib);
    let area = Rect::new(
        area.x + 1,
        area.y,
        area.width.saturating_sub(1),
        area.height,
    );
    if missing.is_some() {
        f.render_widget(Paragraph::new(lines).style(Style::new().bg(BG())), area);
        return;
    }
    let lines = if app.scan_warnings.is_empty() {
        lines
    } else {
        let mut l = lines;
        l.push(Line::from(""));
        for w in &app.scan_warnings {
            l.push(Line::from(Span::styled(
                format!(" {w} "),
                Style::new().fg(ACCENT()),
            )));
        }
        l.push(Line::from(Span::styled(
            " · these are gentle nudges, not errors · music that's there still plays",
            Style::new().fg(DIM()),
        )));
        l
    };
    f.render_widget(Paragraph::new(lines).style(Style::new().bg(BG())), area);
}

/// Width of the centred branding group (disc, wordmark and tagline).
pub const GROUP_W: u16 = 36;

/// Group width follows the terminal: small screens keep a tight 30-column
/// group, the 140-column reference keeps 36, wide screens get 44.
pub fn branding_width(area: Rect) -> u16 {
    if area.width >= 160 && area.height >= 40 {
        44
    } else if area.width < 110 {
        30
    } else {
        GROUP_W
    }
}

/// The group rectangle centred on the actual frame area, not a fixed
/// terminal width or a half-screen split.
pub fn branding_rect(area: Rect) -> Rect {
    let w = area.width.min(branding_width(area));
    Rect::new(
        area.x + (area.width.saturating_sub(w)) / 2,
        area.y,
        w,
        area.height,
    )
}

/// Wordmark height in cell rows for a frame: tall frames get the roomy
/// pixel cut, short ones keep the compact cut.
pub fn wordmark_cell_rows(width: u16, height: u16) -> u16 {
    // The mark is set by width — about 34 cells — and its height follows
    // the letterforms (a 2×4 dot cell makes the wordmark 4.25:1).
    let cols = width.clamp(8, 24);
    let rows = ((cols as f32 / 4.25).round() as u16).clamp(4, 8);
    let by_height = if height < 28 { height / 4 } else { height / 3 };
    rows.clamp(4, by_height.max(4))
}

pub fn wordmark_gradient() -> [ratatui::style::Color; 2] {
    crate::ui::brand::wordmark_gradient()
}

fn draw_branding(f: &mut ratatui::Frame, app: &mut App, area: Rect) -> u16 {
    // Fresh slate each frame: the graphics path re-records what it owns.
    app.gfx.disc = None;
    app.gfx.logo = None;
    let right = branding_rect(area);
    // A sliver of a screen still gets the word: the plain line below
    // needs one row, so only a zero-height band is truly unusable.
    if right.height == 0 || right.width < 8 {
        return area.y;
    }
    let (frame_w, frame_h) = (f.area().width, f.area().height);
    let _ = frame_w;
    // Very short frames (the layout clamps Min rows, so `right` can
    // report a band taller than the screen) keep the plain wordmark:
    // pixel art there would collide with the pills.
    if area.width < 30 || right.height < 8 || f.area().height < 24 {
        // Top of the band, not its middle: the progress row is pinned to
        // the frame's last rows and would overwrite a centred word on a
        // short screen.
        let plain = Rect {
            x: right.x,
            y: right.y.min(area.bottom().saturating_sub(6)),
            width: right.width,
            height: 1,
        };
        f.render_widget(
            Paragraph::new("ting")
                .style(Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD))
                .alignment(ratatui::layout::Alignment::Center),
            plain,
        );
        return plain.y + 1;
    }

    // Small terminals drop the disc; roomy ones show a centred, sampled
    // disc. With the tour open on a short screen the box owns the top,
    // so the disc steps aside instead of fighting it for rows.
    let roomy = area.width >= 40
        && right.height >= 12
        && !(app.tour_step.is_some() && f.area().height < 36);
    let gap = if roomy { 1 } else { 0 };
    // At 100x30 the caption used to touch both the wordmark and the tab
    // strip. Reserve one row on each side when vertical space is tight.
    // The wordmark keeps one blank row below it at every size: the
    // tagline is air-separated, never glued or double-spaced.
    // Two air rows below the wordmark on tall frames balance the two
    // above it (the disc's own gap plus centring); tight small screens
    // keep their reserved pair.
    // One air row above the tagline: close enough to read as one block,
    // never glued to the wordmark.
    let caption_gap: u16 = 1;
    let caption_h = 1 + caption_gap;
    let bottom_gap = 1u16;
    let ready_gap = 1u16;
    let ready =
        app.audio_status.borrow().now_playing.is_none() && !app.library.read().tracks.is_empty();
    let ready_h = if ready { 1u16 + ready_gap } else { 0 };
    let tour_gap = app
        .tour_step
        .map(|step| crate::ui::tour_rect(f.area(), step).bottom() + 1)
        .unwrap_or(right.y);
    let art_top = right.y.max(tour_gap);
    let art_h = right.bottom().saturating_sub(art_top);
    // The disc takes whatever air the block leaves, capped so the disc
    // keeps its proportions rather than stretching into a balloon.
    // Both images hang on the frame's centre axis — the same one the
    // tagline and menu use. Sized to sit in scale with the text: a disc
    // about 14 cells across (7 rows of a 1:2 cell) and a wordmark about
    // 24 cells wide.
    // Landing art is a fixed composition — a 14-cell disc (7 rows of a
    // 1:2 cell, 140x140 device pixels on a 10x20 cell) and a 24-cell
    // wordmark — and it may only shrink PROPORTIONALLY when the window
    // is short. Width and height never scale apart, so the disc stays a
    // circle and the letters keep their shape at every size.
    let frame_cx = f.area().width / 2;
    let base_disc_rows = 7u16;
    let base_logo_cols = right.width.min(24);
    let base_title_rows =
        ((base_logo_cols as f32 / 4.25).round() as u16).clamp(4, 8);
    let fixed = gap + caption_h + ready_h + bottom_gap;
    let budget = art_h.saturating_sub(fixed);
    let want = base_disc_rows + base_title_rows;
    let scale = if want == 0 {
        1.0
    } else {
        (budget as f32 / want as f32).min(1.0)
    };
    let disc_rows = if roomy {
        ((base_disc_rows as f32 * scale).round() as u16).clamp(4, base_disc_rows)
    } else {
        0
    };
    let disc_cols = if disc_rows == 0 {
        0
    } else {
        (disc_rows * 2).min(right.width)
    };
    let title_rows = ((base_title_rows as f32 * scale).round() as u16)
        .clamp(4, base_title_rows)
        .min(if roomy { base_title_rows } else { frame_h / 6 });
    let logo_cols = ((title_rows as f32 * 4.25).round() as u16)
        .min(base_logo_cols)
        .max(10)
        .min(right.width);
    let total_h = disc_rows + gap + title_rows + caption_h + ready_h + bottom_gap;
    let start_y = art_top + art_h.saturating_sub(total_h) / 2;
    if disc_rows > 0 {
        let disc_block = Rect {
            x: frame_cx.saturating_sub(disc_cols / 2),
            y: start_y,
            width: disc_cols,
            height: disc_rows,
        };
        // The page colour is painted under the art in every case, so a
        // transparent-background sixel shows the same colour as the rest
        // of the screen.
        f.render_widget(Block::new().style(Style::new().bg(BG())), disc_block);
        if crate::ui::gfx::graphics_active() {
            // The graphics pass paints this band with real pixels.
            app.gfx.disc = Some(disc_block);
        } else {
            f.render_widget(
                Paragraph::new(crate::ui::brand::disc_lines(
                    disc_cols as usize * 2,
                    disc_rows as usize * 4,
                ))
                .style(Style::new().bg(BG())),
                disc_block,
            );
        }
    }

    // The counts line belongs beside the wordmark, not stranded in the
    // top info strip. It occupies the row just above the block letters.
    let title_y = start_y + disc_rows + gap;
    if ready {
        let count = app.library.read().tracks.len();
        // One string at every size: the wording never shifts between
        // terminal widths.
        let text = format!("{count} tracks ready · ENTER or P");
        let ready_area = Rect {
            x: right.x,
            y: title_y,
            width: right.width,
            height: 1,
        };
        f.render_widget(
            Paragraph::new(text)
                .style(Style::new().fg(DIM()))
                .alignment(ratatui::layout::Alignment::Center),
            ready_area,
        );
    }

    let title_y = title_y + ready_h;
    let title_area = Rect {
        x: frame_cx.saturating_sub(logo_cols / 2),
        y: title_y,
        width: logo_cols,
        height: title_rows,
    };
    // The wordmark renders as true pixels: vector letterforms,
    // supersampled, sky-to-lavender wash. On a kitty-protocol terminal
    // the graphics pass lifts it to 4× density instead.
    f.render_widget(Block::new().style(Style::new().bg(BG())), title_area);
    if crate::ui::gfx::graphics_active() {
        app.gfx.logo = Some(title_area);
    } else {
        f.render_widget(
            Paragraph::new(crate::ui::brand::wordmark_lines(
                logo_cols as usize * 2,
                title_rows as usize * 4,
            ))
            .style(Style::new().bg(BG())),
            title_area,
        );
    }

    let catch_y = title_y + title_rows + caption_gap;
    if catch_y < right.bottom() {
        // The tagline renders on the full branding width: the tight
        // small-screen group (30 cells) would clip its final glyph and
        // the visible string would differ by size. Same axis, same
        // string, every size.
        let text = "Some \"ting\" to listen to music.";
        let w_needed = text.chars().count() as u16;
        let x = right
            .x
            .saturating_sub((w_needed.saturating_sub(right.width)) / 2);
        let catch_area = Rect {
            x,
            y: catch_y,
            width: w_needed.max(right.width),
            height: 1,
        };
        f.render_widget(
            Paragraph::new(text.to_string())
                .style(Style::new().fg(DIM()).add_modifier(Modifier::ITALIC))
                .alignment(ratatui::layout::Alignment::Center),
            catch_area,
        );
    }
    // The block's bottom (tagline row) so the caller can glue the nav
    // pills right under the block at every size.
    catch_y.min(right.bottom())
}

fn draw_menu_and_progress(f: &mut ratatui::Frame, app: &mut App, area: Rect) {
    let split = Layout::vertical([Constraint::Length(2), Constraint::Length(4)])
        .flex(ratatui::layout::Flex::Start)
        .split(area);
    // Centre the pills under the wordmark: left-parked pills read as a
    // stray edge while everything above them is centred.
    let pills = crate::ui::motif::pills(app.pill_index);
    let tabs_w = pills.width() as u16;
    let tabs = Rect {
        x: split[0].x + (split[0].width.saturating_sub(tabs_w)) / 2,
        width: tabs_w.min(split[0].width),
        ..split[0]
    };
    f.render_widget(pills, tabs);
    if app.audio_status.borrow().now_playing.is_some() {
        draw_progress(f, app, split[1]);
    }
}

fn draw_progress(f: &mut ratatui::Frame, app: &App, area: Rect) {
    let status = app.audio_status.borrow().clone();
    if area.width < 10 {
        return;
    }
    crate::ui::player::paint_seekbar(f, &status, area, app.muted);
}



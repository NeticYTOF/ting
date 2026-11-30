//! Artist and album detail pages: every track from one artist or album,
//! selectable and playable, in the same glyph language.

use crate::app::{App, View};
use crate::ui::motif;
use crate::ui::{ACCENT, DIM};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{List, ListItem, ListState, Paragraph};
use ting_core::Track;

pub fn draw(f: &mut ratatui::Frame, app: &mut App) {
    let artist_page = app.view == View::ArtistDetail;
    let label = if artist_page { "artist" } else { "album" };
    let focus = app.detail_focus.clone().unwrap_or_default();
    let full = f.area();
    // One-cell screen margin, then a single content indent everything
    // hangs from: title, subtitle, list markers and rows.
    let area = Rect::new(
        full.x + 1,
        full.y,
        full.width.saturating_sub(2),
        full.height,
    );
    let rows = Layout::vertical([
        Constraint::Length(2), // header
        Constraint::Length(2), // dotted rule
        Constraint::Min(12),   // one middle flow: title block, gap, list
        Constraint::Length(2), // hints
    ])
    .split(area);

    // Gather the tracks for this focus from the library, cached in state.
    // The list must be known before the band is split so the centring
    // math sees the real row count, not the empty cache.
    if app.detail_tracks.is_empty() {
        let lib = app.library.read();
        app.detail_tracks = lib
            .tracks
            .iter()
            .filter(|t| {
                if artist_page {
                    t.artist == focus
                } else {
                    t.album == focus
                }
            })
            .cloned()
            .collect();
        app.detail_tracks.sort_by_key(|t| t.title.to_lowercase());
    }

    // The middle band splits into two columns: the track flow on the
    // left, a proper cover block on the right whose height follows the
    // band. The cover is a real panel, never a sliver.
    let show_cover = app.settings.show_art && !app.detail_tracks.is_empty();
    let cover_w = if show_cover {
        34.min(rows[2].width / 3)
    } else {
        0
    };
    let cols = Layout::horizontal([
        Constraint::Min(20),
        Constraint::Length(2), // air between the list and the cover
        Constraint::Length(cover_w),
    ])
    .split(rows[2]);
    let list_area = cols[0];

    // The title block is three rows: air, name, metadata. The list rides
    // directly under it, and the whole flow centres in its column so the
    // page neither packs at the top nor floats mid-band.
    let head_block = 3;
    let list_rows_needed = if app.detail_tracks.is_empty() {
        3 // the empty note: air, message, way out
    } else {
        app.detail_tracks.len().max(1) as u16
    };
    let flow_h = head_block + 1 + list_rows_needed;
    let slack = list_area.height.saturating_sub(flow_h);
    let flow = Layout::vertical([
        Constraint::Length(slack / 2),
        Constraint::Length(head_block),
        Constraint::Length(1),
        Constraint::Length(list_rows_needed),
        Constraint::Length(slack - slack / 2),
    ])
    .split(list_area);

    motif::header(f, rows[0], app.pill_index, &format!("{label} · {focus}"));
    // The bottom key bar owns the page's keys (A5): the header carries
    // only the identity, so no hint is told twice on one screen.
    f.render_widget(motif::dotted_rule(rows[1].width as usize, label), rows[1]);

    let total = app.detail_tracks.len();
    let total_secs: f64 = app.detail_tracks.iter().map(|t| t.duration_secs).sum();
    // Vertical balance: the header block and the list share one centred
    // flow, so no dead shelf opens between or around them.
    let title_block = vec![
        Line::from(""),
        Line::from(Span::styled(
            format!("   {focus}"),
            Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
        )),
        Line::from(vec![
            Span::styled(format!("   {label} · "), Style::new().fg(DIM())),
            Span::styled(
                format!("{total} tracks · {}", ting_core::format_mmss(total_secs)),
                Style::new().fg(Color::Gray),
            ),
        ]),
    ];

    f.render_widget(
        Paragraph::new(title_block).style(Style::new().bg(crate::ui::BG())),
        Rect::new(rows[2].x, flow[1].y, rows[2].width, head_block),
    );

    // Cover art for the page, right of the title block, when the album or
    // artist has any art to show.
    if app.settings.show_art && !app.detail_tracks.is_empty() {
        let sel = app.detail_sel.min(total.saturating_sub(1));
        let track = app.detail_tracks[sel].clone();
        let art_area = Rect::new(
            cols[2].x,
            rows[2].y + 1,
            cols[2].width.saturating_sub(2),
            rows[2].height.saturating_sub(2),
        );
        // Request a square: the CLI's cells are twice as tall as they
        // are wide, so a square cover wants rows = cols / 2, capped by
        // the box height. The render path crops the CLI's lead-in pad
        // and centres on the true content, so the cover sits square in
        // the middle of its panel instead of striped against a side.
        let want_cols = art_area.width.saturating_sub(2).min(60);
        let want_rows = (want_cols / 2)
            .min(art_area.height.saturating_sub(2))
            .max(2);
        if app.art_track_id.as_deref() != Some(track.id.as_str())
            || app.art_cols != want_cols
            || app.art_rows != want_rows
        {
            app.art_track_id = Some(track.id.clone());
            app.art_cols = want_cols;
            app.art_rows = want_rows;
            crate::ui::art::spawn_refresh(app, &track, want_cols, want_rows);
        }
        let lines = app.art_state.lines.read().clone();
        let art: Vec<Line> = crate::ui::art::crop_to_content(
            lines
                .iter()
                .take(art_area.height as usize)
                .map(|l| crate::ui::art::ansi_line(l))
                .collect(),
        );
        let pad_rows = art_area
            .height
            .saturating_sub(art.len() as u16)
            .saturating_sub(2)
            / 2;
        let inner = ratatui::layout::Rect::new(
            art_area.x + 1,
            art_area.y + 1 + pad_rows,
            art_area.width.saturating_sub(2),
            art_area.height.saturating_sub(2).saturating_sub(pad_rows),
        );
        f.render_widget(
            Paragraph::new(art)
                .alignment(ratatui::layout::Alignment::Center)
                .style(Style::new().bg(crate::ui::BG())),
            inner,
        );
        let block = ratatui::widgets::Block::new()
            .borders(ratatui::widgets::Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::new().fg(crate::ui::ACCENT()))
            .style(Style::new().bg(crate::ui::BG()));
        f.render_widget(block, art_area);
    }

    // The selectable list: one left edge, titles in a wide column, the
    // duration and plays right-aligned in a fixed meta column, and the
    // selection band running the full row width.
    let row_w = list_area.width.saturating_sub(2) as usize;
    let meta_w = 18.min(row_w / 4);
    let title_w = row_w.saturating_sub(meta_w + 5).max(8);
    let items: Vec<ListItem> = app
        .detail_tracks
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let selected = i == app.detail_sel;
            let style = if selected {
                Style::new()
                    .fg(Color::Black)
                    .bg(ACCENT())
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::new().fg(Color::Gray)
            };
            let title = clip_cell(&t.title, title_w);
            let meta = clip_cell(
                &format!("{} · {}", t.duration_label(), track_plays(app, t)),
                meta_w,
            );
            // Two air cells after the meta column: the band still runs
            // to a shared right edge, but no text kisses the edge.
            let pad = row_w.saturating_sub(3 + title_w + meta_w + 2);
            // The marker is part of the row, not a stub hanging off it:
            // its span carries the same band style so the highlight starts
            // at the marker column and the glyph reads inside the band.
            ListItem::new(Line::from(vec![
                Span::styled(
                    if selected { " ▶ " } else { "   " },
                    if selected {
                        style
                    } else {
                        Style::new().fg(DIM())
                    },
                ),
                Span::styled(format!("{title:<title_w$}"), style),
                Span::styled(
                    format!("{meta:>meta_w$}{}", " ".repeat(pad)),
                    if selected {
                        style
                    } else {
                        Style::new().fg(DIM())
                    },
                ),
                Span::styled(
                    " ".repeat(2),
                    if selected {
                        style
                    } else {
                        Style::new().fg(DIM())
                    },
                ),
            ]))
        })
        .collect();
    if app.detail_tracks.is_empty() {
        f.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(
                    format!("  nothing filed under this {label} yet"),
                    Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
                )),
                Line::from(""),
                Line::from(Span::styled(
                    "  press Esc to go back and pick another",
                    Style::new().fg(DIM()),
                )),
            ])
            .style(Style::new().bg(crate::ui::BG())),
            flow[3],
        );
        return;
    }
    let list = List::new(items);

    let mut state = ListState::default();
    state.select(Some(app.detail_sel));
    f.render_stateful_widget(list, flow[3], &mut state);

    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "  ↑↓ choose · ENTER play · a queue",
            Style::new().fg(DIM()),
        )))
        .style(Style::new().bg(crate::ui::BG())),
        rows[3],
    );
    let _ = Rect::default();
}

/// Clip to a cell budget with an ellipsis; blank becomes an em dash.
fn clip_cell(s: &str, max: usize) -> String {
    if s.trim().is_empty() {
        return "—".into();
    }
    if s.chars().count() <= max {
        return s.to_string();
    }
    let t: String = s.chars().take(max.saturating_sub(1)).collect();
    format!("{t}…")
}

fn track_plays(app: &App, t: &Track) -> String {
    let n = app.play_counts.get(&t.id).copied().unwrap_or(0);
    if n == 0 {
        "unheard".to_string()
    } else {
        if n == 1 {
            "1 play".to_string()
        } else {
            format!("{n} plays")
        }
    }
}

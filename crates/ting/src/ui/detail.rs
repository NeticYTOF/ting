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
    // L1: the cover owns its whole column — the band's top through
    // nearly its bottom — so a short album's page shows a real piece
    // of art instead of a lone 16-row box over a dead band, and the
    // two columns fill the page together.
    let cover_h = if show_cover {
        rows[2].height.saturating_sub(1)
    } else {
        0
    };

    // The block centres in its column (L1): leading air, name,
    // metadata, one gap, the list, then trailing air. With the cover
    // column filling the band beside it, a short album reads as one
    // balanced page instead of a top-packed corner over a dead band.
    let head_block = 3;
    let list_rows_needed = if app.detail_tracks.is_empty() {
        3 // the empty note: air, message, way out
    } else {
        app.detail_tracks.len().max(1) as u16
    };
    let flow_h = head_block + 1 + list_rows_needed + 1;
    let top_air = list_area
        .height
        .saturating_sub(flow_h)
        .saturating_sub(2) // keep the band's own breathing room intact
        / 2;
    let flow = Layout::vertical([
        Constraint::Length(top_air), // centred: balanced air above…
        Constraint::Length(head_block),
        Constraint::Length(1),
        Constraint::Length(list_rows_needed),
        Constraint::Min(0), // …and below, never floating the block
    ])
    .split(list_area);

    motif::header(f, rows[0], app.pill_index, &format!("{label} · {focus}"));
    // The bottom key bar owns the page's keys (A5): the header carries
    // only the identity, so no hint is told twice on one screen.
    // L2: the rule and the cover box share one right edge: the rule
    // paints to the same column the box's border closes on, so the
    // header reads as one aligned band, not two ragged ones.
    // The rule must END on the box's border column: dotted_rule insets
    // four cells by contract, so give it the full box width plus the
    // inset so its last dot lands exactly on the border (P3).
    let rule_w = if show_cover {
        (cols[2].right() - rows[1].x + 4) as usize
    } else {
        rows[1].width as usize
    };
    f.render_widget(motif::dotted_rule(rule_w, label), rows[1]);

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

    // Cover art (P3): the box hugs the art it has — full band height
    // when the art fills it (the last render's own row count), else
    // the art's real height with a floor of ten readable rows, so the
    // frame never stands as a tall empty shell around a few art rows.
    // A band too short for a readable square (under 10) skips the box:
    // no mock face, ever.
    if show_cover {
        let art_rows = app.art_rows.max(0);
        let box_h = if art_rows >= 1 {
            (art_rows as u16).clamp(10, cover_h)
        } else {
            cover_h
        };
        if box_h >= 10 {
            // Q2: the box top rides the text block's top (the title
            // row, one past its lead air) — the frame opens level with
            // the words beside it, not far above the centred list.
            let art_y = flow[1].y.saturating_add(1);
            let art_h = box_h.min(rows[2].bottom().saturating_sub(art_y));
            if art_h >= 10 {
                let art_area = Rect::new(cols[2].x, art_y, cols[2].width, art_h);
                crate::ui::art::draw_art(f, app, art_area);
            }
        }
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
            // its span carries the band style so the highlight owns the
            // glyph and everything after it in the row.
            ListItem::new(Line::from(vec![
                // L3: the band's left edge rides the page's shared text
                // column (the head title's own column): three unstyled
                // lead cells match the head block's indent, and the
                // marker glyph pulls the band open from that edge.
                Span::raw("   "),
                Span::styled(
                    if selected { "▶ " } else { "  " },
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
            "  ↑↓ choose · ENTER play · a queue · Esc back · q quit",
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
    let t: String = s
        .chars()
        .take(max.saturating_sub(1))
        .collect::<String>()
        .trim_end()
        .to_string();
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

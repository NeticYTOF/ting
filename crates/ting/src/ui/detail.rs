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
    let area = f.area();
    let rows = Layout::vertical([
        Constraint::Length(2), // header
        Constraint::Length(2), // dotted rule
        Constraint::Length(3), // title block
        Constraint::Min(6),    // track list
        Constraint::Length(2), // hints
    ])
    .split(area);

    motif::header(f, rows[0], app.pill_index, &format!("{label} · {focus}"));
    motif::header_right(f, rows[0], "ENTER play · a queue · Esc back");
    f.render_widget(motif::dotted_rule(rows[1].width as usize, label), rows[1]);

    // Gather the tracks for this focus from the library, cached in state.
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
    let total = app.detail_tracks.len();
    let total_secs: f64 = app.detail_tracks.iter().map(|t| t.duration_secs).sum();
    let title_block = vec![
        Line::from(Span::styled(
            focus.clone(),
            Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
        )),
        Line::from(vec![
            Span::styled(format!(" {label} · "), Style::new().fg(DIM())),
            Span::styled(
                format!("{total} tracks · {}", ting_core::format_mmss(total_secs)),
                Style::new().fg(Color::Gray),
            ),
        ]),
    ];
    f.render_widget(
        Paragraph::new(title_block).style(Style::new().bg(crate::ui::BG())),
        rows[2],
    );

    // The selectable list.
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
            ListItem::new(Line::from(vec![
                Span::styled(
                    if selected { "▶ " } else { "  " },
                    Style::new().fg(if selected { Color::Black } else { DIM() }),
                ),
                Span::styled(t.title.clone(), style),
                Span::styled(
                    format!("  {} · {}", t.duration_label(), track_plays(app, t)),
                    Style::new().fg(DIM()),
                ),
            ]))
        })
        .collect();
    if app.detail_tracks.is_empty() {
        f.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(
                    format!("nothing filed under this {label} yet"),
                    Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
                )),
                Line::from(""),
                Line::from(Span::styled(
                    "press Esc to go back and pick another",
                    Style::new().fg(DIM()),
                )),
            ])
            .style(Style::new().bg(crate::ui::BG())),
            rows[3],
        );
        return;
    }
    let list = List::new(items);

    let mut state = ListState::default();
    state.select(Some(app.detail_sel));
    f.render_stateful_widget(list, rows[3], &mut state);

    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                "  ↑↓ choose · ENTER play · a add to queue",
                Style::new().fg(DIM()),
            ),
            Span::styled("   esc/q back", Style::new().fg(DIM())),
        ]))
        .style(Style::new().bg(crate::ui::BG())),
        rows[4],
    );
    let _ = Rect::default();
}

fn track_plays(app: &App, t: &Track) -> String {
    let n = app.play_counts.get(&t.id).copied().unwrap_or(0);
    if n == 0 {
        "unheard".to_string()
    } else {
        format!("{n} plays")
    }
}

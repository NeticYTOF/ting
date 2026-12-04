//! Listening stats: what you played, from the persisted counts and history.
//! Glyph bar charts keep the page in the app's design language.

use crate::app::App;
use crate::ui::motif;
use crate::ui::{ACCENT, DIM};
use ratatui::layout::{Constraint, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

pub fn draw(f: &mut ratatui::Frame, app: &mut App) {
    let full = f.area();
    let area = ratatui::layout::Rect::new(
        full.x + 1,
        full.y,
        full.width.saturating_sub(2),
        full.height,
    );
    let rows = Layout::vertical([
        Constraint::Length(1), // header
        Constraint::Length(1), // gap
        Constraint::Length(1), // rule
        Constraint::Length(1), // gap
        Constraint::Min(10),   // content
        Constraint::Length(1), // gap
        Constraint::Length(1), // hint
        Constraint::Length(1), // bottom spacing
    ])
    .split(area);

    motif::header(f, rows[0], app.pill_index, "LISTENING STATS");
    motif::header_right(f, rows[0], "S switch view · ? help · Esc back · q quit ");
    f.render_widget(
        motif::dotted_rule(rows[2].width as usize, "your listens"),
        rows[2],
    );

    // ---- compute from persisted state ----
    let lib = app.library.read();
    let mut by_title: Vec<(String, String, u32)> = Vec::new(); // (title, artist, plays)
    let mut by_artist: std::collections::BTreeMap<String, u32> = Default::default();
    let mut total_plays = 0u32;
    let mut known_secs: f64 = 0.0;
    for (id, plays) in &app.play_counts {
        if let Some(t) = lib.tracks.iter().find(|t| &t.id == id) {
            total_plays += plays;
            known_secs += t.duration_secs * *plays as f64;
            *by_artist.entry(t.artist.clone()).or_insert(0) += plays;
            if !t.title.is_empty() {
                by_title.push((t.title.clone(), t.artist.clone(), *plays));
            }
        }
    }
    drop(lib);
    by_title.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));

    let w = rows[4].width as usize;
    let top_pad = 1;
    let mut lines = Vec::new();
    for _ in 0..top_pad {
        lines.push(Line::from(""));
    }
    lines.push(Line::from(vec![
        Span::styled(" plays: ", Style::new().fg(DIM())),
        Span::styled(
            if total_plays == 1 {
                "1".to_string()
            } else {
                total_plays.to_string()
            },
            Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
        ),
        Span::styled("   listening time: ", Style::new().fg(DIM())),
        Span::styled(
            ting_core::format_mmss(known_secs),
            Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
        ),
    ]));
    lines.push(Line::from(""));

    // ---- top artists as a glyph bar chart ----
    lines.push(Line::from(Span::styled(
        " top artists",
        Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
    )));
    let mut artists: Vec<(String, u32)> = by_artist.into_iter().collect();
    artists.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let max_plays = artists.first().map(|a| a.1).unwrap_or(1).max(1);
    for (name, plays) in artists.iter().take(8) {
        let bar_w = (((w.saturating_sub(34)) * *plays as usize / max_plays as usize) / 2).max(1);
        lines.push(Line::from(vec![
            Span::styled(
                format!(" {:<18} ", truncate(name, 18)),
                Style::new().fg(Color::Gray),
            ),
            Span::styled("█".repeat(bar_w), Style::new().fg(ACCENT())),
            Span::styled(format!(" {}", plays), Style::new().fg(DIM())),
        ]));
    }
    if artists.is_empty() {
        lines.push(Line::from(Span::styled(
            " play something and your history grows here",
            Style::new().fg(DIM()),
        )));
    }
    lines.push(Line::from(""));

    // ---- top tracks ----
    lines.push(Line::from(Span::styled(
        " top tracks",
        Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
    )));
    for (i, (title, artist, plays)) in by_title.iter().take(10).enumerate() {
        lines.push(Line::from(vec![
            Span::styled(format!(" {:>2}. ", i + 1), Style::new().fg(DIM())),
            Span::styled(
                format!("{:<28}", truncate(title, 28)),
                Style::new().fg(Color::Gray),
            ),
            Span::styled(
                if *plays == 1 {
                    "  1 play".to_string()
                } else {
                    format!(" {:>3} plays", plays)
                },
                Style::new().fg(ACCENT()),
            ),
            Span::styled(
                format!(" · {}", truncate(artist, 18)),
                Style::new().fg(DIM()),
            ),
        ]));
    }
    if by_title.is_empty() {
        lines.push(Line::from(Span::styled(
            " no plays counted yet",
            Style::new().fg(DIM()),
        )));
    }

    // Centre the figures in their band, both axes (P6 + I1): vertical
    // air splits evenly, and the wide page centres its figures so the
    // charts read as one card instead of a left-third strip.
    let free = rows[4].height.saturating_sub(lines.len() as u16);
    let widest = lines
        .iter()
        .map(|l| {
            l.spans
                .iter()
                .map(|s| s.content.chars().count())
                .sum::<usize>()
        })
        .max()
        .unwrap_or(0) as u16;
    let inset = rows[4].width.saturating_sub(widest) / 2;
    let mut centred = vec![Line::from(""); free as usize / 2];
    for l in lines {
        let mut out = Line::from(Span::raw(" ".repeat(inset as usize)));
        out.spans.extend(l.spans.clone());
        centred.push(out);
    }
    f.render_widget(
        Paragraph::new(centred).style(Style::new().bg(crate::ui::BG())),
        rows[4],
    );
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            " your listening history persists · ? help",
            Style::new().fg(DIM()),
        )))
        .style(Style::new().bg(crate::ui::BG())),
        rows[6],
    );
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let t: String = s
            .chars()
            .take(max.saturating_sub(1))
            .collect::<String>()
            .trim_end()
            .to_string();
        format!("{t}…")
    }
}

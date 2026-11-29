//! Discover: gentle reasons to listen again, built from local play stats.
//! No network, no scoring jargon — just three short, friendly lists.

use crate::app::App;
use crate::ui::motif;
use crate::ui::{ACCENT, DIM};
use ratatui::layout::{Constraint, Layout};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

pub fn draw(f: &mut Frame, app: &mut App) {
    let area = f.area();
    let rows = Layout::vertical([
        Constraint::Length(2),
        Constraint::Length(2),
        Constraint::Length(2),
        Constraint::Min(1),
    ])
    .split(area);
    motif::header(f, rows[0], 2, "DISCOVER");
    motif::header_right(f, rows[0], "ENTER play · Esc back");
    f.render_widget(motif::pills(usize::MAX), rows[1]);
    f.render_widget(
        motif::dotted_rule(rows[2].width as usize, "DISCOVER"),
        rows[2],
    );

    let mut lines: Vec<Line> = Vec::new();
    let width = rows[3].width as usize;
    let lib = app.library.read();
    let mut heard: std::collections::HashMap<&str, u64> = std::collections::HashMap::new();
    for entry in &app.scrobbles.entries {
        let slot = heard.entry(entry.track_id.as_str()).or_insert(entry.at);
        if entry.at > *slot {
            *slot = entry.at;
        }
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days30 = 30 * 24 * 3600;

    let added: Vec<&ting_core::Track> = lib.tracks.iter().rev().take(4).collect();
    let mut counts: Vec<(String, u32)> = Vec::new();
    for entry in &app.scrobbles.entries {
        if let Some(slot) = counts.iter_mut().find(|(id, _)| *id == entry.track_id) {
            slot.1 += 1;
        } else {
            counts.push((entry.track_id.clone(), 1));
        }
    }
    counts.sort_by_key(|entry| std::cmp::Reverse(entry.1));
    let played: Vec<(&ting_core::Track, u32)> = counts
        .iter()
        .filter_map(|(id, n)| lib.tracks.iter().find(|t| t.id == *id).map(|t| (t, *n)))
        .take(4)
        .collect();
    let mut quiet: Vec<&ting_core::Track> = lib
        .tracks
        .iter()
        .filter(|t| {
            heard
                .get(t.id.as_str())
                .map(|at| now.saturating_sub(*at) > days30)
                .unwrap_or(true)
        })
        .take(4)
        .collect();
    quiet.reverse();

    section(&mut lines, "recently added", added.len(), width);
    for t in &added {
        row(&mut lines, &t.title, &t.artist);
    }
    if added.is_empty() {
        empty(
            &mut lines,
            "add a music folder with o to see new finds here",
        );
    }
    section(&mut lines, "most played", played.len(), width);
    for (t, n) in &played {
        row(&mut lines, &t.title, &format!("{} · {n} plays", t.artist));
    }
    if played.is_empty() {
        empty(
            &mut lines,
            "play a few songs and your favourites show up here",
        );
    }
    section(
        &mut lines,
        "rediscover — quiet for a while",
        quiet.len(),
        width,
    );
    for t in &quiet {
        row(&mut lines, &t.title, &t.artist);
    }
    if quiet.is_empty() {
        empty(
            &mut lines,
            "nothing here yet — come back after a month of listening",
        );
    }
    drop(lib);
    f.render_widget(Paragraph::new(lines), rows[3]);
}

fn section(lines: &mut Vec<Line<'static>>, label: &str, count: usize, width: usize) {
    lines.push(Line::from(Span::styled(
        format!("  {label} · {count}"),
        Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(Span::styled(
        format!("  {}", "·".repeat(width.saturating_sub(4))),
        Style::new().fg(DIM()),
    )));
}

fn empty(lines: &mut Vec<Line<'static>>, message: &str) {
    lines.push(Line::from(Span::styled(
        format!("    {message}"),
        Style::new().fg(DIM()),
    )));
}

fn row(lines: &mut Vec<Line<'static>>, title: &str, sub: &str) {
    let t: String = title.chars().take(32).collect();
    let s: String = sub.chars().take(32).collect();
    lines.push(Line::from(vec![
        Span::raw("    "),
        Span::styled(t, Style::new().fg(ratatui::style::Color::White)),
        Span::styled(format!("  {s}"), Style::new().fg(DIM())),
    ]));
}

/// Keep a stable first-selected entry for Enter to play from this view.
pub fn first_track(app: &App) -> Option<ting_core::Track> {
    app.library.read().tracks.last().cloned()
}

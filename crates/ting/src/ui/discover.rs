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
    let full = f.area();
    // One-cell screen margin; a blank row between the title bar and the
    // DISCOVER rule like every other screen has.
    let area = ratatui::layout::Rect::new(
        full.x + 1,
        full.y,
        full.width.saturating_sub(2),
        full.height,
    );
    let rows = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(1),
    ])
    .split(area);
    motif::header(f, rows[0], 2, "DISCOVER");
    motif::header_right(f, rows[0], " ENTER play · ? help · Esc back · q quit ");
    f.render_widget(
        motif::dotted_rule(rows[2].width as usize, "DISCOVER"),
        rows[2],
    );

    let mut lines = Vec::new();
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

    section(&mut lines, "recently added", added.len());
    for t in &added {
        row(&mut lines, &t.title, &t.artist);
    }
    if added.is_empty() {
        empty(
            &mut lines,
            "add a music folder with o to see new finds here",
        );
    }
    section(&mut lines, "most played", played.len());
    for (t, n) in &played {
        row(
            &mut lines,
            &t.title,
            &format!(
                "{} · {}",
                t.artist,
                if *n == 1 {
                    "1 play".to_string()
                } else {
                    format!("{n} plays")
                }
            ),
        );
    }
    if played.is_empty() {
        empty(
            &mut lines,
            "play a few songs and your favourites show up here",
        );
    }
    section(&mut lines, "rediscover — quiet for a while", quiet.len());
    for t in &quiet {
        row(&mut lines, &t.title, &t.artist);
    }
    if quiet.is_empty() {
        empty(
            &mut lines,
            "nothing to rediscover yet — play more music and come back later",
        );
    }
    drop(lib);
    // Centre the block in its band, both axes (P6 + I1 + Q9): the
    // air splits on the block's VISUAL height — phantom blank rows
    // don't weigh the top down — so the card rides the middle at
    // every size, exactly like the stats page.
    while lines.first().is_some_and(|l| l.spans.is_empty()) {
        lines.remove(0);
    }
    while lines.last().is_some_and(|l| l.spans.is_empty()) {
        lines.pop();
    }
    let free_rows = rows[3].height.saturating_sub(lines.len() as u16);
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
    let inset = rows[3].width.saturating_sub(widest) / 2;
    let pad = Line::from(vec![Span::raw(" ".repeat(inset as usize))]);
    let mut centred = vec![Line::from(""); free_rows as usize / 2];
    for l in lines {
        let mut out = pad.clone();
        out.spans.extend(l.spans.clone());
        centred.push(out);
    }
    f.render_widget(Paragraph::new(centred), rows[3]);
}

fn section(lines: &mut Vec<Line<'static>>, label: &str, count: usize) {
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        format!(" {label} · {count}"),
        Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
    )));
}

fn empty(lines: &mut Vec<Line<'static>>, message: &str) {
    lines.push(Line::from(Span::styled(
        format!("    {message}"),
        Style::new().fg(DIM()),
    )));
}

fn row(lines: &mut Vec<Line<'static>>, title: &str, sub: &str) {
    // Ellipsis clips and display-width padding: wide glyphs (CJK) count as
    // two cells, so the artist column never shifts on those rows.
    use unicode_width::UnicodeWidthChar;
    let clip = |s: &str, max: usize| {
        let w: usize = s.chars().map(|c| c.width().unwrap_or(0)).sum();
        if w <= max {
            return s.to_string();
        }
        let mut out = String::new();
        let mut used = 0;
        for c in s.chars() {
            let cw = c.width().unwrap_or(0);
            if used + cw > max.saturating_sub(1) {
                break;
            }
            out.push(c);
            used += cw;
        }
        format!("{}…", out.trim_end())
    };
    let pad_to = |s: &str, w: usize| {
        let sw: usize = s.chars().map(|c| c.width().unwrap_or(0)).sum();
        format!("{s}{}", " ".repeat(w.saturating_sub(sw)))
    };
    let t = clip(title, 32);
    let s = clip(sub, 32);
    lines.push(Line::from(vec![
        Span::raw("   "),
        Span::styled(
            pad_to(&t, 34),
            Style::new().fg(ratatui::style::Color::White),
        ),
        Span::styled(s, Style::new().fg(DIM())),
    ]));
}

/// Keep a stable first-selected entry for Enter to play from this view.
pub fn first_track(app: &App) -> Option<ting_core::Track> {
    app.library.read().tracks.last().cloned()
}

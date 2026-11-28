//! Main player screen (layout B): sidebar lists left, now playing right,
//! spectrum strip bottom, vim-style key hints footer, tabbed views.

use crate::app::{App, SidebarSection, Tab};
use crate::ui::art;
use crate::ui::{ACCENT, BG, DIM};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::StatefulWidget;
use ratatui::widgets::{Block, BorderType, Borders, List, ListItem, ListState, Paragraph, Tabs};
use ting_core::format_mmss;

pub fn draw(f: &mut ratatui::Frame, app: &mut App) {
    let area = f.area();
    let cols =
        Layout::horizontal([Constraint::Percentage(28), Constraint::Percentage(72)]).split(area);
    let right_rows = Layout::vertical([
        Constraint::Length(14), // art panel
        Constraint::Min(8),     // title / tabs content
        Constraint::Length(8),  // spectrum strip
        Constraint::Length(2),  // hints
    ])
    .split(cols[1]);

    draw_sidebar(f, app, cols[0]);
    art::draw_art(f, app, right_rows[0]);
    draw_body(f, app, right_rows[1]);
    draw_spectrum(f, app, right_rows[2]);
    draw_hints(f, right_rows[3]);
}

fn draw_sidebar(f: &mut ratatui::Frame, app: &mut App, area: Rect) {
    let status = app.audio_status.borrow().clone();
    let lib = app.library.read();

    let recent: Vec<ListItem> = recent_tracks(app)
        .into_iter()
        .map(|t| {
            ListItem::new(Line::from(vec![
                Span::styled("♪ ", Style::new().fg(DIM)),
                Span::raw(t.title.clone()),
            ]))
        })
        .collect();

    let top_tracks: Vec<ListItem> = track_counts(app)
        .iter()
        .take(8)
        .map(|(title, count)| ListItem::new(format!("{title} — {count} plays")))
        .collect();

    let artists: Vec<ListItem> = artist_counts(app)
        .iter()
        .take(8)
        .map(|(artist, count)| ListItem::new(format!("{artist} — {count} plays")))
        .collect();

    drop(lib);
    let _ = status;

    let chunks = Layout::vertical([
        Constraint::Percentage(35),
        Constraint::Percentage(35),
        Constraint::Percentage(30),
    ])
    .split(area);

    let labels = [
        ("RECENTLY PLAYED", SidebarSection::RecentlyPlayed),
        ("TOP TRACKS", SidebarSection::TopTracks),
        ("TOP ARTISTS", SidebarSection::TopArtists),
    ];

    let items = [recent, top_tracks, artists];
    for (i, (label, _)) in labels.iter().enumerate() {
        let block = Block::new()
            .borders(Borders::TOP)
            .border_style(Style::new().fg(DIM))
            .title(Span::styled(
                *label,
                Style::new().fg(ACCENT).add_modifier(Modifier::BOLD),
            ));
        let list = List::new(items[i].clone()).block(block);
        let mut state = ListState::default();
        if app.selected_index > 0 {
            state.select(Some(app.selected_index.saturating_sub(1)));
        }
        f.render_stateful_widget(list, chunks[i], &mut state);
    }
}

fn recent_tracks(app: &App) -> Vec<ting_core::Track> {
    app.recent.clone()
}

fn track_counts(app: &App) -> Vec<(String, usize)> {
    let mut counts: std::collections::HashMap<String, usize> = Default::default();
    for t in &app.recent {
        *counts.entry(t.title.clone()).or_default() += 1;
    }
    let mut v: Vec<(String, usize)> = counts.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v
}

fn artist_counts(app: &App) -> Vec<(String, usize)> {
    let mut counts: std::collections::HashMap<String, usize> = Default::default();
    for t in &app.recent {
        *counts.entry(t.artist.clone()).or_default() += 1;
    }
    let mut v: Vec<(String, usize)> = counts.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v
}

fn draw_body(f: &mut ratatui::Frame, app: &mut App, area: Rect) {
    let rows = Layout::vertical([Constraint::Length(4), Constraint::Min(1)]).split(area);
    let status = app.audio_status.borrow().clone();

    let titles = vec!["Now Playing", "Lyrics", "Queue"];
    let tab_idx = match app.tab {
        Tab::NowPlaying => 0,
        Tab::Lyrics => 1,
        Tab::Queue => 2,
    };
    let tabs = Tabs::new(titles)
        .select(tab_idx)
        .highlight_style(Style::new().fg(ACCENT).add_modifier(Modifier::BOLD));
    f.render_widget(tabs, rows[0]);

    let body = match app.tab {
        Tab::NowPlaying => {
            if let Some(t) = &status.now_playing {
                vec![
                    Line::from(Span::styled(
                        t.title.clone(),
                        Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
                    )),
                    Line::from(Span::styled(t.artist.clone(), Style::new().fg(DIM))),
                    Line::from(Span::styled(t.album.clone(), Style::new().fg(DIM))),
                    Line::from(""),
                    seekbar_line(&status),
                ]
            } else {
                vec![
                    Line::from(Span::styled("Nothing playing yet", Style::new().fg(DIM))),
                    Line::from(Span::styled(
                        "Pick something from the lists on the left and press ENTER.",
                        Style::new().fg(DIM),
                    )),
                ]
            }
        }
        Tab::Lyrics => {
            if let Some(t) = &status.now_playing {
                match crate::audio::decode::lyrics_for(t) {
                    Some(lyrics) => lyrics
                        .lines()
                        .map(|l| Line::from(l.to_string()))
                        .collect::<Vec<_>>(),
                    None => vec![Line::from(Span::styled(
                        format!("No lyrics found for \"{}\".", t.title),
                        Style::new().fg(DIM),
                    ))],
                }
            } else {
                vec![Line::from(Span::styled(
                    "Play a track to see its lyrics here.",
                    Style::new().fg(DIM),
                ))]
            }
        }
        Tab::Queue => {
            if status.queue.is_empty() {
                vec![Line::from(Span::styled(
                    "Queue is empty — press A on a track to add it.",
                    Style::new().fg(DIM),
                ))]
            } else {
                status
                    .queue
                    .iter()
                    .enumerate()
                    .map(|(i, t)| {
                        Line::from(vec![
                            Span::styled(format!("{:>2}. ", i + 1), Style::new().fg(DIM)),
                            Span::raw(t.title.clone()),
                            Span::styled(format!("  — {}", t.artist), Style::new().fg(DIM)),
                        ])
                    })
                    .collect()
            }
        }
    };
    let block = Block::new()
        .borders(Borders::NONE)
        .style(Style::new().bg(BG));
    f.render_widget(Paragraph::new(body).block(block), rows[1]);
}

fn seekbar_line(status: &crate::audio::AudioStatus) -> Line<'static> {
    let width = 40usize;
    let pct = if status.total_secs > 0.0 {
        (status.elapsed_secs / status.total_secs).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let filled = ((width as f64) * pct).round() as usize;
    let mut bar = String::new();
    for i in 0..width {
        if i < filled {
            bar.push('━');
        } else {
            bar.push('─');
        }
    }
    Line::from(vec![
        Span::styled(format_mmss(status.elapsed_secs), Style::new().fg(DIM)),
        Span::styled(format!(" {bar} "), Style::new().fg(ACCENT)),
        Span::styled(
            if status.total_secs > 0.0 {
                format_mmss(status.total_secs)
            } else {
                "--:--".into()
            },
            Style::new().fg(DIM),
        ),
        Span::styled(
            format!("   vol {:>3}%", (status.volume * 100.0) as u32),
            Style::new().fg(DIM),
        ),
    ])
}

fn draw_spectrum(f: &mut ratatui::Frame, app: &App, area: Rect) {
    let status = app.audio_status.borrow().clone();
    let mut line = String::with_capacity(area.width as usize);
    let blocks = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    for b in status.spectrum.iter() {
        let level = (*b * 7.0).round() as usize;
        let ch = if status.now_playing.is_some() && status.playing {
            blocks[level.min(7)]
        } else {
            '▁'
        };
        line.push(ch);
        line.push(' ');
    }
    let block = Block::new()
        .borders(Borders::TOP)
        .border_style(Style::new().fg(DIM))
        .title(Span::styled("SPECTRUM", Style::new().fg(DIM)));
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(line, Style::new().fg(ACCENT)))).block(block),
        area,
    );
}

fn draw_hints(f: &mut ratatui::Frame, area: Rect) {
    let hints = "space play/pause · n next · p prev · ←→ seek · ↑↓ lists · enter play · a queue · s shuffle · tab view · +− vol · f fetch · ? help · q quit";
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(hints, Style::new().fg(DIM))))
            .style(Style::new().bg(BG)),
        area,
    );
}

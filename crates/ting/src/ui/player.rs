//! Main player screen (layout B): sidebar lists left, now playing right,
//! spectrum strip bottom, vim-style key hints footer, tabbed views.
//! Same glyph/dotted/pill language as the splash screen.

use crate::app::{App, SidebarSection, Tab};
use crate::ui::art;
use crate::ui::motif;
use crate::ui::{ACCENT, BG, DIM};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Tabs};
use ting_core::Track;

pub fn draw(f: &mut ratatui::Frame, app: &mut App) {
    let area = f.area();
    let cols =
        Layout::horizontal([Constraint::Percentage(28), Constraint::Percentage(72)]).split(area);
    let left_rows = Layout::vertical([
        Constraint::Length(2), // header pills
        Constraint::Min(10),   // lists
        Constraint::Length(2), // library switcher
    ])
    .split(cols[0]);
    let right_rows = Layout::vertical([
        Constraint::Length(14), // art panel
        Constraint::Min(8),     // title / tabs content
        Constraint::Length(8),  // spectrum strip
        Constraint::Length(2),  // hints
    ])
    .split(cols[1]);

    fill_visible_tracks(app);
    motif::header(f, left_rows[0], app.pill_index, "PLAYER");
    draw_sidebar(f, app, left_rows[1]);
    draw_library_switcher(f, app, left_rows[2]);
    art::draw_art(f, app, right_rows[0]);
    draw_body(f, app, right_rows[1]);
    draw_spectrum(f, app, right_rows[2]);
    draw_hints(f, right_rows[3]);
}

/// Rebuild the on-screen list for the active sidebar section. The selection
/// index always refers to this list, so Enter plays exactly what's highlighted.
pub fn fill_visible_tracks(app: &mut App) {
    let computed = match app.selected_sidebar {
        SidebarSection::RecentlyPlayed => app.recent.clone(),
        SidebarSection::TopTracks => top_tracks(app),
        SidebarSection::TopArtists => top_artists(app),
    };
    // Friendly first-run: any empty list falls back to the whole library
    // so there is always something to select and play.
    app.visible_tracks = if computed.is_empty() {
        app.library.read().tracks.clone()
    } else {
        computed
    };
    if app.selected_index >= app.visible_tracks.len() {
        app.selected_index = app.visible_tracks.len().saturating_sub(1);
    }
}

fn top_tracks(app: &App) -> Vec<Track> {
    let mut counts: std::collections::HashMap<String, usize> = Default::default();
    for t in &app.recent {
        *counts.entry(t.id.clone()).or_default() += 1;
    }
    let mut ranked: Vec<(&String, usize)> = counts.iter().map(|(k, v)| (k, *v)).collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1));
    ranked
        .into_iter()
        .filter_map(|(id, _)| app.recent.iter().find(|t| &t.id == id).cloned())
        .collect()
}

fn top_artists(app: &App) -> Vec<Track> {
    let mut counts: std::collections::HashMap<String, usize> = Default::default();
    for t in &app.recent {
        *counts.entry(t.artist.clone()).or_default() += 1;
    }
    let mut ranked: Vec<String> = counts
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .collect::<Vec<_>>()
        .into_iter()
        .filter(|(artist, _)| {
            app.recent
                .iter()
                .any(|t| &t.artist == artist && !t.artist.is_empty())
        })
        .map(|(a, _)| a)
        .collect();
    ranked.sort();
    ranked.sort_by(|a, b| {
        let ca = app.recent.iter().filter(|t| &t.artist == a).count();
        let cb = app.recent.iter().filter(|t| &t.artist == b).count();
        cb.cmp(&ca)
    });
    ranked
        .into_iter()
        .filter_map(|artist| {
            app.recent
                .iter()
                .find(|t| t.artist == artist && !t.album.is_empty())
                .cloned()
        })
        .collect()
}

fn draw_sidebar(f: &mut ratatui::Frame, app: &mut App, area: Rect) {
    let items: Vec<ListItem> = app
        .visible_tracks
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let selected = i == app.selected_index;
            let style = if selected {
                Style::new()
                    .fg(Color::Black)
                    .bg(ACCENT)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::new().fg(Color::Gray)
            };
            ListItem::new(Line::from(vec![
                Span::styled(
                    if selected { "▶ " } else { "♪ " },
                    Style::new().fg(if selected { Color::Black } else { DIM }),
                ),
                Span::styled(t.title.clone(), style),
                Span::styled(format!("  {}", t.artist), Style::new().fg(DIM)),
            ]))
        })
        .collect();
    let label = match app.selected_sidebar {
        SidebarSection::RecentlyPlayed => "RECENTLY PLAYED",
        SidebarSection::TopTracks => "TOP TRACKS",
        SidebarSection::TopArtists => "TOP ARTISTS",
    };
    let block = Block::new()
        .borders(Borders::TOP)
        .border_style(Style::new().fg(DIM))
        .title(Span::styled(
            label,
            Style::new().fg(ACCENT).add_modifier(Modifier::BOLD),
        ));
    let list = List::new(items).block(block);
    let mut state = ListState::default();
    if !app.visible_tracks.is_empty() {
        state.select(Some(app.selected_index));
    }
    f.render_stateful_widget(list, area, &mut state);
}

fn draw_library_switcher(f: &mut ratatui::Frame, app: &App, area: Rect) {
    let names = ["RECENT", "TRACKS", "ARTISTS"];
    let mut spans = Vec::new();
    for (i, name) in names.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled(" · ", Style::new().fg(DIM)));
        }
        let active = matches!(
            (app.selected_sidebar, i),
            (SidebarSection::RecentlyPlayed, 0)
                | (SidebarSection::TopTracks, 1)
                | (SidebarSection::TopArtists, 2)
        );
        spans.push(Span::styled(
            *name,
            if active {
                Style::new().fg(ACCENT).add_modifier(Modifier::BOLD)
            } else {
                Style::new().fg(DIM)
            },
        ));
    }
    spans.push(Span::styled("   ←→ switch", Style::new().fg(DIM)));
    f.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::new().bg(BG)),
        area,
    );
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
                    seekbar_line(&status, rows[1].width as usize),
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

fn seekbar_line(status: &crate::audio::AudioStatus, width: usize) -> Line<'static> {
    let pct = if status.total_secs > 0.0 {
        (status.elapsed_secs / status.total_secs).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let wave = motif::wave(
        pct,
        status.playing,
        width,
        status.total_secs,
        status.elapsed_secs,
    );
    Line::from(vec![
        Span::styled(wave, Style::new().fg(ACCENT)),
        Span::styled(
            format!("  vol {:>3}%", (status.volume * 100.0) as u32),
            Style::new().fg(DIM),
        ),
    ])
}

fn draw_spectrum(f: &mut ratatui::Frame, app: &App, area: Rect) {
    if !app.show_visualizer {
        return;
    }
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
    let hints = "space play/pause · n next · p prev · ←→ seek · ↑↓ lists · enter play · a queue · s shuffle · tab view · +− vol · f fetch · ? help · q home";
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(hints, Style::new().fg(DIM))))
            .style(Style::new().bg(BG)),
        area,
    );
}

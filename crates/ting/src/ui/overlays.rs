//! Overlays: the command palette (Ctrl+P) and the instant fuzzy search (/).
//! Both filter live as you type using the shared fuzzy matcher.
use crate::ui::{ACCENT, DIM};

use crate::app::App;
use crate::fuzzy::fuzzy_filter;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph};

/// Every action offered by the palette, in stable order.
pub const ACTIONS: &[&str] = &[
    "Play / pause",
    "Next track",
    "Previous track",
    "Shuffle queue",
    "Repeat: cycle off / one / all",
    "Mute / unmute",
    "Volume up",
    "Volume down",
    "Open player",
    "Open visualizers",
    "Open streaming",
    "Open discover",
    "Open settings",
    "Toggle spectrum strip",
    "Cycle visualizer",
    "Mini pill mode",
    "Desktop pill window",
    "Fetch a link",
    "Rescan library",
    "Queue panel",
    "Lyrics view",
    "Now playing",
    "Crossfade: off",
    "Crossfade: 2s",
    "Crossfade: 4s",
    "Crossfade: 8s",
    "Quality: auto",
    "Quality: hi",
    "Quality: balanced",
    "Sleep: 15 minutes",
    "Sleep off",
    "Speed up",
    "Speed down",
    "Cycle theme",
    "Cycle equalizer",
    "Look up lyrics again",
    "New playlist",
    "Help",
    "Back to home",
];

fn fit(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        let prefix: String = text
            .chars()
            .take(max.saturating_sub(1))
            .collect::<String>()
            .trim_end()
            .to_string();
        format!("{prefix}…")
    }
}

pub fn action_matches(query: &str, limit: usize) -> Vec<usize> {
    fuzzy_filter(query, ACTIONS.iter().copied(), limit)
}

pub fn draw_palette(f: &mut ratatui::Frame, app: &mut App) {
    // Match every command, then show a window around the selection with a
    // scroll note, so the box can size itself to what it actually shows.
    let hits = action_matches(&app.palette_query, ACTIONS.len());
    if app.palette_sel >= hits.len() {
        app.palette_sel = hits.len().saturating_sub(1);
    }
    let frame = f.area();
    let w = 64.min(frame.width.saturating_sub(4));
    // P2: the palette caps its window at half the frame so tall lists
    // never run the box to the screen floor, and its TOP docks on the
    // family band — where a compact box floats — growing downward.
    let visible = (frame.height.saturating_sub(10) as usize)
        .clamp(6, 16)
        .min(((frame.height / 2) as usize).saturating_sub(4).max(3))
        .min(hits.len().max(1));
    let start = app
        .palette_sel
        .saturating_add(1)
        .saturating_sub(visible)
        .min(hits.len().saturating_sub(visible));
    let shown = &hits[start..(start + visible).min(hits.len())];
    let h = (shown.len() as u16 + 5 + u16::from(start + visible < hits.len()))
        .min(frame.height.saturating_sub(2));
    let w64 = w;
    // Centre-line dock (Q1): the palette's middle rides the same line
    // up and down, never sinking alone toward the floor.
    // Centred on the whole frame, every tab: the box's middle sits on
    // the screen's middle row instead of docking on a tab-dependent band.
    let x = frame.x + frame.width.saturating_sub(w64) / 2;
    let y = (frame.y + frame.height.saturating_sub(h) / 2)
        .min(frame.bottom().saturating_sub(h))
        .max(frame.y);
    let area = Rect::new(x, y, w64, h);
    let mut lines = vec![
        Line::from(vec![
            Span::styled(" / ", Style::new().fg(ACCENT())),
            Span::styled(
                app.palette_query.clone(),
                Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
            ),
            Span::styled("▏", Style::new().fg(ACCENT())),
        ]),
        Line::from(Span::styled(
            format!("{} of {} commands", hits.len(), ACTIONS.len()),
            Style::new().fg(DIM()),
        )),
    ];
    if hits.is_empty() {
        lines.push(Line::from(Span::styled(
            " No matching command — keep typing or Esc to close",
            Style::new().fg(DIM()),
        )));
    }
    let inner_w = area.width.saturating_sub(4) as usize;
    for (row, idx) in shown.iter().enumerate() {
        let selected = start + row == app.palette_sel;
        let style = if selected {
            Style::new()
                .fg(Color::Black)
                .bg(ACCENT())
                .add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(Color::Gray)
        };
        let marker = if selected { " ▶ " } else { "   " };
        let text = fit(ACTIONS[*idx], inner_w.saturating_sub(4));
        // Pad the row to the full inner width so the selection band runs
        // edge to edge instead of stopping at the text.
        let pad = inner_w.saturating_sub(3 + text.chars().count());
        lines.push(Line::from(vec![
            Span::styled(marker, style),
            Span::styled(format!("{text}{}", " ".repeat(pad)), style),
        ]));
    }
    if start + visible < hits.len() {
        lines.push(Line::from(Span::styled(
            format!("   ↓ {} more", hits.len() - start - visible),
            Style::new().fg(DIM()),
        )));
    }
    lines.push(Line::from(Span::styled(
        format!("  {}", crate::ui::footer_hint(app)),
        Style::new().fg(DIM()),
    )));
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(ACCENT()))
        .title(" Commands ")
        .style(Style::new().bg(Color::Rgb(24, 26, 38)));
    crate::ui::dim_backdrop(f);
    f.render_widget(Clear, area);
    f.render_widget(Paragraph::new(lines).block(block), area);
}

/// Search box sized to its lines and anchored on the same band as every
/// other floating box (H8): a third of the free rows above it.
pub fn search_rect(area: Rect, line_count: usize) -> Rect {
    let w = 72.min(area.width);
    let h = (line_count as u16 + 2)
        .min(area.height.saturating_sub(2))
        .max(5);
    let x = area.x + (area.width.saturating_sub(w)) / 2;
    let y = area.y + (area.height.saturating_sub(h)) / 3;
    Rect::new(x, y, w, h)
}
pub fn draw_search(f: &mut ratatui::Frame, app: &mut App) {
    let mut area = search_rect(f.area(), 5);
    // One combined row set across everything ting knows: tracks, playlists,
    // and commands. Each row knows what it is so Enter does the right thing.
    #[derive(Clone)]
    enum Hit {
        Track(ting_core::Track),
        Playlist(String),
        Command(String),
        Album(String),
        Artist(String),
    }

    let lib = app.library.read();
    // Include artist and album in each track's searchable text so one
    // query finds songs by any of the three, live as you type.
    let track_labels: Vec<String> = lib
        .tracks
        .iter()
        .map(|t| {
            format!(
                "{} — {} — {}",
                t.title,
                if t.artist.is_empty() {
                    "—"
                } else {
                    &t.artist
                },
                if t.album.is_empty() { "—" } else { &t.album }
            )
        })
        .collect();
    let mut albums: Vec<String> = lib
        .tracks
        .iter()
        .map(|t| t.album.clone())
        .filter(|a| !a.is_empty() && a != "Local files")
        .collect();
    albums.sort();
    albums.dedup();
    let mut artists: Vec<String> = lib
        .tracks
        .iter()
        .map(|t| t.artist.clone())
        .filter(|a| !a.is_empty() && a != "Unknown artist")
        .collect();
    artists.sort();
    artists.dedup();
    drop(lib);

    let playlist_names = app.playlists.read().names();
    let playlist_labels: Vec<String> = playlist_names
        .iter()
        .map(|n| format!("{n} — playlist"))
        .collect();
    let commands: Vec<String> = ACTIONS.iter().map(|a| a.to_string()).collect();

    let empty_query = app.search_query.trim().is_empty();
    let budget = area.height as usize - 6;
    let take_tracks = budget;
    let track_hits = if empty_query {
        Vec::new()
    } else {
        fuzzy_filter(
            &app.search_query,
            track_labels.iter().map(|s| s.as_str()),
            take_tracks,
        )
    };
    let playlist_hits = if empty_query {
        Vec::new()
    } else {
        fuzzy_filter(
            &app.search_query,
            playlist_labels.iter().map(|s| s.as_str()),
            3,
        )
    };
    let command_hits = if empty_query {
        Vec::new()
    } else {
        fuzzy_filter(&app.search_query, commands.iter().map(|s| s.as_str()), 3)
    };
    let album_hits = if empty_query {
        Vec::new()
    } else {
        fuzzy_filter(&app.search_query, albums.iter().map(|s| s.as_str()), 2)
    };
    let artist_hits = if empty_query {
        Vec::new()
    } else {
        fuzzy_filter(&app.search_query, artists.iter().map(|s| s.as_str()), 2)
    };

    let mut rows: Vec<Hit> = Vec::new();
    for i in track_hits {
        if let Some(t) = app.library.read().tracks.get(i).cloned() {
            rows.push(Hit::Track(t));
        }
    }
    for i in playlist_hits {
        if let Some(n) = playlist_names.get(i) {
            rows.push(Hit::Playlist(n.clone()));
        }
    }
    for i in command_hits {
        if let Some(c) = commands.get(i) {
            rows.push(Hit::Command(c.clone()));
        }
    }
    for i in album_hits {
        if let Some(name) = albums.get(i) {
            rows.push(Hit::Album(name.clone()));
        }
    }
    for i in artist_hits {
        if let Some(name) = artists.get(i) {
            rows.push(Hit::Artist(name.clone()));
        }
    }

    if app.search_sel >= rows.len() {
        app.search_sel = rows.len().saturating_sub(1);
    }
    // Keep the track list in the old field so Enter elsewhere still works.
    app.search_results = rows
        .iter()
        .filter_map(|h| match h {
            Hit::Track(t) => Some(t.clone()),
            _ => None,
        })
        .collect();
    app.search_kinds = rows
        .iter()
        .map(|h| match h {
            Hit::Track(_) => 0,
            Hit::Playlist(_) => 1,
            Hit::Command(_) => 2,
            Hit::Album(_) => 3,
            Hit::Artist(_) => 4,
        })
        .collect();
    app.search_labels = rows
        .iter()
        .map(|h| match h {
            Hit::Track(t) => t.title.clone(),
            Hit::Playlist(n) | Hit::Command(n) | Hit::Album(n) | Hit::Artist(n) => n.clone(),
        })
        .collect();

    let mut lines = vec![
        Line::from(vec![
            Span::styled(" / ", Style::new().fg(ACCENT())),
            Span::styled(
                app.search_query.clone(),
                Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
            ),
            Span::styled("▏", Style::new().fg(ACCENT())),
        ]),
        Line::from(Span::styled(
            // An empty query is an invitation, not a zero (P5); any
            // typed query reports its find count.
            if app.search_query.is_empty() {
                " searches your music, playlists and commands at once".to_string()
            } else {
                format!(
                    " {} result{}",
                    rows.len(),
                    if rows.len() == 1 { "" } else { "s" }
                )
            },
            Style::new().fg(DIM()),
        )),
    ];
    if rows.is_empty() && !app.search_query.is_empty() {
        lines.push(Line::from(Span::styled(
            format!(
                " nothing for “{}” yet — a few letters usually finds it",
                app.search_query
            ),
            Style::new().fg(DIM()),
        )));
    }
    app.search_rects.clear();
    for (i, hit) in rows.iter().enumerate() {
        app.search_rects.push(ratatui::layout::Rect::new(
            area.x + 1,
            area.y + 3 + i as u16,
            area.width.saturating_sub(2),
            1,
        ));
        let selected = i == app.search_sel;
        let style = if selected {
            Style::new()
                .fg(Color::Black)
                .bg(ACCENT())
                .add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(Color::Gray)
        };
        let (marker, text) = match hit {
            Hit::Track(t) => (
                "♪ ",
                fit(
                    &format!("{} — {}", t.title, t.artist),
                    (area.width as usize).saturating_sub(8),
                ),
            ),
            Hit::Playlist(n) => (
                "≡ ",
                fit(
                    &format!("{n} — playlist"),
                    (area.width as usize).saturating_sub(8),
                ),
            ),
            Hit::Command(c) => ("→ ", fit(c, (area.width as usize).saturating_sub(8))),
            Hit::Album(n) => (
                "▣ ",
                fit(
                    &format!("{n} — album"),
                    (area.width as usize).saturating_sub(8),
                ),
            ),
            Hit::Artist(n) => (
                "◉ ",
                fit(
                    &format!("{n} — artist"),
                    (area.width as usize).saturating_sub(8),
                ),
            ),
        };
        let inner_w = area.width.saturating_sub(4) as usize;
        let pad = inner_w.saturating_sub(3 + text.chars().count());
        lines.push(Line::from(vec![
            Span::styled(
                if selected {
                    " ▶ ".to_string()
                } else {
                    format!(" {marker}")
                },
                Style::new().fg(if selected { Color::Black } else { DIM() }),
            ),
            Span::styled(format!("{text}{}", " ".repeat(pad)), style),
        ]));
    }
    if let Some(last) = app.fetch_log.last() {
        let note = match last {
            crate::fetch::FetchEvent::Installing { pct } => format!(
                "setting up the download tool — {pct:.0}% (first run only)"
            ),
            crate::fetch::FetchEvent::Installed => {
                "the download tool is ready — fetching now".to_string()
            }
            crate::fetch::FetchEvent::Started { .. } => {
                "fetching now — your new track will appear in the library".to_string()
            }
            crate::fetch::FetchEvent::Progress { pct } => {
                format!("downloading… {pct:.0}%")
            }
            crate::fetch::FetchEvent::Failed { error, .. } => {
                crate::fetch::friendly_fetch_error(error)
            }
            crate::fetch::FetchEvent::Done { title, .. } => {
                format!("got “{title}” — press Esc and it's in your library")
            }
        };
        lines.push(Line::from(Span::styled(
            format!("  {note}"),
            Style::new().fg(DIM()),
        )));
    }
    lines.push(Line::from(Span::styled(
        format!("  {}", crate::ui::footer_hint(app)),
        Style::new().fg(DIM()),
    )));

    area = search_rect(f.area(), lines.len());
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(ACCENT()))
        .title(" Search ")
        .style(Style::new().bg(Color::Rgb(24, 26, 38)));
    crate::ui::dim_backdrop(f);
    f.render_widget(Clear, area);
    f.render_widget(Paragraph::new(lines).block(block), area);
}

fn overlay_rect(r: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(r.width);
    let h = h.min(r.height);
    let x = r.x + (r.width - w) / 2;
    // One anchor for every floating box (H8): a third of the free rows
    // sit above it — palette, search, chooser and prompts all dock on
    // the same visual band.
    let y = r.y + (r.height.saturating_sub(h)) / 3;
    Rect::new(x, y, w, h)
}

/// Pick an output device; Enter switches, Esc closes.
pub fn draw_device_chooser(f: &mut ratatui::Frame, app: &mut App) {
    if app.device_list.is_empty() {
        app.device_list = crate::audio::output_devices();
    }
    let frame = f.area();
    let content = app.device_list.len().max(1) + 2;
    let area = overlay_rect(
        frame,
        58.min(frame.width.saturating_sub(4)),
        (content as u16 + 2).min(frame.height.saturating_sub(2)),
    );
    if app.device_sel >= app.device_list.len() {
        app.device_sel = app.device_list.len().saturating_sub(1);
    }
    let mut lines = vec![Line::from(Span::styled(
        " Play through which device?",
        Style::new().fg(DIM()),
    ))];
    if app.device_list.is_empty() {
        lines.push(Line::from(Span::styled(
            "  No output devices found.",
            Style::new().fg(DIM()),
        )));
    }
    for (i, name) in app.device_list.iter().enumerate() {
        let selected = i == app.device_sel;
        let style = if selected {
            Style::new()
                .fg(ratatui::style::Color::Black)
                .bg(ACCENT())
                .add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(ratatui::style::Color::Gray)
        };
        lines.push(Line::from(Span::styled(
            format!("{}{}", if selected { "▶ " } else { "  " }, name),
            style,
        )));
    }
    lines.push(Line::from(Span::styled(
        format!("  {}", crate::ui::footer_hint(app)),
        Style::new().fg(DIM()),
    )));
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(ACCENT()))
        .title(" Output device ")
        .style(Style::new().bg(ratatui::style::Color::Rgb(24, 26, 38)));
    crate::ui::dim_backdrop(f);
    f.render_widget(Clear, area);
    f.render_widget(Paragraph::new(lines).block(block), area);
}

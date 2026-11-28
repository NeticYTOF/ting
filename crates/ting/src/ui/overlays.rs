//! Overlays: the command palette (Ctrl+P) and the instant fuzzy search (/).
//! Both filter live as you type using the shared fuzzy matcher.
use crate::ui::{ACCENT, BG, DIM};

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
    "Help",
    "Back to home",
    "Quit",
];

pub fn action_matches(query: &str, limit: usize) -> Vec<usize> {
    fuzzy_filter(query, ACTIONS.iter().copied(), limit)
}

pub fn draw_palette(f: &mut ratatui::Frame, app: &mut App) {
    let area = overlay_rect(f.area(), 56.min(f.area().width), 16);
    let hits = action_matches(&app.palette_query, area.height as usize - 3);
    if app.palette_sel >= hits.len() {
        app.palette_sel = hits.len().saturating_sub(1);
    }
    let mut lines = vec![Line::from(vec![
        Span::styled(" / ", Style::new().fg(ACCENT())),
        Span::styled(
            app.palette_query.clone(),
            Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
        ),
        Span::styled("▏", Style::new().fg(ACCENT())),
    ])];
    if hits.is_empty() {
        lines.push(Line::from(Span::styled(
            "  No matching command — keep typing or Esc to close",
            Style::new().fg(DIM()),
        )));
    }
    for (row, idx) in hits.iter().enumerate() {
        let selected = row == app.palette_sel;
        let style = if selected {
            Style::new()
                .fg(Color::Black)
                .bg(ACCENT())
                .add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(Color::Gray)
        };
        lines.push(Line::from(Span::styled(ACTIONS[*idx].to_string(), style)));
    }
    lines.push(Line::from(Span::styled(
        " ↑↓ choose · ENTER run · Esc close",
        Style::new().fg(DIM()),
    )));
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(ACCENT()))
        .title(" Commands ")
        .style(Style::new().bg(Color::Rgb(24, 26, 38)));
    f.render_widget(Clear, area);
    f.render_widget(Paragraph::new(lines).block(block), area);
}

pub fn draw_search(f: &mut ratatui::Frame, app: &mut App) {
    let area = overlay_rect(f.area(), 62.min(f.area().width), 18);
    let lib = app.library.read();
    let labels: Vec<String> = lib
        .tracks
        .iter()
        .map(|t| format!("{} — {}", t.title, t.artist))
        .collect();
    let hits = fuzzy_filter(
        &app.search_query,
        labels.iter().map(|s| s.as_str()),
        area.height as usize - 3,
    );
    // Materialize the actual Track rows for the hits.
    let results: Vec<ting_core::Track> = hits
        .iter()
        .filter_map(|i| lib.tracks.get(*i).cloned())
        .collect();
    drop(lib);
    app.search_results = results;
    if app.search_sel >= app.search_results.len() {
        app.search_sel = app.search_results.len().saturating_sub(1);
    }

    let mut lines = vec![Line::from(vec![
        Span::styled(" / ", Style::new().fg(ACCENT())),
        Span::styled(
            app.search_query.clone(),
            Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
        ),
        Span::styled("▏", Style::new().fg(ACCENT())),
    ])];
    if app.search_results.is_empty() {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            if app.search_query.is_empty() {
                "start typing — every track, artist and album is one keystroke away".to_string()
            } else {
                format!(
                    "nothing for “{}” yet — a few letters usually finds it",
                    app.search_query
                )
            },
            Style::new().fg(DIM()),
        )));
    }
    for (i, t) in app.search_results.iter().enumerate() {
        let selected = i == app.search_sel;
        let style = if selected {
            Style::new()
                .fg(Color::Black)
                .bg(ACCENT())
                .add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(Color::Gray)
        };
        lines.push(Line::from(vec![
            Span::styled(
                if selected { "▶ " } else { "♪ " },
                Style::new().fg(if selected { Color::Black } else { DIM() }),
            ),
            Span::styled(format!("{} — {}", t.title, t.artist), style),
        ]));
    }
    lines.push(Line::from(Span::styled(
        " ↑↓ choose · ENTER play · a queue · Esc close",
        Style::new().fg(DIM()),
    )));
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(ACCENT()))
        .title(" Search ")
        .style(Style::new().bg(Color::Rgb(24, 26, 38)));
    f.render_widget(Clear, area);
    f.render_widget(Paragraph::new(lines).block(block), area);
    let _ = BG();
}

fn overlay_rect(r: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(r.width);
    let h = h.min(r.height);
    let x = r.x + (r.width - w) / 2;
    let y = r.y + (r.height.saturating_sub(h)) / 4;
    Rect::new(x, y, w, h)
}

/// Pick an output device; Enter switches, Esc closes.
pub fn draw_device_chooser(f: &mut ratatui::Frame, app: &mut App) {
    let area = overlay_rect(f.area(), 58.min(f.area().width), 16);
    if app.device_list.is_empty() {
        app.device_list = crate::audio::output_devices();
    }
    if app.device_sel >= app.device_list.len() {
        app.device_sel = app.device_list.len().saturating_sub(1);
    }
    let mut lines = vec![Line::from(Span::styled(
        "Play through which device?",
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
        " ↑↓ choose · ENTER switch · Esc close",
        Style::new().fg(DIM()),
    )));
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(ACCENT()))
        .title(" Output device ")
        .style(Style::new().bg(ratatui::style::Color::Rgb(24, 26, 38)));
    f.render_widget(Clear, area);
    f.render_widget(Paragraph::new(lines).block(block), area);
}

//! Playlist prompt: name a new playlist or add a track to an existing one.
//! One overlay handles create / rename text entry and target choosing.
use crate::ui::{ACCENT, DIM};

use crate::app::{App, PlaylistPrompt};
use crate::fuzzy::fuzzy_filter;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph};

pub fn draw(f: &mut ratatui::Frame, app: &mut App) {
    let Some(prompt) = app.playlist_prompt.clone() else {
        return;
    };
    let box_w = 54.min(f.area().width.saturating_sub(4));
    let mut lines = Vec::new();
    match prompt {
        PlaylistPrompt::Name(action, text) => {
            let is_queue = action.starts_with("queue\t");
            let title = if is_queue {
                " Save queue as playlist "
            } else if action == "create" {
                " New playlist "
            } else {
                " Rename playlist "
            };
            let label = if is_queue {
                "Name a playlist to save this queue into (ENTER saves, Esc cancels): "
            } else if action == "create" {
                "Name your new playlist (ENTER saves, Esc cancels): "
            } else {
                "Rename this playlist (ENTER saves, Esc cancels): "
            };
            // The enter glyph rides the label's last word — a corner
            // hint, never a stray mark floating in dead space.
            lines.push(Line::from(Span::styled(
                format!(" {} ↵", label.trim_end_matches(':')),
                Style::new().fg(DIM()),
            )));
            lines.push(Line::from(vec![
                Span::styled(" > ", Style::new().fg(ACCENT())),
                Span::styled(
                    text,
                    Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
                ),
            ]));
            let area = overlay_rect(
                f.area(),
                box_w,
                (lines.len() as u16 + 2).min(f.area().height.saturating_sub(2)),
            );
            let block = Block::new()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::new().fg(ACCENT()))
                .title(title)
                .style(Style::new().bg(Color::Rgb(24, 26, 38)));
            crate::ui::dim_backdrop(f);
            f.render_widget(Clear, area);
            f.render_widget(Paragraph::new(lines).block(block), area);
        }
        PlaylistPrompt::Choose(track) => {
            let names = app.playlists.read().names();
            let hits = fuzzy_filter(&app.search_query, names.iter().map(|s| s.as_str()), 8);
            lines.push(Line::from(vec![
                Span::styled(
                    " Add ",
                    Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
                ),
                Span::styled(track.title.clone(), Style::new().fg(ACCENT())),
                Span::styled(
                    " to:",
                    Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
                ),
            ]));
            if hits.is_empty() {
                lines.push(Line::from(Span::styled(
                    "  No playlists yet — press N to name a new one",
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
                let marker = if selected { " ▶ " } else { "   " };
                lines.push(Line::from(vec![
                    Span::styled(marker, style),
                    Span::styled(names[*idx].clone(), style),
                ]));
            }
            lines.push(Line::from(Span::styled(
                " ENTER add · N new · Esc close",
                Style::new().fg(DIM()),
            )));
            let area = overlay_rect(
                f.area(),
                box_w,
                (lines.len() as u16 + 2).min(f.area().height.saturating_sub(2)),
            );
            let block = Block::new()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::new().fg(ACCENT()))
                .title(" Playlists ")
                .style(Style::new().bg(Color::Rgb(24, 26, 38)));
            crate::ui::dim_backdrop(f);
            f.render_widget(Clear, area);
            f.render_widget(Paragraph::new(lines).block(block), area);
        }
    }
}

fn overlay_rect(r: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(r.width);
    let h = h.min(r.height);
    let x = r.x + (r.width - w) / 2;
    // Same anchor as every other floating box (H8): a third of the
    // free rows above, never a fourth.
    let y = r.y + (r.height.saturating_sub(h)) / 3;
    Rect::new(x, y, w, h)
}

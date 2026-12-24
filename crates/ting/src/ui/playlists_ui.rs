//! Playlist box: name a new playlist or add a track to an existing one.
//! One box handles create / rename text entry and choosing a target.

use crate::app::{App, PlaylistPrompt};
use crate::fuzzy::fuzzy_filter;
use crate::ui::fx::Hit;
use crate::ui::look::{fit, put, Palette};
use crate::ui::overlays::{pick_rows, PickRow};
use crate::ui::{center_rect, motif, open_box, put_field};
use ratatui::layout::Rect;
use ratatui::style::Style;

pub fn draw(f: &mut ratatui::Frame, app: &mut App) {
    let Some(prompt) = app.playlist_prompt.clone() else {
        return;
    };
    let w = 54.min(f.area().width.saturating_sub(4));
    let p = Palette::now();
    match prompt {
        PlaylistPrompt::Name(action, text) => {
            let (title, label) = if action.starts_with("queue\t") {
                (" Save queue as playlist ", "Name a playlist to save the queue ↵")
            } else if action.starts_with("with\t") {
                (" New playlist ", "Name it — the track goes straight in ↵")
            } else if action == "create" {
                (" New playlist ", "Name your new playlist ↵")
            } else {
                (" Rename playlist ", "Rename this playlist ↵")
            };
            let area = center_rect(f.area(), w, 4);
            let inner = open_box(f, app, area, title);
            let room = inner.width.saturating_sub(2) as usize;
            let buf = f.buffer_mut();
            put(buf, inner.x + 1, inner.y, room, label, p.quiet());
            put(buf, inner.x + 1, inner.y + 1, 1, "▸", Style::new().fg(p.accent));
            let at = (inner.x + 3, inner.y + 1);
            put_field(buf, at, room.saturating_sub(2), &text, true, &p);
        }
        PlaylistPrompt::Choose(track) => {
            let counts = app.playlists.read().with_counts();
            let names: Vec<&str> = counts.iter().map(|(n, _)| n.as_str()).collect();
            let hits = fuzzy_filter(&app.search_query, names, 8);
            app.palette_sel = app.palette_sel.min(hits.len().saturating_sub(1));
            let area = center_rect(f.area(), w, hits.len().max(1) as u16 + 4);
            let inner = open_box(f, app, area, " Playlists ");
            let room = inner.width.saturating_sub(2) as usize;
            let title = format!("Add {} to:", fit(&track.title, room.saturating_sub(8)));
            put(f.buffer_mut(), inner.x + 1, inner.y, room, &title, p.plain());
            if hits.is_empty() {
                let text = "No playlists yet — press N to name a new one";
                let y = inner.y + 1;
                put(f.buffer_mut(), inner.x + 1, y, room, &fit(text, room), p.quiet());
            }
            let labels: Vec<(String, String)> = hits
                .iter()
                .map(|i| {
                    let (name, n) = &counts[*i];
                    (name.clone(), format!("{n} track{}", if *n == 1 { "" } else { "s" }))
                })
                .collect();
            let list = Rect::new(inner.x, inner.y + 1, inner.width, hits.len() as u16);
            let rows = labels.iter().map(|(name, n)| PickRow {
                mark: "≡",
                text: name.clone(),
                kind: n,
            });
            let sel = app.palette_sel;
            pick_rows(f, app, list, 0, sel, rows, Hit::PlaylistRow);
            let y = inner.bottom().saturating_sub(1);
            let keys = Rect::new(inner.x + 1, y, room as u16, 1);
            let mut hint = "ENTER add · N new · R rename · D delete · Esc close";
            if crate::ui::cells(hint) > room {
                hint = "ENTER add · N new · Esc close";
            }
            motif::hint_line(f.buffer_mut(), keys, hint, &p);
        }
    }
}

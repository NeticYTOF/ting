//! Album-art panel: ting calls the configured art CLI (default: ting-art)
//! and caches its output lines, refreshing whenever the track changes.
use crate::ui::{ACCENT, DIM};

use crate::app::App;
use parking_lot::RwLock;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use std::sync::Arc;

/// Last rendered art lines shared with the spawned refresh task.
pub struct ArtState {
    pub lines: RwLock<Vec<String>>,
    pub for_track: RwLock<Option<String>>,
}

impl ArtState {
    pub fn shared() -> Arc<Self> {
        Arc::new(Self {
            lines: RwLock::new(Vec::new()),
            for_track: RwLock::new(None),
        })
    }
}

pub fn draw_art(f: &mut ratatui::Frame, app: &mut App, area: Rect) {
    let block = Block::new()
        .borders(Borders::ALL)
        .border_style(Style::new().fg(DIM()))
        .title(Span::styled(" ALBUM ART ", Style::new().fg(ACCENT())));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let status = app.audio_status.borrow().clone();
    let Some(track) = status.now_playing else {
        f.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(
                    "▟▙ cover art shows here",
                    Style::new().fg(ACCENT()),
                )),
                Line::from(Span::styled(
                    "play a track and ting renders its artwork",
                    Style::new().fg(DIM()),
                )),
                Line::from(""),
                Line::from(Span::styled(
                    "art comes from the ting-art CLI",
                    Style::new().fg(DIM()),
                )),
            ])
            .style(Style::new().bg(crate::ui::BG())),
            inner,
        );
        return;
    };

    let want_cols = inner.width.saturating_sub(2).min(60);
    let want_rows = inner.height.min(28);
    // Kick a refresh when the track or the panel size changed.
    let needs_refresh = app.art_track_id.as_deref() != Some(track.id.as_str())
        || app.art_cols != want_cols
        || app.art_rows != want_rows;
    if needs_refresh {
        app.art_track_id = Some(track.id.clone());
        app.art_cols = want_cols;
        app.art_rows = want_rows;
        spawn_refresh(app, &track, want_cols, want_rows);
    }

    let lines = app.art_state.lines.read().clone();
    // While the first render for this track is in flight, show a hint.
    if lines.is_empty() {
        f.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(" · · · ", Style::new().fg(ACCENT()))),
                Line::from(Span::styled("drawing artwork", Style::new().fg(DIM()))),
            ])
            .style(Style::new().bg(crate::ui::BG())),
            inner,
        );
        return;
    }
    let art: Vec<Line> = lines
        .iter()
        .take(inner.height as usize)
        .map(|l| ansi_line(l))
        .collect();
    let para = Paragraph::new(art).style(Style::new().bg(crate::ui::BG()));
    f.render_widget(para, inner);
}

/// Convert the art CLI's SGR sequence stream into styled spans.
/// ting-art emits `ESC[38;2;r;g;b;48;2;r;g;bm` + glyph + `ESC[0m` cells.
pub fn ansi_line(raw: &str) -> Line<'static> {
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut fg: Option<ratatui::style::Color> = None;
    let mut bg: Option<ratatui::style::Color> = None;
    let mut text = String::new();
    let mut rest = raw;
    while let Some(start) = rest.find('\x1b') {
        let (before, after) = rest.split_at(start);
        if !before.is_empty() {
            // The glyphs before the next escape must survive into the span.
            text.push_str(before);
            spans.push(make_span(&mut text, fg, bg));
        }
        rest = &after[1..];
        if !rest.starts_with('[') {
            text.push_str(rest);
            spans.push(make_span(&mut text, fg, bg));
            break;
        }
        let Some(end) = rest.find('m') else {
            text.push_str(rest);
            spans.push(make_span(&mut text, fg, bg));
            break;
        };
        let params = &rest[1..end];
        rest = &rest[end + 1..];
        if params == "0" {
            fg = None;
            bg = None;
        } else {
            apply_sgr(params, &mut fg, &mut bg);
        }
    }
    if !rest.is_empty() {
        text.push_str(rest);
        spans.push(make_span(&mut text, fg, bg));
    }
    Line::from(spans)
}

fn apply_sgr(
    params: &str,
    fg: &mut Option<ratatui::style::Color>,
    bg: &mut Option<ratatui::style::Color>,
) {
    let nums: Vec<u32> = params.split(';').filter_map(|p| p.parse().ok()).collect();
    let mut i = 0;
    while i < nums.len() {
        match nums[i] {
            38 if i + 3 < nums.len() && nums[i + 1] == 2 => {
                *fg = Some(ratatui::style::Color::Rgb(
                    nums[i + 2] as u8,
                    nums[i + 3] as u8,
                    *nums.get(i + 4).unwrap_or(&0) as u8,
                ));
                i += 5;
            }
            48 if i + 3 < nums.len() && nums[i + 1] == 2 => {
                *bg = Some(ratatui::style::Color::Rgb(
                    nums[i + 2] as u8,
                    nums[i + 3] as u8,
                    *nums.get(i + 4).unwrap_or(&0) as u8,
                ));
                i += 5;
            }
            _ => i += 1,
        }
    }
}

fn make_span(
    text: &mut String,
    fg: Option<ratatui::style::Color>,
    bg: Option<ratatui::style::Color>,
) -> Span<'static> {
    let content = std::mem::take(text);
    let mut style = ratatui::style::Style::new();
    if let Some(c) = fg {
        style = style.fg(c);
    }
    if let Some(c) = bg {
        style = style.bg(c);
    }
    Span::styled(content, style)
}

fn spawn_refresh(app: &App, track: &ting_core::Track, cols: u16, rows: u16) {
    let state = app.art_state.clone();
    let id = track.id.clone();
    let art_path = track
        .art_path
        .clone()
        .or_else(|| track.path.as_ref().map(|p| p.to_string_lossy().to_string()));
    let art_cli = app
        .settings
        .art_cli
        .clone()
        .unwrap_or_else(|| std::path::PathBuf::from("ting-art"));
    tokio::spawn(async move {
        let Some(path) = art_path else {
            state.lines.write().clear();
            *state.for_track.write() = Some(id);
            return;
        };
        let out = tokio::process::Command::new(&art_cli)
            .arg("--path")
            .arg(&path)
            .arg("--cols")
            .arg(cols.to_string())
            .arg("--rows")
            .arg(rows.to_string())
            .output()
            .await;
        let mut lines = state.lines.write();
        *state.for_track.write() = Some(id);
        match out {
            Ok(o) if o.status.success() => {
                *lines = String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .map(|l| l.to_string())
                    .collect();
            }
            _ => lines.clear(),
        }
    });
}

//! Album-art panel: ting calls the configured art CLI (default: ting-art)
//! and caches its output lines, refreshing whenever the track changes.

use crate::app::App;
use crate::ui::{ACCENT, DIM};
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
        .border_style(Style::new().fg(DIM))
        .title(Span::styled(" ALBUM ART ", Style::new().fg(ACCENT)));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let status = app.audio_status.borrow().clone();
    let Some(track) = status.now_playing else {
        f.render_widget(
            Paragraph::new("No art yet — play something to see its cover here.")
                .style(Style::new().fg(DIM)),
            inner,
        );
        return;
    };

    // Kick a refresh when the track changed and not already in-flight.
    if app.last_track_id.as_deref() != Some(track.id.as_str()) {
        app.last_track_id = Some(track.id.clone());
        spawn_refresh(app, &track);
    }

    let lines = app.art_state.lines.read().clone();
    let art: Vec<Line> = lines
        .iter()
        .take(inner.height as usize)
        .map(|l| Line::from(l.as_str()))
        .collect();
    let para = Paragraph::new(art).style(Style::new().bg(crate::ui::BG));
    f.render_widget(para, inner);
}

fn spawn_refresh(app: &App, track: &ting_core::Track) {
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
    let (cols, rows) = ArtDims::for_area(18, 10);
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

struct ArtDims;
impl ArtDims {
    fn for_area(cols: u16, rows: u16) -> (u16, u16) {
        (cols, rows)
    }
}

trait ArtStateExt {
    fn clone_art(&self) -> Arc<ArtState>;
}
impl ArtStateExt for App {
    fn clone_art(&self) -> Arc<ArtState> {
        self.art_state.clone()
    }
}

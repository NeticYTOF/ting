//! Mini pill mode: a collapsed one-line player parked in a screen corner.
//! True-black background, tiny cover glyphs at one end, a live spectrum
//! strip in the middle, inline controls. The corner choice persists.

use crate::app::App;
use crate::ui::{ACCENT, DIM};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};

pub const PILL_HEIGHT: u16 = 3;
pub const PILL_WIDTH: u16 = 64;

/// Compute the pill rect for a corner name inside the full screen.
pub fn pill_rect(screen: Rect, corner: &str) -> Rect {
    let w = PILL_WIDTH.min(screen.width);
    let h = PILL_HEIGHT.min(screen.height);
    let x = match corner {
        c if c.ends_with("left") => screen.x,
        _ => screen.right().saturating_sub(w),
    };
    let y = match corner {
        c if c.starts_with("top") => screen.y,
        _ => screen.bottom().saturating_sub(h),
    };
    Rect::new(x, y, w, h)
}

/// Cycle corner clockwise: tl -> tr -> br -> bl -> tl.
pub fn next_corner(current: &str) -> &'static str {
    match current {
        "top-left" => "top-right",
        "top-right" => "bottom-right",
        "bottom-right" => "bottom-left",
        _ => "top-left",
    }
}

pub fn draw(f: &mut ratatui::Frame, app: &App) {
    let screen = f.area();
    let rect = pill_rect(screen, &app.settings.pill.corner);
    f.render_widget(Clear, rect);
    let status = app.audio_status.borrow().clone();

    // Row 0: cover glyph + title + controls.
    let title = status
        .now_playing
        .as_ref()
        .map(|t| t.title.clone())
        .unwrap_or_else(|| "Nothing playing".into());
    let artist = status
        .now_playing
        .as_ref()
        .map(|t| t.artist.clone())
        .unwrap_or_default();
    let controls = if status.playing { "⏸" } else { "▶" };
    let row0 = Line::from(vec![
        Span::styled(" ▟▙ ", Style::new().fg(ACCENT)),
        Span::styled(
            title,
            Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!(" — {artist}"), Style::new().fg(DIM)),
        Span::styled(format!("   {controls}  ⏭  ⏹",), Style::new().fg(ACCENT)),
    ]);

    // Row 1: live spectrum strip between dotted rails.
    let strip = spectrum_strip(
        &status,
        rect.width.saturating_sub(4) as usize,
        status.playing,
    );
    let row1 = Line::from(vec![
        Span::styled(" ·", Style::new().fg(DIM)),
        Span::styled(strip, Style::new().fg(ACCENT)),
        Span::styled("· ", Style::new().fg(DIM)),
    ]);

    // Row 2: hints.
    let row2 = Line::from(Span::styled(
        " m expand · , . corner · q quit",
        Style::new().fg(DIM),
    ));

    let para = Paragraph::new(vec![row0, row1, row2]).style(Style::new().bg(Color::Black));
    f.render_widget(para, rect);
}

/// Mini spectrum: single line of half-block glyphs driven by band levels.
fn spectrum_strip(status: &crate::audio::AudioStatus, width: usize, playing: bool) -> String {
    let chars = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let mut out = String::with_capacity(width);
    if status.spectrum.iter().all(|b| *b == 0.0) || !playing {
        // Idle pattern keeps the pill alive without audio.
        for i in 0..width {
            let lvl = ((i * 7) / width.max(1)) % 2;
            out.push(chars[lvl]);
        }
        return out;
    }
    for i in 0..width {
        let band = (i * status.spectrum.len()) / width.max(1);
        let lvl = (status.spectrum[band.min(31)] * 7.0).round() as usize;
        out.push(chars[lvl.min(7)]);
    }
    out
}

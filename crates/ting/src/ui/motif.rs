//! Shared visual motif: glyph pills, dotted progress, glyph separators.
//! Every screen uses these so the app reads as one piece.

use crate::ui::{ACCENT, BG, DIM};
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

pub fn pills(selected: usize) -> Line<'static> {
    let labels = ["PLAYER", "VISUALIZERS", "STREAMING", "SETTINGS"];
    let mut spans = Vec::new();
    for (i, label) in labels.iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw("  "));
        }
        let style = if i == selected {
            Style::new()
                .fg(ratatui::style::Color::Black)
                .bg(ACCENT)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(DIM)
        };
        spans.push(Span::styled(format!("[{label}]"), style));
    }
    Line::from(spans)
}

pub fn header(f: &mut ratatui::Frame, area: Rect, _selected_pill: usize, screen: &str) {
    let left = Line::from(vec![
        Span::styled("  ▛▀▖ ", Style::new().fg(ACCENT)),
        Span::styled("ting", Style::new().fg(ACCENT).add_modifier(Modifier::BOLD)),
        Span::styled("  ·  ", Style::new().fg(DIM)),
        Span::styled(screen, Style::new().fg(DIM)),
    ]);
    f.render_widget(Paragraph::new(left).style(Style::new().bg(BG)), area);
}

pub fn header_right(f: &mut ratatui::Frame, area: Rect, text: &str) {
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(text, Style::new().fg(DIM))))
            .alignment(Alignment::Right)
            .style(Style::new().bg(BG)),
        area,
    );
}

/// Dotted/braille waveform progress line used on every screen.
pub fn wave(pct: f64, playing: bool, width: usize, total_secs: f64, elapsed_secs: f64) -> String {
    use ting_core::format_mmss;
    let width = width.saturating_sub(16).max(4);
    let filled = ((width as f64) * pct.clamp(0.0, 1.0)).floor() as usize;
    let mut dots = String::with_capacity(width * 4);
    for i in 0..width {
        if i < filled {
            dots.push(if playing { '⣿' } else { '⠶' });
        } else if i == filled && pct > 0.0 {
            dots.push('⠿');
        } else {
            dots.push('⠄');
        }
    }
    let elapsed = if total_secs > 0.0 {
        format_mmss(elapsed_secs)
    } else {
        "--:--".into()
    };
    let total = if total_secs > 0.0 {
        format_mmss(total_secs)
    } else {
        "--:--".into()
    };
    format!(" {elapsed} {dots} {total} ")
}

pub fn dotted_rule(width: usize, label: &str) -> Line<'static> {
    let used = label.chars().count() + 2;
    let n = width.saturating_sub(used);
    Line::from(vec![
        Span::styled(format!(" {label} "), Style::new().fg(ACCENT)),
        Span::styled("·".repeat(n), Style::new().fg(DIM)),
    ])
}

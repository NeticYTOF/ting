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
                .bg(ACCENT())
                .add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(DIM())
        };
        spans.push(Span::styled(format!("[{label}]"), style));
    }
    Line::from(spans)
}

pub fn header(f: &mut ratatui::Frame, area: Rect, _selected_pill: usize, screen: &str) {
    let left = Line::from(vec![
        Span::styled("  ▛▀▖ ", Style::new().fg(ACCENT())),
        Span::styled(
            "ting",
            Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
        ),
        Span::styled("  ·  ", Style::new().fg(DIM())),
        Span::styled(screen, Style::new().fg(DIM())),
    ]);
    f.render_widget(Paragraph::new(left).style(Style::new().bg(BG())), area);
}

pub fn header_right(f: &mut ratatui::Frame, area: Rect, text: &str) {
    // Reserve the last screen columns: flush-right text reads as cut off.
    let inset = Rect::new(area.x, area.y, area.width.saturating_sub(3), area.height);
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(text, Style::new().fg(DIM()))))
            .alignment(Alignment::Right)
            .style(Style::new().bg(BG())),
        inset,
    );
}

/// Dotted/braille waveform progress line used on every screen.
///
/// Delights baked in: the playhead breathes when paused, grows a rounded
/// cap when playing, and the tail dimples gently so the line never sits
/// perfectly still. Time labels ride the ends.
pub fn wave(pct: f64, playing: bool, width: usize, total_secs: f64, elapsed_secs: f64) -> String {
    use ting_core::format_mmss;
    let width = width.saturating_sub(22).max(4);
    // Sub-second pulse from the wall clock; ~1.2s cycle feels calm.
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f32())
        .unwrap_or(0.0);
    let pulse = ((t * std::f32::consts::TAU / 1.2).sin() + 1.0) * 0.5;
    // Smooth the fill: ease toward the target so manual seeks glide
    // instead of snapping across the bar.
    let eased = ease_toward(pct, t);
    let filled_f = (width as f64) * eased.clamp(0.0, 1.0);
    let filled = filled_f.floor() as usize;
    let mut dots = String::with_capacity(width * 4);
    for i in 0..width {
        let edge = (i == filled && pct > 0.0 && filled < width) || frac_near(filled_f, i as f64);
        if i < filled {
            // Body of the wave: dense while playing, hollow-ticked paused.
            dots.push(if playing { '⣿' } else { '⠶' });
        } else if edge {
            // Playhead: a live rounded cap that breathes with the pulse.
            let cap = if playing { "⣤⣦⣧" } else { "⠶⠷⠾" };
            let idx = (pulse * 2.999) as usize;
            dots.push(cap.chars().nth(idx).unwrap_or('⠿'));
        } else if i == width - 1 || i.saturating_sub(filled) < 3 {
            // Dimple the near tail so the line never looks frozen.
            dots.push(if pulse > 0.5 { '⠄' } else { '⠂' });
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
    let remaining = if total_secs > 0.0 {
        format!("-{}", format_mmss((total_secs - elapsed_secs).max(0.0)))
    } else {
        String::new()
    };
    format!(" {elapsed} {dots} {remaining} {total} ")
}

/// Two-keyframe ease between the last-second position and the current one,
/// driven by wall-clock time so every screen animates in lockstep.
fn ease_toward(target: f64, now_secs: f32) -> f64 {
    // Store per-process last values in once-locked cells; the progress bar
    // is redrawn far faster than a second, so a gentle exponential move
    // toward the target gives a glide without extra state plumbed around.
    use std::sync::atomic::{AtomicU64, Ordering};
    static LAST: AtomicU64 = AtomicU64::new(0);
    static LAST_T: AtomicU64 = AtomicU64::new(0);
    let bits = (target as f32).to_bits() as u64;
    let prev_bits = LAST.swap(bits, Ordering::Relaxed);
    let prev = f32::from_bits(prev_bits as u32) as f64;
    let prev_t = LAST_T.load(Ordering::Relaxed);
    let micros = (now_secs * 1_000_000.0) as u64;
    LAST_T.store(micros, Ordering::Relaxed);
    if prev_t == 0 || micros <= prev_t {
        return target;
    }
    // Time-based exponential glide: 90% closed within ~0.8s.
    let dt = (micros - prev_t) as f64 / 1_000_000.0;
    let k = 1.0 - (-dt / 0.35).exp();
    prev + (target - prev) * k
}

fn frac_near(filled: f64, i: f64) -> bool {
    (filled - i).abs() < 0.35
}

pub fn dotted_rule(width: usize, label: &str) -> Line<'static> {
    let used = label.chars().count() + 2;
    // End two cells short of the panel edge, the same inset the header
    // hints use, so the rule and the hints share one right margin.
    let n = width.saturating_sub(used + 4);
    Line::from(vec![
        Span::styled(format!(" {label} "), Style::new().fg(ACCENT())),
        Span::styled("·".repeat(n), Style::new().fg(DIM())),
    ])
}

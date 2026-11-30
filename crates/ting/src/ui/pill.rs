//! Mini pill mode: a collapsed one-line player parked in a screen corner.
//! True-black background, tiny cover glyphs at one end, a live spectrum
//! strip in the middle, inline controls. The corner choice persists.
use crate::ui::{ACCENT, DIM};

use crate::app::App;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};

pub const PILL_HEIGHT: u16 = 5;
pub const PILL_WIDTH: u16 = 64;

/// Compute the pill rect for a corner name inside the full screen.
pub fn pill_rect(screen: Rect, corner: &str) -> Rect {
    let w = PILL_WIDTH.min(screen.width.saturating_sub(4));
    let h = PILL_HEIGHT.min(screen.height);
    // Two cells of air from every screen edge, like every other panel.
    let x = match corner {
        c if c.ends_with("left") => screen.x + 2,
        _ => screen.right().saturating_sub(w + 2),
    };
    let y = match corner {
        c if c.starts_with("top") => screen.y + 2,
        _ => screen.bottom().saturating_sub(h + 2),
    };
    Rect::new(x, y, w, h)
}

pub fn draw(f: &mut ratatui::Frame, app: &App) {
    let screen = f.area();
    let rect = pill_rect(screen, &app.settings.pill.corner);
    // Erase the previous screen's glyphs outright: a background-only block
    // repaints colours but leaves old characters behind as stale fragments.
    // The cleared screen then takes the theme background and the pill the
    // panel background, so the box reads as a panel, not a black hole.
    f.render_widget(Clear, screen);
    f.render_widget(
        ratatui::widgets::Block::new().style(Style::new().bg(crate::ui::BG())),
        screen,
    );
    f.render_widget(Clear, rect);
    let status = app.audio_status.borrow().clone();

    let (title, artist) = match &status.now_playing {
        Some(t) => (t.title.clone(), t.artist.clone()),
        None => (
            "nothing playing yet".to_string(),
            "pick a track and it shows up here".into(),
        ),
    };
    let controls = if status.playing {
        "⏸ pause"
    } else {
        "▶ play"
    };
    // Budget the title + artist so the pair never runs into the box edge:
    // clip with an ellipsis at whatever width is left after the controls.
    let tail = format!("  {controls} · ⏭ next");
    let pair_budget =
        (rect.width as usize).saturating_sub(4 + tail.chars().count() + 1);
    let artist_budget = artist.chars().count().min(12).min(pair_budget / 3);
    let title_budget = pair_budget.saturating_sub(artist_budget + 3);
    let title = if title.chars().count() > title_budget {
        let keep: String = title
            .chars()
            .take(title_budget.saturating_sub(1))
            .collect();
        format!("{}…", keep.trim_end())
    } else {
        title
    };
    let artist = if artist.chars().count() > artist_budget {
        let keep: String = artist
            .chars()
            .take(artist_budget.saturating_sub(1))
            .collect();
        format!("{}…", keep.trim_end())
    } else {
        artist
    };
    let row0 = Line::from(vec![
        Span::styled(" ▟▙ ", Style::new().fg(ACCENT())),
        Span::styled(
            title,
            Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!(" — {artist}"), Style::new().fg(DIM())),
        Span::styled(tail, Style::new().fg(ACCENT())),
    ]);

    // Spectrum fills edge padding to edge padding: no stray marker dot,
    // no dead stub at the right end.
    let strip = spectrum_strip(
        &status,
        rect.width.saturating_sub(4) as usize,
        status.playing,
    );
    let row1 = Line::from(vec![
        Span::styled("  ", Style::new().fg(DIM())),
        Span::styled(strip, Style::new().fg(ACCENT())),
        Span::styled("  ", Style::new().fg(DIM())),
    ]);

    let hint = if app.pill_expanded {
        " e compact · SPACE pause · → skip · m expand all"
    } else {
        " m bring it all back · , . move · q done for now"
    };
    let max_hint = rect.width.saturating_sub(2) as usize;
    let hint: String = if hint.chars().count() > max_hint {
        hint.chars().take(max_hint.saturating_sub(1)).collect::<String>() + "…"
    } else {
        hint.to_string()
    };
    let row2 = Line::from(Span::styled(hint, Style::new().fg(DIM())));

    let para = Paragraph::new(vec![row0, row1, Line::from(""), row2, Line::from("")])
        .style(Style::new().bg(Color::Rgb(24, 26, 38)));
    f.render_widget(para, rect);
}

/// Mini spectrum: single line of half-block glyphs driven by band levels.
fn spectrum_strip(status: &crate::audio::AudioStatus, width: usize, playing: bool) -> String {
    let chars = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let mut out = String::with_capacity(width);
    if status.spectrum.iter().all(|b| *b == 0.0) || !playing {
        // Idle: a gentle breathing wave, not a flat dead line.
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f32())
            .unwrap_or(0.0);
        let breath = ((t * std::f32::consts::TAU / 6.0).sin() + 1.0) * 0.5; // 6s cycle
        for i in 0..width {
            let wave = ((i as f32 / width.max(1) as f32) * std::f32::consts::TAU).sin();
            let lvl = ((wave * 0.5 + 0.5) * (2.0 + breath * 3.0)).round() as usize;
            out.push(chars[lvl.min(7)]);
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

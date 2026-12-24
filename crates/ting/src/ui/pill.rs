//! Mini pill mode: a collapsed one-line player parked in a screen corner.
//! True-black background, tiny cover glyphs at one end, a live spectrum
//! strip in the middle, inline controls. The corner choice persists.
use crate::app::App;
use crate::ui::fx::Hit;
use crate::ui::look::{cells, mix, put, sample, Palette, EIGHTHS};
use crate::ui::player::clip_words;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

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

pub fn draw(f: &mut ratatui::Frame, app: &mut App) {
    let p = Palette::now();
    let rect = pill_rect(f.area(), &app.settings.pill.corner);
    if rect.width < 20 || rect.height < PILL_HEIGHT {
        return;
    }
    let status = app.audio_status.borrow().clone();
    let buf = f.buffer_mut();
    buf.set_style(rect, Style::new().bg(p.surface));
    let w = rect.width as usize;

    let (title, artist) = match &status.now_playing {
        Some(t) => (t.title.as_str(), t.artist.as_str()),
        None => ("nothing playing yet", "pick a track and it shows up here"),
    };
    // The pair never runs into the buttons: clipped between words at
    // whatever width is left.
    let play = if status.playing { "pause" } else { "play" };
    let tail_w = cells(play) + cells(" · next");
    let pair = w.saturating_sub(5 + tail_w + 4);
    let artist_w = cells(artist).min(20).min(pair / 3);
    let title = clip_words(title, pair.saturating_sub(artist_w + 3));
    let artist = clip_words(artist, artist_w);
    let y = rect.y;
    let bold = p.plain().add_modifier(Modifier::BOLD);
    let x = put(buf, rect.x + 1, y, 3, "▟▙ ", Style::new().fg(p.accent));
    let x = put(buf, x, y, w, &title, bold);
    put(buf, x, y, w, &format!(" — {artist}"), p.quiet());
    let accent = Style::new().fg(p.accent);
    let from = rect.right() - tail_w as u16 - 2;
    let x = put(buf, from, y, w, play, accent);
    app.fx.hits.push((Rect::new(from, y, x - from, 1), Hit::PlayPause));
    let x = put(buf, x, y, w, " · ", Style::new().fg(p.faint));
    let end = put(buf, x, y, w, "next", accent);
    app.fx.hits.push((Rect::new(x, y, end - x, 1), Hit::Next));

    // Spectrum from edge padding to edge padding, eased like the big one;
    // while nothing plays it breathes instead of lying flat.
    let n = w - 4;
    let clock = app.fx.clock();
    let (dt, still) = (app.fx.dt, app.settings.reduced_motion);
    app.fx.strip.step(n, dt, still, |i| {
        let x = i as f32 / n as f32;
        if status.playing {
            return ((sample(&status.spectrum, x) - 0.12) / 0.78).max(0.0);
        }
        let breath = (clock * std::f32::consts::TAU / 6.0).sin() * 0.5 + 0.5;
        ((x * std::f32::consts::TAU).sin() * 0.5 + 0.5) * (0.2 + breath * 0.25)
    });
    for (i, v) in app.fx.strip.levels.iter().enumerate() {
        let e = ((v * 7.0).round() as usize + 1).min(8);
        buf[(rect.x + 2 + i as u16, y + 1)]
            .set_symbol(EIGHTHS[e])
            .set_fg(p.sweep(i as f32 / n as f32));
    }

    // How far along, as a hairline under the bars.
    let done = if status.total_secs > 0.0 {
        (status.elapsed_secs / status.total_secs).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    for i in 0..n {
        let lit = (done * n as f32 - i as f32).clamp(0.0, 1.0);
        buf[(rect.x + 2 + i as u16, y + 2)]
            .set_symbol("─")
            .set_fg(mix(mix(p.surface, p.dim, 0.35), p.accent, lit));
    }

    let hint = if app.pill_expanded {
        "e compact · SPACE pause · → skip · m expand all"
    } else {
        "m bring it all back · , . move · q done for now"
    };
    let hint = clip_words(hint, w - 3);
    put(buf, rect.x + 1, y + 3, w - 2, &hint, p.quiet());
}

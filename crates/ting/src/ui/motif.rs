//! Shared motif: wordmark header, bracketed pills, rules and key hints.
//! Every screen uses these so the app reads as one piece.
use crate::app::{App, View};
use crate::ui::fx::Hit;
use crate::ui::look::{cells, fit, mix, panel, put, Palette};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

pub fn pills(selected: usize) -> Line<'static> {
    let p = Palette::now();
    let mut spans = Vec::new();
    for (i, label) in ["PLAYER", "SETTINGS"].iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw("  "));
        }
        let style = if i == selected { p.band(true) } else { p.quiet().bg(p.surface) };
        spans.push(Span::styled(format!(" {label} "), style));
    }
    Line::from(spans)
}

/// The screens in the top bar, in the order their number keys go.
pub const PLACES: [(&str, View); 4] = [
    ("Player", View::Player),
    ("Discover", View::Discover),
    ("Stats", View::Stats),
    ("Settings", View::Settings),
];

/// The top bar, the same on every screen: the wordmark and where you are
/// on the left, everywhere else you can go on the right.
pub fn header(f: &mut ratatui::Frame, app: &mut App, screen: &str) {
    let full = f.area();
    let bar = Rect::new(full.x, full.y, full.width, 1);
    let p = Palette::now();
    let buf = f.buffer_mut();
    panel(buf, bar, &p);
    // Places first: they decide how much is left for a long album name.
    let w: u16 = PLACES.iter().map(|(n, _)| cells(n) as u16 + 5).sum();
    let mut end = bar.right();
    if bar.width >= w + 28 {
        let mut x = bar.right() - w - 1;
        end = x;
        for (i, (name, view)) in PLACES.into_iter().enumerate() {
            let on = app.view == view;
            let (key, ink) = if on {
                let on = p.strong().bg(p.rest);
                (on, on)
            } else {
                (Style::new().fg(mix(p.dim, p.accent, 0.6)), p.quiet())
            };
            let from = x;
            x = put(buf, x, bar.y, 3, &format!(" {} ", i + 1), key);
            x = put(buf, x, bar.y, 20, &format!("{name} "), ink);
            app.fx.hit(Rect::new(from, bar.y, x - from, 1), Hit::Go(view));
            x += 1;
        }
    }
    let room = |x: u16| end.saturating_sub(x) as usize;
    let mark = Style::new().fg(p.accent);
    let x = put(buf, bar.x + 1, bar.y, room(bar.x + 1), "  ▛▀▖ ", mark);
    let x = put(buf, x, bar.y, room(x), "ting", mark.add_modifier(Modifier::BOLD));
    let x = put(buf, x, bar.y, room(x), "  ·  ", Style::new().fg(p.faint));
    let mut screen = screen.to_string();
    if let Some(d) = app.sleep_deadline {
        let secs = d.saturating_duration_since(std::time::Instant::now()).as_secs();
        if secs > 0 {
            screen.push_str(&format!("  ·  sleep {}:{:02}", secs / 60, secs % 60));
        }
    }
    put(buf, x, bar.y, room(x), &fit(&screen, room(x)), p.quiet());
}

/// `key what · key what`: the keys a shade louder than what they do.
pub fn hint_line(buf: &mut Buffer, area: Rect, hint: &str, p: &Palette) {
    let key = Style::new().fg(mix(p.dim, p.accent, 0.75));
    // A hint shows whole or not at all.
    let mut hint = hint;
    while cells(hint) > area.width as usize {
        match hint.rfind(" · ") {
            Some(cut) => hint = &hint[..cut],
            None => break,
        }
    }
    let hint = fit(hint, area.width as usize);
    let mut x = area.x;
    let many = hint.contains(" · ");
    for (i, part) in hint.split(" · ").enumerate() {
        let room = |x: u16| area.right().saturating_sub(x) as usize;
        if i > 0 {
            x = put(buf, x, area.y, room(x), " · ", Style::new().fg(p.faint));
        }
        let (k, what) = part.split_at(part.find(' ').unwrap_or(part.len()));
        x = put(buf, x, area.y, room(x), k, if many { key } else { p.quiet() });
        x = put(buf, x, area.y, room(x), what, p.quiet());
    }
}

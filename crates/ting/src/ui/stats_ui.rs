//! Listening stats: what you played, from the counts and history on this
//! machine. Bars keep the page in the app's design language.

use crate::app::App;
use crate::ui::look::{big, cells, column, eighths, fit, glow, mix, put, Palette, EIGHTHS};
use crate::ui::motif;
use crate::ui::player::plays_label;
use ratatui::layout::Rect;
use ratatui::style::Style;

/// Left-to-right eighth blocks, for bars that end mid-cell.
const SIDE: [&str; 8] = ["", "▏", "▎", "▍", "▌", "▋", "▊", "▉"];

pub fn draw(f: &mut ratatui::Frame, app: &mut App) {
    let full = f.area();
    let area = Rect::new(full.x + 1, full.y, full.width.saturating_sub(2), full.height);
    if area.height < 10 || area.width < 24 {
        return;
    }
    let p = Palette::now();
    motif::header(f, app, "LISTENING STATS");
    let keys = Rect::new(
        area.x + 2,
        area.y + crate::ui::look::foot(area.height),
        area.width.saturating_sub(4),
        1,
    );
    let note = "your listening history persists · ? help";
    put(f.buffer_mut(), keys.x, keys.y, keys.width as usize, note, p.quiet());

    // ---- figures from what is saved ----
    let lib = app.library.read();
    let mut tracks: Vec<(&str, &str, u32)> = Vec::new();
    let mut by_artist: std::collections::HashMap<&str, u32> = Default::default();
    let (mut plays, mut secs) = (0u32, 0.0f64);
    for t in &lib.tracks {
        let n = app.play_counts.get(&t.id).copied().unwrap_or(0);
        if n > 0 {
            plays += n;
            secs += t.duration_secs * n as f64;
            *by_artist.entry(&t.artist).or_insert(0) += n;
            tracks.push((&t.title, &t.artist, n));
        }
    }
    tracks.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(b.0)));
    let mut artists: Vec<(&str, u32)> = by_artist.into_iter().collect();
    artists.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let days = last_week(&app.scrobbles);

    let body = Rect::new(area.x, area.y + 2, area.width, area.height - 5);
    if body.width >= 90 && body.height >= 18 {
        let page = Page { plays, secs, days, artists, tracks };
        return draw_cards(f, body, &page, &p);
    }
    let w = 96.min(body.width.saturating_sub(8));
    // Lists share what the figures and headings leave, artists first.
    let fixed = 2 + 2 + 1 + 2 + 1;
    let room = (body.height as usize).saturating_sub(fixed);
    let n_artists = artists.len().clamp(1, 8).min((room / 2).max(1));
    let n_tracks = tracks.len().clamp(1, 10).min(room.saturating_sub(n_artists).max(1));
    let h = (fixed + n_artists + n_tracks) as u16;
    let x = body.x + (body.width - w) / 2;
    let mut y = body.y + body.height.saturating_sub(h) / 2;
    // The figures sit on one lit card.
    let card = Rect::new(x.saturating_sub(4), y.saturating_sub(1), w + 8, h + 2);
    glow(f.buffer_mut(), card.intersection(body), (0.05, 0.0), 0.2, &p);
    let w = w as usize;
    let buf = f.buffer_mut();
    let mut line = |y: &mut u16, parts: &[(&str, Style)]| {
        let mut at = x;
        if *y < body.bottom() {
            for (text, style) in parts {
                let left = (x + w as u16).saturating_sub(at) as usize;
                at = put(buf, at, *y, left, text, *style);
            }
        }
        *y += 1;
    };

    let (count, time) = (plays.to_string(), listening_time(secs));
    let mut top = vec![
        ("plays: ", p.quiet()),
        (count.as_str(), p.strong()),
        ("   listening time: ", p.quiet()),
        (time.as_str(), p.strong()),
    ];
    let most = days.iter().copied().max().unwrap_or(0).max(1);
    let week: String = days
        .iter()
        .map(|n| EIGHTHS[(*n as usize * 7).div_ceil(most as usize) + 1])
        .collect::<Vec<_>>()
        .join(" ");
    if w >= 72 && days.iter().any(|n| *n > 0) {
        top.push(("   last 7 days: ", p.quiet()));
        top.push((&week, Style::new().fg(p.accent)));
    }
    line(&mut y, &top);
    y += 1;

    line(&mut y, &[("top artists", p.strong())]);
    let most = artists.first().map_or(1, |a| a.1).max(1) as f32;
    let name_w = 20.min(w / 3);
    let bar_room = w.saturating_sub(name_w + 8);
    for (i, (name, n)) in artists.iter().take(n_artists).enumerate() {
        let len = (*n as f32 / most * bar_room as f32).max(0.25);
        let bar = format!("{}{}", "█".repeat(len as usize), SIDE[(len.fract() * 8.0) as usize]);
        let ink = Style::new().fg(mix(p.accent, p.shifted, i as f32 / 8.0));
        let name = column(name, name_w);
        let n = format!(" {n}");
        line(
            &mut y,
            &[(&name, Style::new().fg(p.soft)), (" ", ink), (&bar, ink), (&n, p.quiet())],
        );
    }
    if artists.is_empty() {
        line(&mut y, &[("play something and your history grows here", p.quiet())]);
    }
    y += 1;

    line(&mut y, &[("top tracks", p.strong())]);
    let plays_w = 10;
    let artist_w = w / 4;
    let title_w = w.saturating_sub(4 + plays_w + artist_w + 2);
    for (i, (title, artist, n)) in tracks.iter().take(n_tracks).enumerate() {
        let num = format!("{:>2}. ", i + 1);
        let title = column(title, title_w);
        let label = plays_label(*n);
        let label = format!("{}{label}", " ".repeat(plays_w.saturating_sub(cells(&label))));
        let artist = format!("  {}", fit(artist, artist_w));
        line(
            &mut y,
            &[
                (&num, p.quiet()),
                (&title, Style::new().fg(p.soft)),
                (&label, Style::new().fg(p.accent)),
                (&artist, p.quiet()),
            ],
        );
    }
    if tracks.is_empty() {
        line(&mut y, &[("no plays counted yet", p.quiet())]);
    }
}

struct Page<'a> {
    plays: u32,
    secs: f64,
    days: [u32; 7],
    artists: Vec<(&'a str, u32)>,
    tracks: Vec<(&'a str, &'a str, u32)>,
}

/// The roomy page: three tiles with the big figures, then the artists and
/// the tracks on a card each, down to the keys.
fn draw_cards(f: &mut ratatui::Frame, body: Rect, page: &Page, p: &Palette) {
    let buf = f.buffer_mut();
    let calm = p.calm();
    let tile_w = (body.width - 4) / 3;
    let tile = |i: u16| {
        let x = body.x + i * (tile_w + 2);
        // The last one closes on the page's right edge.
        let w = if i == 2 { body.right() - x } else { tile_w };
        Rect::new(x, body.y, w, 7)
    };
    let titles = ["plays", "listening time", "last 7 days"];
    for (i, title) in titles.iter().enumerate() {
        let r = tile(i as u16);
        glow(buf, r, (0.1, 0.0), 0.24, p);
        put(buf, r.x + 2, r.y + 1, r.width as usize - 3, title, calm);
    }
    for (i, text) in [page.plays.to_string(), listening_time(page.secs)].iter().enumerate() {
        let r = tile(i as u16);
        for (y, row) in big(text).iter().enumerate() {
            put(buf, r.x + 2, r.y + 3 + y as u16, r.width as usize - 3, row, p.strong());
        }
    }
    // A bar a day, today the brightest.
    let r = tile(2);
    let most = page.days.iter().copied().max().unwrap_or(0).max(1) as f32;
    let step = (r.width - 3) / 7;
    for (d, n) in page.days.iter().enumerate() {
        let h = (*n as f32 / most * 3.0).max(0.125);
        let ink = mix(p.deep, p.bright, d as f32 / 6.0);
        for up in 0..3u16 {
            let e = eighths(h, up as usize);
            for c in 0..step.saturating_sub(1).min(5) {
                if e > 0 {
                    let at = (r.x + 2 + d as u16 * step + c, r.y + 5 - up);
                    buf[at].set_symbol(EIGHTHS[e]).set_fg(ink);
                }
            }
        }
    }

    let y = body.y + 8;
    let h = body.bottom() - y;
    let left = Rect::new(body.x, y, (body.width - 2) * 9 / 20, h);
    let right = Rect::new(left.right() + 2, y, body.right() - left.right() - 2, h);
    glow(buf, left, (0.0, 0.0), 0.16, p);
    glow(buf, right, (1.0, 0.0), 0.16, p);
    let room = h.saturating_sub(4) as usize;
    let list = |r: Rect| Rect::new(r.x + 2, r.y + 3, r.width.saturating_sub(4), 1);

    let (r, w) = (list(left), list(left).width as usize);
    put(buf, r.x, left.y + 1, w, "top artists", p.strong());
    if page.artists.is_empty() {
        put(buf, r.x, r.y, w, "play something and your history grows here", calm);
    }
    let most = page.artists.first().map_or(1, |a| a.1).max(1) as f32;
    let name_w = (w * 2 / 5).min(24);
    let bar_room = w.saturating_sub(name_w + 7);
    for (i, (name, n)) in page.artists.iter().take(room).enumerate() {
        let y = r.y + i as u16;
        put(buf, r.x, y, name_w, &column(name, name_w), Style::new().fg(p.soft));
        // A shade under full height, so neighbours stay apart.
        let bar = "▆".repeat(((*n as f32 / most * bar_room as f32).round() as usize).max(1));
        let ink = Style::new().fg(p.sweep(i as f32 / room.max(2) as f32));
        let x = put(buf, r.x + name_w as u16 + 1, y, bar_room + 1, &bar, ink);
        put(buf, x + 1, y, 5, &n.to_string(), calm);
    }

    let (r, w) = (list(right), list(right).width as usize);
    put(buf, r.x, right.y + 1, w, "top tracks", p.strong());
    if page.tracks.is_empty() {
        put(buf, r.x, r.y, w, "no plays counted yet", calm);
    }
    let artist_w = w * 3 / 10;
    let title_w = w.saturating_sub(4 + artist_w + 2 + 10);
    for (i, (title, artist, n)) in page.tracks.iter().take(room).enumerate() {
        let y = r.y + i as u16;
        put(buf, r.x, y, 3, &format!("{:>2}", i + 1), calm);
        put(buf, r.x + 4, y, title_w, &column(title, title_w), Style::new().fg(p.soft));
        let x = r.x + 4 + title_w as u16 + 2;
        put(buf, x, y, artist_w, &fit(artist, artist_w), calm);
        let label = plays_label(*n);
        let x = r.right() - cells(&label) as u16;
        put(buf, x, y, 10, &label, Style::new().fg(p.accent));
    }
}

/// `3h 12m` once there are hours of it.
fn listening_time(secs: f64) -> String {
    let mins = (secs / 60.0) as u64;
    if mins >= 60 {
        format!("{}h {:02}m", mins / 60, mins % 60)
    } else {
        ting_core::format_mmss(secs)
    }
}

/// Plays per day over the last week, today last.
fn last_week(log: &ting_core::ScrobbleLog) -> [u32; 7] {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let mut days = [0; 7];
    for e in log.entries.iter().rev() {
        let ago = now.saturating_sub(e.at) / 86_400;
        if ago < 7 {
            days[6 - ago as usize] += 1;
        }
    }
    days
}

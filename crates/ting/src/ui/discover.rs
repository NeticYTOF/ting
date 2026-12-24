//! Discover: gentle reasons to listen again, built from local play stats.
//! No network, no scoring jargon — just three short, friendly lists.

use crate::app::App;
use crate::ui::fx::Hit;
use crate::ui::look::{column, fit, glow, put, wrap, Palette};
use crate::ui::motif;
use crate::ui::player::plays_label;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ting_core::Track;

struct Shelf {
    title: &'static str,
    empty: &'static str,
    /// Each track and what to say beside it.
    rows: Vec<(Track, String)>,
}

/// Rows on each shelf: a few when they stack, a good helping when there is
/// width to stand them side by side.
fn each(app: &App) -> usize {
    let (w, h) = app.fx.screen;
    if side_by_side(w) {
        (h.saturating_sub(9) as usize).clamp(4, 40)
    } else {
        4
    }
}

fn side_by_side(w: u16) -> bool {
    w >= 110
}

fn shelves(app: &App) -> [Shelf; 3] {
    let lib = app.library.read();
    // Newest first; files that predate the date column keep library order
    // with the last one found on top.
    let each = each(app);
    let mut added: Vec<&Track> = lib.tracks.iter().rev().collect();
    added.sort_by_key(|t| std::cmp::Reverse(t.added));
    let mut heard = std::collections::HashMap::new();
    let mut counts = std::collections::HashMap::new();
    for e in &app.scrobbles.entries {
        let at = heard.entry(e.track_id.as_str()).or_insert(e.at);
        *at = e.at.max(*at);
        *counts.entry(e.track_id.as_str()).or_insert(0u32) += 1;
    }
    let mut played: Vec<(&Track, u32)> = lib
        .tracks
        .iter()
        .filter_map(|t| counts.get(t.id.as_str()).map(|n| (t, *n)))
        .collect();
    played.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.title.cmp(&b.0.title)));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let month = 30 * 24 * 3600;
    // Longest unheard first, then whatever was never played at all.
    let mut quiet: Vec<(&Track, u64)> = lib
        .tracks
        .iter()
        .map(|t| (t, heard.get(t.id.as_str()).copied().unwrap_or(u64::MAX)))
        .filter(|(_, at)| *at == u64::MAX || now.saturating_sub(*at) > month)
        .collect();
    quiet.sort_by_key(|(_, at)| *at);

    let by = |t: &Track| t.artist.clone();
    [
        Shelf {
            title: "recently added",
            empty: "add a music folder with o to see new finds here",
            rows: added.iter().take(each).map(|t| ((*t).clone(), by(t))).collect(),
        },
        Shelf {
            title: "most played",
            empty: "play a few songs and your favourites show up here",
            rows: played
                .iter()
                .take(each)
                .map(|(t, n)| ((*t).clone(), format!("{} · {}", plays_label(*n), t.artist)))
                .collect(),
        },
        Shelf {
            title: "rediscover — quiet for a while",
            empty: "nothing to rediscover yet — play more music and come back later",
            rows: quiet.iter().take(each).map(|(t, _)| ((*t).clone(), by(t))).collect(),
        },
    ]
}

/// Where the highlight lands one shelf over, on the same row if it can.
pub fn beside(app: &App, step: i32) -> usize {
    let lens: Vec<usize> = shelves(app).iter().map(|s| s.rows.len()).collect();
    let (mut at, mut row) = (0, app.fx.pick);
    while at + 1 < lens.len() && row >= lens[at] {
        row -= lens[at];
        at += 1;
    }
    let mut to = at as i32 + step;
    while (0..lens.len() as i32).contains(&to) && lens[to as usize] == 0 {
        to += step.signum();
    }
    if !(0..lens.len() as i32).contains(&to) {
        return app.fx.pick;
    }
    let to = to as usize;
    lens[..to].iter().sum::<usize>() + row.min(lens[to] - 1)
}

/// Every track on the page, top to bottom: what the highlight walks.
pub fn picks(app: &App) -> Vec<Track> {
    shelves(app)
        .into_iter()
        .flat_map(|s| s.rows.into_iter().map(|(t, _)| t))
        .collect()
}

pub fn draw(f: &mut ratatui::Frame, app: &mut App) {
    let full = f.area();
    let area = Rect::new(full.x + 1, full.y, full.width.saturating_sub(2), full.height);
    if area.height < 8 || area.width < 24 {
        return;
    }
    let p = Palette::now();
    motif::header(f, app, "DISCOVER");
    let keys = Rect::new(
        area.x + 2,
        area.y + crate::ui::look::foot(area.height),
        area.width.saturating_sub(4),
        1,
    );
    motif::hint_line(f.buffer_mut(), keys, crate::ui::footer_hint(app), &p);

    let shelves = shelves(app);
    let total: usize = shelves.iter().map(|s| s.rows.len()).sum();
    app.fx.pick = app.fx.pick.min(total.saturating_sub(1));
    let body = Rect::new(area.x, area.y + 2, area.width, area.height.saturating_sub(5));
    let wide = side_by_side(full.width);
    let tall = |s: &Shelf| 1 + s.rows.len().max(1) as u16;
    let rows: u16 = shelves.iter().map(tall).sum();
    // Air between the shelves goes first when the window is short.
    let gap = u16::from(rows + 2 <= body.height);
    let w = if wide { (body.width - 4) / 3 } else { 76.min(body.width) };
    let x = body.x + if wide { 0 } else { (body.width - w) / 2 };
    let mut y = body.y;
    if wide {
        // Three cards the height of the page, a cell of padding all round.
        for i in 0..3 {
            let x = body.x + i * (w + 2);
            // The last card closes on the page's right edge.
            let w = if i == 2 { body.right() - x } else { w };
            let card = Rect::new(x, y, w, body.height);
            glow(f.buffer_mut(), card, (0.1, 0.0), 0.16, &p);
        }
        y += 1;
    } else {
        y += body.height.saturating_sub(rows + 2 * gap) / 2;
    }
    let (first_y, first_x) = (y, x);
    let title_w = (w as usize - 4) * 11 / 20;
    let sub_w = w as usize - 5 - title_w;
    let playing = app.audio_status.borrow().now_playing.as_ref().map(|t| t.id.clone());
    let mut i = 0;
    let buf = f.buffer_mut();
    for (n, shelf) in shelves.iter().enumerate() {
        let mut x = first_x;
        if wide {
            x += n as u16 * (w + 2);
            y = first_y;
        }
        if y >= body.bottom() {
            break;
        }
        let title = format!("{} · {}", shelf.title, shelf.rows.len());
        put(buf, x + 1, y, w as usize, &title, p.strong());
        y += 1 + u16::from(wide);
        if shelf.rows.is_empty() {
            let room = w as usize - 4;
            let lines = if wide { wrap(shelf.empty, room) } else { vec![fit(shelf.empty, room)] };
            for l in lines {
                put(buf, x + 3, y, room, &l, p.calm());
                y += 1;
            }
        }
        for (t, sub) in &shelf.rows {
            if y < body.bottom() {
                let r = Rect::new(x, y, w, 1);
                let on = i == app.fx.pick;
                let (ink, quiet) = if on {
                    buf.set_style(r, p.band(true));
                    (p.band(true), p.band(true))
                } else {
                    (Style::new().fg(p.soft), p.calm())
                };
                let mark = if on {
                    "▶"
                } else if playing.as_deref() == Some(t.id.as_str()) {
                    "♪"
                } else {
                    " "
                };
                put(buf, x + 1, y, 1, mark, if on { ink } else { Style::new().fg(p.accent) });
                put(buf, x + 3, y, title_w, &column(&t.title, title_w - 1), ink);
                put(buf, x + 3 + title_w as u16, y, sub_w, &fit(sub, sub_w), quiet);
                app.fx.hits.push((r, Hit::DiscoverRow(i)));
                y += 1;
            }
            i += 1;
        }
        y += gap;
    }
}

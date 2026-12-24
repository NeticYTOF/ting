//! Artist and album pages: every track of one artist or album, with the
//! cover beside them, selectable and playable.

use crate::app::{App, View};
use crate::ui::fx::{scroll_to, Hit};
use crate::ui::look::{cells, column, fit, glow, put, scrollbar, Palette};
use crate::ui::player::plays_label;
use crate::ui::{art, motif};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

pub fn draw(f: &mut ratatui::Frame, app: &mut App) {
    let artist_page = app.view == View::ArtistDetail;
    let label = if artist_page { "artist" } else { "album" };
    let focus = app.detail_focus.clone().unwrap_or_default();
    let p = Palette::now();
    let full = f.area();
    // One-cell screen margin, then a single indent everything hangs from.
    let area = Rect::new(full.x + 1, full.y, full.width.saturating_sub(2), full.height);
    if area.height < 10 || area.width < 24 {
        return;
    }

    if app.detail_tracks.is_empty() {
        let lib = app.library.read();
        app.detail_tracks = lib
            .tracks
            .iter()
            .filter(|t| if artist_page { t.artist == focus } else { t.album == focus })
            .cloned()
            .collect();
        app.detail_tracks
            .sort_by_cached_key(|t| (t.album.to_lowercase(), t.title.to_lowercase()));
    }
    let len = app.detail_tracks.len();
    app.detail_sel = app.detail_sel.min(len.saturating_sub(1));

    // Header, rule, the page, one row of air, keys.
    let body = Rect::new(area.x, area.y + 3, area.width, area.height.saturating_sub(6));
    let show_cover = app.settings.show_art && len > 0 && area.width >= 60;
    let cover_w = if show_cover { 38.min(area.width / 3) } else { 0 };
    let list_w = area.width - cover_w - 2 * u16::from(show_cover);

    motif::header(f, app, &format!("{label} · {focus}"));
    // The page is one lit panel, brightest behind the cover.
    let card = Rect::new(area.x, area.y + 2, area.width, area.height.saturating_sub(5));
    glow(f.buffer_mut(), card, (0.9, 0.35), 0.22, &p);
    let keys = Rect::new(
        area.x + 2,
        area.y + crate::ui::look::foot(area.height),
        area.width.saturating_sub(4),
        1,
    );
    motif::hint_line(f.buffer_mut(), keys, crate::ui::footer_hint(app), &p);

    // Title, a line about it, one of air, then the list.
    let top = body.y;
    let x = area.x + 3;
    let room = list_w.saturating_sub(4) as usize;
    let secs: f64 = app.detail_tracks.iter().map(|t| t.duration_secs).sum();
    let bold = p.plain().add_modifier(Modifier::BOLD);
    let buf = f.buffer_mut();
    put(buf, x, top, room, &fit(&focus, room), bold);
    let tracks = if len == 1 { "track" } else { "tracks" };
    let mut about = format!("{label} · {len} {tracks} · {}", ting_core::format_mmss(secs));
    if !artist_page {
        let mut names: Vec<&str> = app.detail_tracks.iter().map(|t| t.artist.as_str()).collect();
        names.dedup();
        if let [one] = names[..] {
            about.push_str(&format!(" · {one}"));
        }
    }
    put(buf, x, top + 1, room, &fit(&about, room), p.calm());

    let list = Rect::new(x, top + 3, list_w.saturating_sub(4), body.bottom().saturating_sub(top + 3));
    if len == 0 {
        put(buf, x, list.y, room, &format!("nothing filed under this {label} yet"), p.strong());
        let way_out = "press Esc to go back and pick another";
        put(buf, x, list.y + 2, room, way_out, p.calm());
        return;
    }
    draw_tracks(f, app, list, artist_page, &p);

    if show_cover {
        let want = (0..=body.height)
            .rev()
            .find(|h| art::box_width(*h) <= cover_w)
            .unwrap_or(0);
        let h = want.min(body.bottom().saturating_sub(top));
        // Too short for a readable square: no box at all.
        if h >= 8 {
            let at = Rect::new(area.right() - cover_w - 1, top, cover_w, h);
            art::draw_art(f, app, at);
        }
    }
}

fn draw_tracks(f: &mut ratatui::Frame, app: &mut App, list: Rect, artist_page: bool, p: &Palette) {
    let status = app.audio_status.borrow().clone();
    let (len, room) = (app.detail_tracks.len(), list.height as usize);
    let top = scroll_to(app.fx.detail_top, app.detail_sel, room, len);
    app.fx.detail_top = top;
    let row_w = (list.width - u16::from(len > room)) as usize;
    let meta_w = 18.min(row_w / 3);
    // Wide pages have space for where each song is from.
    let from_w = if artist_page && row_w >= 70 { (row_w - meta_w) / 3 } else { 0 };
    let title_w = row_w.saturating_sub(2 + from_w + meta_w + 3);
    let buf = f.buffer_mut();
    for i in top..len.min(top + room) {
        let t = &app.detail_tracks[i];
        let r = Rect::new(list.x, list.y + (i - top) as u16, row_w as u16, 1);
        let on = i == app.detail_sel;
        let current = status.now_playing.as_ref().is_some_and(|n| n.id == t.id);
        let (ink, quiet) = if on {
            buf.set_style(r, p.band(true));
            (p.band(true), p.band(true))
        } else if current {
            (p.strong(), p.calm())
        } else {
            (Style::new().fg(p.soft), p.calm())
        };
        let mark = if on {
            "▶"
        } else if current {
            "♪"
        } else {
            " "
        };
        put(buf, r.x, r.y, 2, mark, if on { ink } else { Style::new().fg(p.accent) });
        put(buf, r.x + 2, r.y, title_w, &column(&t.title, title_w), ink);
        if from_w > 0 {
            let x = r.x + (2 + title_w) as u16;
            put(buf, x, r.y, from_w, &fit(&t.album, from_w - 2), quiet);
        }
        let n = app.play_counts.get(&t.id).copied().unwrap_or(0);
        let meta = fit(&format!("{} · {}", t.duration_label(), plays_label(n)), meta_w);
        let x = r.right() - 1 - cells(&meta) as u16;
        put(buf, x, r.y, meta_w, &meta, quiet);
        app.fx.hits.push((r, Hit::DetailRow(i)));
    }
    let rows = Rect { width: row_w as u16, ..list };
    app.fx.afterglow(buf, "detail", app.detail_sel, top, rows, p);
    scrollbar(buf, list, top, len, p);
}

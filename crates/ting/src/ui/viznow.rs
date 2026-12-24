//! The full-screen show: wordmark and tabs on top, the cover and the
//! track's name riding above a full-width visual, progress and keys at the
//! bottom. One margin on every edge, the whole frame its canvas.

use crate::app::{App, Tab};
use crate::audio::AudioStatus;
use crate::ui::fx::Hit;
use crate::ui::look::{cells, fit, put, Palette};
use crate::ui::{art, look, player, visual};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

pub fn draw(f: &mut ratatui::Frame, app: &mut App) {
    let area = f.area();
    if area.width < 12 || area.height < 8 {
        return;
    }
    let status = app.audio_status.borrow().clone();
    let p = Palette::now();
    // The margin is two cells: logo, progress and hints all open there.
    let inner = Rect::new(area.x + 2, area.y, area.width - 4, area.height);
    draw_top_row(f, app, inner, &p);
    let foot = area.y + crate::ui::look::foot(area.height);
    let seek = foot - 1 - u16::from(area.height >= 28);
    let content = Rect::new(inner.x, area.y + 2, inner.width, seek - area.y - 2);
    draw_show(f, app, &status, content, &p);
    player::paint_seekbar(f, app, &status, Rect::new(inner.x, seek, inner.width, 1));
    draw_hints(f, Rect::new(inner.x, foot, inner.width, 1), &p);
}

fn draw_top_row(f: &mut ratatui::Frame, app: &mut App, area: Rect, p: &Palette) {
    let buf = f.buffer_mut();
    put(buf, area.x, area.y, 12, "t i n g", p.strong());
    // The other tabs live on the player; clicking one goes there.
    let names = ["Now Playing", "Lyrics", "Queue"];
    let w = names.iter().map(|n| cells(n) as u16 + 4).sum::<u16>() - 2;
    if w + 10 > area.width {
        return;
    }
    let at = Rect::new(area.right() - w - 1, area.y, w, 1);
    let rects = player::draw_chips(buf, at, &names, |i| (i == app.visualizer_tab, false), p);
    for (r, tab) in rects.iter().zip([Tab::NowPlaying, Tab::Lyrics, Tab::Queue]) {
        app.fx.hits.push((*r, Hit::Tab(tab)));
    }
}

/// Cover, name and visual, stacked to fill what the chrome leaves. Without
/// a cover the visual takes its share.
fn draw_show(
    f: &mut ratatui::Frame,
    app: &mut App,
    status: &AudioStatus,
    area: Rect,
    p: &Palette,
) {
    const LABELS: u16 = 3;
    let breath = if area.height >= 24 { 2 } else { 1 };
    let usable = area.height.saturating_sub(breath);
    let covered = status.now_playing.is_some()
        && app.settings.show_art
        && (crate::ui::gfx::graphics_active() || !app.art_state.nothing());
    let cover = (area.height * 2 / 5).min(usable.saturating_sub(LABELS + 5 + (area.height * 2 / 5).max(8))).min(24);
    let cover = if covered && cover >= 5 { cover } else { 0 };
    let mut label_y = area.y;
    // A lit panel holds the cover and the name, a row of air all round.
    let lit = Rect::new(area.x, area.y, area.width, cover + LABELS + 3);
    if cover > 0 {
        look::glow(f.buffer_mut(), lit, (0.5, 0.4), 0.3, p);
    }
    if cover > 0 {
        // Never narrower than the words that stand in for a cover.
        let w = art::box_width(cover).max(24).min(area.width);
        let x = area.x + (area.width - w) / 2;
        art::draw_cover(f, app, Rect::new(x, area.y + 1, w, cover));
        label_y += cover + 2;
    }

    let bold = p.plain().add_modifier(Modifier::BOLD);
    let lines: [(&str, Style); 3] = match &status.now_playing {
        Some(t) => [
            (&t.title, bold),
            (&t.artist, Style::new().fg(p.accent)),
            (&t.album, p.calm()),
        ],
        None => [
            ("nothing playing yet — that's okay", p.strong()),
            ("pick a track with Enter, or press / to find one", p.quiet()),
            ("", p.quiet()),
        ],
    };
    let w = area.width as usize;
    let buf = f.buffer_mut();
    for (i, (text, style)) in lines.into_iter().enumerate() {
        let text = fit(text, w);
        let x = area.x + (area.width - cells(&text) as u16) / 2;
        put(buf, x, label_y + i as u16, w, &text, style);
    }
    let y = label_y + LABELS + 1 + u16::from(cover > 0);
    let h = (area.y + usable).saturating_sub(y);
    visual::draw_pane(f, app, status, Rect::new(area.x, y, area.width, h));
}

fn draw_hints(f: &mut ratatui::Frame, area: Rect, p: &Palette) {
    let buf = f.buffer_mut();
    let mut x = area.x;
    for (k, what) in [
        ("space", "play"),
        ("n/b", "skip"),
        ("←→", "seek"),
        ("V", "style"),
        ("c", "family"),
        ("Esc", "back"),
        ("/", "search"),
        ("?", "help"),
        ("+/-", "vol"),
        ("s", "shuffle"),
    ] {
        // A hint shows whole or not at all.
        let gap = if x == area.x { 0 } else { 3 };
        let need = gap + (cells(k) + 1 + cells(what)) as u16;
        if x + need > area.right() {
            break;
        }
        x = put(buf, x + gap, area.y, 8, k, p.strong());
        x = put(buf, x + 1, area.y, 12, what, p.quiet());
    }
}

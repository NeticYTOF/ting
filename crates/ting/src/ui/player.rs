//! Main player screen (layout B): the library on the left; cover, a card
//! about the playing track, the tabbed panes and the transport on the
//! right; a spectrum strip and key hints along the bottom.
//!
//! Lists draw only the rows that are on screen and everything behind them
//! is cached, so a frame costs the same with ten tracks or fifty thousand.

use crate::app::{App, FocusList, SidebarSection, Tab};
use crate::audio::AudioStatus;
use crate::ui::fx::{fade_area, scroll_to, Hit, ListKey, LiveKey, LiveRow};
use crate::ui::look::{cells, column, fit, mix, put, scrollbar, wrap, Palette, EIGHTHS};
use crate::ui::{art, fx, look, motif, visual};
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ting_core::{format_mmss, SortMode, Track};

pub fn player_columns(area: Rect) -> Vec<Rect> {
    // Sidebar width adapts: mid-size terminals need a wider share so
    // names fit, wide ones keep a generous column for full titles, and
    // tiny ones keep the right panel usable.
    let left_pct = if (90..110).contains(&area.width) { 44 } else { 34 };
    Layout::horizontal([
        Constraint::Percentage(left_pct),
        Constraint::Percentage(100 - left_pct),
    ])
    .split(area)
    .to_vec()
}

/// Rows for the playing panel and for the spectrum strip at a frame height.
pub fn player_art_heights(h: u16) -> (u16, u16) {
    match h {
        48.. => (18, 7),
        36.. => (13, 5),
        28.. => (10, 4),
        22.. => (7, 3),
        _ => (5, 2),
    }
}

/// The same two for a window with room to stand the spectrum beside the
/// cover, inside the playing panel: a taller panel, and more list below it.
fn roomy_heights(h: u16) -> Option<(u16, u16)> {
    match h {
        48.. => Some((22, 7)),
        36.. => Some((16, 5)),
        28.. => Some((13, 4)),
        _ => None,
    }
}

/// Is there space for the spectrum next to the cover?
pub(crate) fn roomy(h: u16, pane_w: u16) -> bool {
    roomy_heights(h).is_some_and(|(art, _)| pane_w >= art::box_width(art - 2).max(22) + 34)
}

/// Where everything sits, top to bottom. The dock at the bottom spans the
/// screen: what is up with the sound, the transport, the keys. It keeps its
/// place on every tab.
pub(crate) struct Rows {
    pub hero: u16,
    pub art: u16,
    pub tabs: u16,
    pub body: u16,
    /// First row below the panes.
    pub end: u16,
    /// First row and height of the strip, when it is shown under the panes.
    pub strip: Option<(u16, u16)>,
    /// Height of the strip inside the playing panel; 0 when it is not there.
    pub inset: u16,
    pub dock: u16,
    pub seek: u16,
    pub hint: u16,
}

pub(crate) fn player_rows(h: u16, roomy: bool, strip: bool) -> Rows {
    let tall = roomy_heights(h).filter(|_| roomy);
    let (art, strip_h) = tall.unwrap_or(player_art_heights(h));
    let inset = if strip && tall.is_some() { strip_h } else { 0 };
    let strip = strip && tall.is_none();
    let air = u16::from(h >= 28);
    let hint = crate::ui::look::foot(h);
    let seek = hint.saturating_sub(1 + u16::from(h >= 36));
    let dock = seek.saturating_sub(1 + u16::from(h >= 36));
    let floor = dock.saturating_sub(air);
    let strip = strip.then(|| (floor.saturating_sub(strip_h), strip_h));
    let hero = 1 + air;
    let tabs = hero + art + air;
    Rows {
        hero,
        art,
        tabs,
        body: tabs + 1 + air,
        end: strip.map_or(floor, |(y, _)| y.saturating_sub(air)),
        strip,
        inset,
        dock,
        seek,
        hint,
    }
}

/// Is the strip on screen? The Visual tab already is the spectrum.
pub(crate) fn strip_shown(app: &App) -> bool {
    app.show_visualizer && app.tab != Tab::Visual
}

pub fn draw(f: &mut ratatui::Frame, app: &mut App) {
    let full = f.area();
    // One-cell margin on both sides: nothing touches the terminal edge.
    let area = Rect::new(full.x + 1, full.y, full.width.saturating_sub(2), full.height);
    if area.width < 8 || area.height < 8 {
        return;
    }
    let status = app.audio_status.borrow().clone();
    let p = Palette::now();
    let cols = player_columns(area);
    let (left, right) = (cols[0], cols[1]);
    let pane_w = right.width.saturating_sub(2);
    let rows = player_rows(area.height, roomy(area.height, pane_w), strip_shown(app));

    fill_visible_tracks(app);
    motif::header(f, app, "PLAYER");

    // The library, on its own panel from the top bar to the dock.
    let air = rows.hero - 1;
    let side = Rect::new(left.x, rows.hero, left.width, rows.dock - air - rows.hero);
    look::panel(f.buffer_mut(), side, &p);
    if p.scenic && air > 0 {
        // No filled panels over a scene: thin lines hold the page together.
        let (buf, line) = (f.buffer_mut(), Style::new().fg(p.line));
        for y in side.top()..side.bottom() {
            put(buf, right.x, y, 1, "│", line);
        }
        let w = full.width as usize;
        put(buf, full.x, rows.dock - 1, w, &"─".repeat(w), line);
    }
    let inner = Rect::new(side.x + 1, side.y, side.width.saturating_sub(2), side.height);
    draw_library_switcher(f, app, Rect::new(inner.x, inner.y, inner.width, 1), &p);
    let list = Rect::new(inner.x, inner.y + 1 + air, inner.width, inner.height - 1 - air);
    draw_sidebar(f, app, &status, list, &p);

    // Every pane shares one left edge and one right edge.
    let pane = |y: u16, h: u16| Rect::new(right.x + 2, y, right.width.saturating_sub(2), h);
    let carded = draw_hero(f, app, &status, pane(rows.hero, rows.art), rows.inset, &p);
    draw_tabs(f, app, pane(rows.tabs, 1), &p);

    let body = pane(rows.body, rows.end.saturating_sub(rows.body));
    app.list_rect = Some(body);
    app.box_rect = None;
    if body.height > 0 && body.width > 4 {
        match app.tab {
            Tab::NowPlaying => draw_live(f, app, &status, body, &p),
            Tab::Lyrics => draw_lyrics(f, app, &status, body, &p),
            Tab::Queue => draw_queue(f, app, &status, body, &p),
            Tab::Visual => draw_visual(f, app, &status, body, &p),
        }
        let t = app.fx.tab_fade();
        fade_area(f.buffer_mut(), body, p.bg, t);
    }
    if let Some((y, h)) = rows.strip {
        visual::draw_strip(f, app, &status, pane(y, h));
    }
    draw_dock(f, app, &status, &rows, carded, &p);
}

/// The panel along the bottom: a line about the sound and what comes next,
/// the transport, and the keys that matter here.
fn draw_dock(
    f: &mut ratatui::Frame,
    app: &mut App,
    status: &AudioStatus,
    rows: &Rows,
    carded: bool,
    p: &Palette,
) {
    let full = f.area();
    let dock = Rect::new(full.x, rows.dock, full.width, full.bottom() - rows.dock);
    look::panel(f.buffer_mut(), dock, p);
    let line = |y: u16| Rect::new(full.x + 2, y, full.width.saturating_sub(4), 1);

    let r = line(rows.dock);
    let w = r.width as usize;
    let empty = app.library.read().tracks.is_empty();
    // What comes next, or the name when the panel had no room to say it.
    let silent = status.now_playing.is_some() && !status.audible;
    let note = match &status.now_playing {
        _ if silent && !empty && w < 110 => "no speakers — press d to pick one".into(),
        _ if silent && !empty => "no speakers found yet — press d to pick a device".into(),
        Some(t) if !carded => format!("♪ {} — {}", t.title, t.artist),
        _ if empty => "no music yet — press o to add your folder".into(),
        _ => match status.queue.first() {
            Some(t) => format!("next  {} — {}", t.title, t.artist),
            None => String::new(),
        },
    };
    let buf = f.buffer_mut();
    let note = fit(&note, if silent { w * 2 / 3 } else { w / 2 });
    let note_w = cells(&note);
    let left = Rect::new(r.x, r.y, (w - note_w).saturating_sub(2) as u16, 1);
    draw_sound_line(buf, app, status, left, p);
    let style = if silent { Style::new().fg(p.accent) } else { p.quiet() };
    put(buf, r.right() - note_w as u16, r.y, note_w, &note, style);

    paint_seekbar(f, app, status, line(rows.seek));
    draw_hints(f, app, line(rows.hint), p);
}

// ------------------------------------------------------------- library list

/// Rebuild the on-screen list for the active sidebar section when anything
/// it depends on changed. The selection index always refers to this list,
/// so Enter plays exactly what is highlighted.
pub fn fill_visible_tracks(app: &mut App) {
    let library = app.library.clone();
    let lib = library.read();
    let key = ListKey {
        version: lib.version,
        len: lib.tracks.len(),
        sort: app.sort_mode,
        section: app.selected_sidebar,
        artist: app.filter_artist.clone(),
        album: app.filter_album.clone(),
        plays: match app.selected_sidebar {
            SidebarSection::RecentlyPlayed => 0,
            _ => app.play_counts.values().map(|n| *n as u64).sum(),
        },
    };
    if app.fx.list_key.as_ref() == Some(&key) {
        app.selected_index = app
            .selected_index
            .min(app.visible_tracks.len().saturating_sub(1));
        return;
    }
    let plays = |t: &Track| app.play_counts.get(&t.id).copied().unwrap_or(0);
    let mut list: Vec<&Track> = lib
        .tracks
        .iter()
        .filter(|t| app.filter_artist.as_ref().is_none_or(|a| t.artist == *a))
        .filter(|t| app.filter_album.as_ref().is_none_or(|a| t.album == *a))
        .collect();
    match app.selected_sidebar {
        SidebarSection::RecentlyPlayed => sort(&mut list, app.sort_mode),
        // The "top" lists are rankings: most played first, whatever order
        // the library itself is in. With no plays yet, all of it shows.
        SidebarSection::TopTracks => {
            if list.iter().any(|t| plays(t) > 0) {
                list.retain(|t| plays(t) > 0);
                list.sort_by_cached_key(|t| {
                    (std::cmp::Reverse(plays(t)), t.title.to_lowercase())
                });
            } else {
                sort(&mut list, app.sort_mode);
            }
        }
        // One row per artist, standing in for all their tracks.
        SidebarSection::TopArtists => {
            let mut by: std::collections::HashMap<&str, (u32, &Track)> = Default::default();
            for t in list.iter().filter(|t| !t.artist.is_empty()) {
                by.entry(&t.artist).or_insert((0, t)).0 += plays(t);
            }
            let mut ranked: Vec<(u32, &Track)> = by.into_values().collect();
            if ranked.iter().any(|(n, _)| *n > 0) {
                ranked.retain(|(n, _)| *n > 0);
            }
            ranked.sort_by_cached_key(|(n, t)| (std::cmp::Reverse(*n), t.artist.to_lowercase()));
            list = ranked.into_iter().map(|(_, t)| t).collect();
        }
    }
    // A rescan or a new sort moves rows around; the highlight stays on
    // the track it was on, not on the number it was at.
    let same_section = app
        .fx
        .list_key
        .as_ref()
        .is_some_and(|k| k.section == key.section);
    let held = if same_section {
        app.visible_tracks
            .get(app.selected_index)
            .and_then(|old| list.iter().position(|t| t.id == old.id))
    } else {
        None
    };
    app.visible_tracks = list.into_iter().cloned().collect();
    app.selected_index = held
        .unwrap_or(app.selected_index)
        .min(app.visible_tracks.len().saturating_sub(1));
    app.fx.list_key = Some(key);
}

fn sort(list: &mut [&Track], mode: SortMode) {
    match mode {
        SortMode::Title => list.sort_by_cached_key(|t| t.title.to_lowercase()),
        SortMode::Artist => {
            list.sort_by_cached_key(|t| (t.artist.to_lowercase(), t.title.to_lowercase()))
        }
        SortMode::RecentlyAdded => {
            list.sort_by_cached_key(|t| (std::cmp::Reverse(t.added), t.title.to_lowercase()))
        }
    }
}

fn draw_sidebar(
    f: &mut ratatui::Frame,
    app: &mut App,
    status: &AudioStatus,
    area: Rect,
    p: &Palette,
) {
    if area.height < 2 || area.width < 6 {
        return;
    }
    let buf = f.buffer_mut();
    let artists = app.selected_sidebar == SidebarSection::TopArtists;
    let ranked = app.selected_sidebar != SidebarSection::RecentlyPlayed
        && app.play_counts.values().any(|n| *n > 0);
    let len = app.visible_tracks.len();
    let section = match app.selected_sidebar {
        SidebarSection::RecentlyPlayed => "recently played",
        SidebarSection::TopTracks => "top tracks",
        SidebarSection::TopArtists => "top artists",
    };
    let mut more = format!(" · {len}");
    if let Some(a) = &app.filter_artist {
        more.push_str(&format!(" · {}", fit(a, 18)));
    }
    if let Some(a) = &app.filter_album {
        more.push_str(&format!(" · album: {}", fit(a, 18)));
    }
    let order = if ranked || artists { "by plays" } else { app.sort_mode.label() };
    more.push_str(&format!(" · {order} "));
    let w = area.width as usize;
    let x = put(buf, area.x, area.y, w, section, p.strong());
    let left = (area.right() - x) as usize;
    put(buf, x, area.y, left, &fit(&more, left), p.quiet());

    let list = Rect::new(area.x, area.y + 1, area.width, area.height - 1);
    if len == 0 {
        let lines: &[&str] = if app.library.read().tracks.is_empty() {
            &["your library is empty", "o  add a music folder", "F  fetch a link"]
        } else {
            &["nothing here", "!  show everything again"]
        };
        for (i, l) in lines.iter().enumerate().take(list.height.saturating_sub(1) as usize) {
            let style = if i == 0 { p.plain() } else { p.quiet() };
            put(buf, list.x + 2, list.y + 1 + i as u16, w.saturating_sub(2), l, style);
        }
        return;
    }
    app.fx.refresh_heard(&app.scrobbles);
    let room = list.height as usize;
    let top = scroll_to(app.fx.side_top, app.selected_index, room, len);
    app.fx.side_top = top;
    let row_w = list.width - u16::from(len > room);
    let focused = app.focused_list == FocusList::Sidebar && app.tab != Tab::Queue;
    let playing = status.now_playing.as_ref();
    // Narrow sidebars say "now" and "3m", so the time never eats the title.
    let compact = area.width < 48;
    let rel_w = if compact { 7 } else { 11 };
    let budget = (row_w as usize).saturating_sub(2 + 2);
    let title_w = if area.width < 34 {
        // A slim list is for finding songs: names first.
        budget * 2 / 3
    } else {
        (budget.saturating_sub(rel_w) * 3 / 5).clamp(8, 40)
    };
    let sub_w = budget.saturating_sub(title_w);

    for (n, i) in (top..len.min(top + room)).enumerate() {
        let t = &app.visible_tracks[i];
        let y = list.y + n as u16;
        let row = Rect::new(list.x, y, row_w, 1);
        let selected = i == app.selected_index;
        let current = if artists {
            playing.is_some_and(|n| n.artist == t.artist)
        } else {
            playing.is_some_and(|n| n.id == t.id)
        };
        let band = p.band(focused);
        let (title_ink, sub_ink) = if selected {
            buf.set_style(row, band);
            (band, band)
        } else if current {
            (p.strong(), p.quiet())
        } else {
            (Style::new().fg(p.soft), p.quiet())
        };
        let mark = if selected {
            "▶ "
        } else if current {
            "♪ "
        } else {
            "  "
        };
        let mark_ink = if selected { band } else { Style::new().fg(p.accent) };
        put(buf, row.x, y, 2, mark, mark_ink);
        let x = row.x + 2;
        let (title, sub) = if artists {
            let n: u32 = app
                .visible_tracks
                .get(i)
                .map(|_| artist_plays(app, &t.artist))
                .unwrap_or(0);
            (&t.artist, plays_label(n))
        } else {
            // The playing track always reads "now", even before its play
            // is logged; anything else heard seconds ago says a minute, so
            // two rows never both claim the present.
            let rel = if current {
                Some("just now".to_string())
            } else {
                app.fx.heard.get(&t.id).map(|at| {
                    let rel = ting_core::ScrobbleLog::relative(*at);
                    if rel == "just now" {
                        "1m ago".into()
                    } else {
                        rel
                    }
                })
            };
            let tail = rel.map_or(String::new(), |rel| {
                let rel = if !compact {
                    rel.as_str()
                } else if rel == "just now" {
                    "now"
                } else {
                    rel.strip_suffix(" ago").unwrap_or(&rel)
                };
                format!(" · {rel} ")
            });
            let artist = if t.artist.is_empty() { "—" } else { &t.artist };
            let artist = fit(artist, sub_w.saturating_sub(cells(&tail)));
            let sub = format!("{artist}{tail}");
            (&t.title, sub.trim_start_matches(" · ").to_string())
        };
        put(buf, x, y, title_w, &column(title, title_w), title_ink);
        put(buf, x + title_w as u16 + 2, y, sub_w, &sub, sub_ink);
        app.fx.hits.push((row, Hit::SideRow(i)));
    }
    app.fx.afterglow(buf, "side", app.selected_index, top, Rect { width: row_w, ..list }, p);
    scrollbar(buf, list, top, len, p);
}

fn artist_plays(app: &App, artist: &str) -> u32 {
    // Only a screenful of these is asked for, and only on this section.
    let lib = app.library.read();
    lib.tracks
        .iter()
        .filter(|t| t.artist == artist)
        .filter_map(|t| app.play_counts.get(&t.id))
        .sum()
}

pub(crate) fn plays_label(n: u32) -> String {
    match n {
        0 => "unheard".into(),
        1 => "1 play".into(),
        n => format!("{n} plays"),
    }
}

/// Ellipsis at a word boundary: a clipped sentence reads as clipped,
/// never sawn off in the middle of a word.
pub(crate) fn clip_words(s: &str, max: usize) -> String {
    if cells(s) <= max {
        return s.to_string();
    }
    let first = wrap(s, max.saturating_sub(1)).swap_remove(0);
    let whole = s
        .strip_prefix(first.as_str())
        .is_some_and(|rest| rest.starts_with(' '));
    if whole {
        format!("{first}…")
    } else {
        fit(s, max)
    }
}

fn draw_library_switcher(f: &mut ratatui::Frame, app: &mut App, area: Rect, p: &Palette) {
    let narrow = area.width < 30;
    let names = [
        ("RECENT", "R", SidebarSection::RecentlyPlayed),
        ("TRACKS", "T", SidebarSection::TopTracks),
        ("ARTISTS", "A", SidebarSection::TopArtists),
    ];
    let buf = f.buffer_mut();
    let mut x = area.x;
    for (i, (name, short, section)) in names.into_iter().enumerate() {
        let room = |x: u16| area.right().saturating_sub(x) as usize;
        if i > 0 {
            x = put(buf, x, area.y, room(x), " · ", p.quiet());
        }
        let style = if app.selected_sidebar == section { p.strong() } else { p.quiet() };
        let from = x;
        x = put(buf, x, area.y, room(x), if narrow { short } else { name }, style);
        app.fx.hit(Rect::new(from, area.y, x - from, 1), Hit::Section(section));
    }
    if area.width >= 38 && !app.search_open {
        put(buf, x, area.y, 13, "   [ ] switch", Style::new().fg(p.faint));
    }
}

// ------------------------------------------------------ cover and the card

/// The cover at the right, hugging its picture, and the card beside it.
/// Narrow columns keep only the cover; returns whether the card fitted.
/// The playing track, lit by its own colours: words on the left, cover on
/// the right. Slim windows keep the cover and let the dock say the name.
fn draw_hero(
    f: &mut ratatui::Frame,
    app: &mut App,
    status: &AudioStatus,
    area: Rect,
    inset: u16,
    p: &Palette,
) -> bool {
    let on = status.now_playing.is_some();
    look::glow(f.buffer_mut(), area, (0.86, 0.5), if on { 0.34 } else { 0.14 }, p);
    let pad = u16::from(area.height >= 9);
    let rows = area.height - 2 * pad;
    let want = art::box_width(rows).max(22);
    let carded = area.width >= want + 26;
    let (x, w) = if carded {
        (area.right() - want - 1, want)
    } else {
        (area.x, area.width)
    };
    art::draw_art(f, app, Rect::new(x, area.y + pad, w, rows));
    if carded {
        let mut card = Rect::new(area.x + 2, area.y + pad, x.saturating_sub(area.x + 4), rows);
        if inset > 0 {
            // The sound stands on the same line as the foot of the cover.
            let strip = Rect::new(card.x, card.bottom() - inset, card.width, inset);
            visual::draw_strip(f, app, status, strip);
            card.height -= inset + 1;
        }
        draw_card(f, app, status, card, p);
        let t = app.fx.song_fade(status.now_playing.as_ref().map(|t| t.id.as_str()));
        fx::fade_ink(f.buffer_mut(), card, t);
    }
    carded
}

fn draw_card(
    f: &mut ratatui::Frame,
    app: &mut App,
    status: &AudioStatus,
    area: Rect,
    p: &Palette,
) {
    let w = area.width as usize;
    let mut lines: Vec<(String, Style)> = Vec::new();
    let tall = area.height >= 8;
    let gap = || (String::new(), Style::new());
    match &status.now_playing {
        Some(t) => {
            let state = if status.loading {
                "LOADING"
            } else if status.playing {
                "NOW PLAYING"
            } else {
                "PAUSED"
            };
            // Three tiny bars that move with the bass, middle and treble.
            let bars: String = [0.06, 0.3, 0.6]
                .map(|x| {
                    let v = crate::ui::look::sample(&status.spectrum, x);
                    let v = if status.playing { ((v - 0.12) / 0.78).max(0.0) } else { 0.0 };
                    EIGHTHS[((v * 7.0) as usize + 1).min(8)]
                })
                .concat();
            let ink = if status.playing { p.accent } else { p.dim };
            lines.push((
                format!("{bars} {state}"),
                Style::new().fg(ink).add_modifier(Modifier::BOLD),
            ));
            if tall {
                lines.push(gap());
            }
            let bold = p.plain().add_modifier(Modifier::BOLD);
            let mut title = wrap(&t.title, w);
            if title.len() > 2 {
                title[1] = fit(&format!("{} {}", title[1], title[2]), w);
                title.truncate(2);
            }
            lines.extend(title.into_iter().map(|l| (l, bold)));
            lines.push((fit(&t.artist, w), Style::new().fg(p.accent)));
            if !t.album.is_empty() && t.album != "Local files" {
                lines.push((fit(&t.album, w), p.calm()));
            }
        }
        None if status.loading => {
            lines.push(("LOADING".into(), p.strong()));
            lines.push(("one moment…".into(), p.calm()));
        }
        None => {
            lines.push(("nothing playing".into(), p.plain().add_modifier(Modifier::BOLD)));
            let n = app.library.read().tracks.len();
            if n > 0 {
                let tracks = if n == 1 { "track" } else { "tracks" };
                lines.push((format!("{n} {tracks} ready on this machine"), p.calm()));
                lines.push(gap());
                for (key, what) in [
                    ("Tab", "go to your list"),
                    ("ENTER", "play the highlighted one"),
                    ("s", "shuffle · ? every key"),
                ] {
                    lines.push((fit(&format!("{key:<6} {what}"), w), p.calm()));
                }
            }
        }
    }
    if let Some(t) = &status.now_playing {
        let plays = app.play_counts.get(&t.id).copied().unwrap_or(0);
        if tall && plays > 0 {
            lines.push((fit(&format!("{} so far", plays_label(plays)), w), p.calm()));
        }
    }
    let mut chips = Vec::new();
    if status.repeat != crate::audio::RepeatMode::Off {
        chips.push(format!("repeat {}", status.repeat.label()));
    }
    if status.shuffle {
        chips.push("shuffle".into());
    }
    if app.settings.crossfade_secs > 0 {
        chips.push(format!("crossfade {}s", app.settings.crossfade_secs));
    }
    let room = |lines: &Vec<_>| (area.height as usize).saturating_sub(lines.len());
    if !chips.is_empty() && status.now_playing.is_some() && room(&lines) > 0 {
        lines.push((fit(&chips.join(" · "), w), p.calm()));
    }
    if !status.queue.is_empty() && app.tab != Tab::Queue && room(&lines) >= 3 {
        lines.push(gap());
        lines.push((
            format!("UP NEXT · {}", status.queue.len()),
            p.calm().add_modifier(Modifier::BOLD),
        ));
        for t in status.queue.iter().take(room(&lines).min(4)) {
            let text = format!("{} — {}", t.title, t.artist);
            lines.push((fit(&text, w), Style::new().fg(p.soft)));
        }
    }
    let buf = f.buffer_mut();
    for (i, (text, style)) in lines.iter().enumerate().take(area.height as usize) {
        put(buf, area.x, area.y + i as u16, w, text, *style);
    }
}

// ------------------------------------------------------------------- tabs

const TABS: [(&str, Tab); 4] = [
    ("Now Playing", Tab::NowPlaying),
    ("Lyrics", Tab::Lyrics),
    ("Queue", Tab::Queue),
    ("Visual", Tab::Visual),
];

fn draw_tabs(f: &mut ratatui::Frame, app: &mut App, area: Rect, p: &Palette) {
    app.tab_rects = draw_chips(f.buffer_mut(), area, &TABS.map(|t| t.0), |i| {
        let on = TABS[i].1 == app.tab;
        (on, on && app.focused_list == FocusList::Tabs)
    }, p);
    for (r, (_, tab)) in app.tab_rects.iter().zip(TABS) {
        app.fx.hits.push((*r, Hit::Tab(tab)));
    }
    let used = app.tab_rects.last().map_or(area.x, |r| r.right());
    let hint = "← → switch · Enter open · Tab back";
    let hint_w = cells(hint) as u16;
    if used + hint_w + 4 <= area.right() {
        let x = area.right() - hint_w;
        put(f.buffer_mut(), x, area.y, hint_w as usize, hint, Style::new().fg(p.faint));
    }
}

/// Tab chips. Only colours change between tabs, never widths: the chosen
/// one is filled, the rest sit on the raised shade. `state` answers
/// (chosen, has the keyboard).
pub(crate) fn draw_chips(
    buf: &mut Buffer,
    area: Rect,
    names: &[&str],
    state: impl Fn(usize) -> (bool, bool),
    p: &Palette,
) -> Vec<Rect> {
    let mut out = Vec::new();
    let mut x = area.x;
    for (i, name) in names.iter().enumerate() {
        let from = x;
        let (on, lit) = state(i);
        let style = if on {
            let fill = if lit { p.bright } else { p.accent };
            Style::new().fg(p.on_accent).bg(fill).add_modifier(Modifier::BOLD)
        } else {
            p.quiet().bg(p.surface)
        };
        let room = area.right().saturating_sub(x) as usize;
        x = put(buf, x, area.y, room, &format!(" {name} "), style);
        out.push(Rect::new(from, area.y, x - from, 1));
        x += 2;
    }
    out
}

// ------------------------------------------------------- the search pane

/// Bring the first tab's rows up to date: your own tracks first, then the
/// catalogue. Matching runs when the text or a source changes, not when a
/// frame is drawn.
pub(crate) fn refresh_live(app: &mut App) {
    let typed = !app.live.query.trim().is_empty();
    let library = app.library.clone();
    let lib = library.read();
    let source = if typed { &app.live.songs } else { &app.live.popular };
    let key = LiveKey {
        query: app.live.query.clone(),
        version: lib.version,
        counts: [
            app.live.songs.len(),
            app.live.popular.len(),
            app.live.downloaded.len(),
            lib.tracks.len(),
        ],
        edges: [
            source.first().map(|s| s.ytid.clone()),
            source.last().map(|s| s.ytid.clone()),
        ],
    };
    if app.fx.live_key.as_ref() != Some(&key) {
        // With nothing from the catalogue, the library gets the room.
        let locals = if source.is_empty() { 60 } else { 6 };
        app.fx.live_rows = crate::search::merged_rows(
            &app.live.query,
            &lib.tracks,
            source,
            &app.live.downloaded,
            locals,
        )
        .into_iter()
        .map(|r| match r {
            crate::search::RowRef::Local(t) => LiveRow::Local(t.clone()),
            crate::search::RowRef::Remote(s) => LiveRow::Remote(s.clone()),
        })
        .collect();
        if !typed && app.fx.live_rows.is_empty() {
            // Nothing asked for and nothing from outside: your own music,
            // most played first, then whatever is newest.
            let mut own: Vec<&Track> = lib.tracks.iter().collect();
            own.sort_by_cached_key(|t| {
                let plays = app.play_counts.get(&t.id).copied().unwrap_or(0);
                std::cmp::Reverse((plays, t.added))
            });
            let own = own.into_iter().take(20);
            app.fx.live_rows = own.map(|t| LiveRow::Local(t.clone())).collect();
        }
        app.fx.live_key = Some(key);
    }
    app.live.sel = app.live.sel.min(app.fx.live_rows.len().saturating_sub(1));
}

fn draw_live(
    f: &mut ratatui::Frame,
    app: &mut App,
    status: &AudioStatus,
    area: Rect,
    p: &Palette,
) {
    refresh_live(app);
    let focused = app.focused_list == FocusList::Live;
    let w = area.width as usize;
    let typed = !app.live.query.trim().is_empty();
    let buf = f.buffer_mut();

    // The box reads as a field you type into.
    let field = Rect::new(area.x, area.y, area.width, 1);
    app.box_rect = Some(field);
    app.fx.hits.push((field, Hit::SearchBox));
    buf.set_style(field, Style::new().bg(if focused { p.rest } else { p.surface }));
    let lit = focused || !app.live.query.is_empty();
    let mark = if lit { "▸ " } else { "  " };
    let x = put(buf, area.x, area.y, w, mark, Style::new().fg(p.accent));
    let room = w.saturating_sub(3);
    let x = if app.live.query.is_empty() {
        let hint = if focused {
            "type to search · paste a link · Tab for the list"
        } else {
            "Tab back to search · paste a link"
        };
        if focused {
            put(buf, x, area.y, 1, "▏", Style::new().fg(p.accent));
        }
        put(buf, x + 1, area.y, room, &fit(hint, room), p.quiet())
    } else {
        // Keep the end in view: that is where the typing happens.
        let mut shown = app.live.query.as_str();
        while cells(shown) > room {
            let mut it = shown.chars();
            it.next();
            shown = it.as_str();
        }
        put(buf, x, area.y, room, shown, p.plain())
    };
    if focused && !app.live.query.is_empty() {
        put(buf, x, area.y, 1, "▏", Style::new().fg(p.accent));
    }
    if area.height < 2 {
        return;
    }

    let rows = std::mem::take(&mut app.fx.live_rows);
    let locals = rows.iter().filter(|r| matches!(r, LiveRow::Local(_))).count();
    let (text, style) = if app.live.error.is_some() {
        ("couldn't reach the catalogue — your library still works".into(), p.quiet())
    } else if app.live.pending {
        (format!("{} searching…", spinner(app)), p.quiet())
    } else if typed && rows.is_empty() {
        ("nothing matched — try fewer words".into(), p.quiet())
    } else if typed {
        let remote = rows.len() - locals;
        let mine = if locals > 0 { format!("{locals} on this machine") } else { String::new() };
        let theirs = if remote > 0 { format!("{remote} to fetch") } else { String::new() };
        let sep = if locals > 0 && remote > 0 { " · " } else { "" };
        (format!("{mine}{sep}{theirs}"), Style::new().fg(p.faint))
    } else if locals > 0 {
        ("JUMP BACK IN".into(), p.quiet().add_modifier(Modifier::BOLD))
    } else if !rows.is_empty() {
        ("POPULAR RIGHT NOW".into(), p.quiet().add_modifier(Modifier::BOLD))
    } else {
        (String::new(), Style::new())
    };
    let airy = area.height >= 11;
    put(buf, area.x, area.y + 1 + u16::from(airy), w, &fit(&text, w), style);

    let gap = if airy { 3 } else { 2 };
    let list = Rect::new(area.x, area.y + gap, area.width, area.height - gap);
    let room = list.height as usize;
    let top = scroll_to(app.fx.live_top, app.live.sel, room, rows.len());
    app.fx.live_top = top;
    let row_w = area.width - u16::from(rows.len() > room);
    let playing = status.now_playing.as_ref().map(|t| t.id.as_str());
    for (n, (i, row)) in rows.iter().enumerate().skip(top).take(room).enumerate() {
        let r = Rect::new(list.x, list.y + n as u16, row_w, 1);
        let selected = i == app.live.sel;
        draw_live_row(buf, app, row, playing, r, selected, focused, p);
        app.fx.hits.push((r, Hit::LiveRow(i)));
    }
    app.fx.afterglow(buf, "live", app.live.sel, top, Rect { width: row_w, ..list }, p);
    scrollbar(buf, list, top, rows.len(), p);
    app.fx.live_rows = rows;
}

#[allow(clippy::too_many_arguments)]
fn draw_live_row(
    buf: &mut Buffer,
    app: &App,
    row: &LiveRow,
    playing: Option<&str>,
    r: Rect,
    selected: bool,
    focused: bool,
    p: &Palette,
) {
    let mut pct = None;
    let (glyph, title, artist, right, ink) = match row {
        LiveRow::Local(t) => {
            let on = playing == Some(t.id.as_str());
            let time = if t.duration_secs > 0.5 { format_mmss(t.duration_secs) } else { "".into() };
            let ink = if on { p.accent } else { p.ink };
            (if on { "♪" } else { "·" }, &t.title, &t.artist, time, ink)
        }
        LiveRow::Remote(s) => {
            pct = app.live.downloads.get(&s.ytid).copied();
            let right = match pct {
                Some(pct) => format!("↓ {pct:.0}%"),
                None => s.duration_label(),
            };
            // Not on this machine yet: clearly quieter than what is.
            ("⤓", &s.title, &s.artist, right, mix(p.ink, p.bg, 0.45))
        }
    };
    let mut style = Style::new().fg(ink);
    let mut sub = p.quiet();
    if selected {
        style = p.band(focused);
        sub = style.remove_modifier(Modifier::BOLD);
        buf.set_style(r, style);
    } else if let Some(pct) = pct {
        // The row itself fills up as the download comes in.
        let w = (r.width as f32 * (pct / 100.0).clamp(0.0, 1.0)) as u16;
        buf.set_style(Rect::new(r.x, r.y, w, 1), Style::new().bg(p.rest));
    }
    let w = r.width as usize;
    let right_w = cells(&right).max(6);
    let text_w = w.saturating_sub(2 + right_w + 2);
    let artist_w = if w >= 44 { text_w * 2 / 5 } else { text_w / 3 };
    let title_w = text_w.saturating_sub(artist_w + 2);
    put(buf, r.x, r.y, 2, glyph, if selected { style } else { sub });
    put(buf, r.x + 2, r.y, title_w, &fit(title, title_w), style);
    let x = r.x + (2 + title_w + 2) as u16;
    put(buf, x, r.y, artist_w, &fit(artist, artist_w), sub);
    let x = r.right() - (cells(&right) as u16 + 1).min(r.width);
    put(buf, x, r.y, right_w, &right, sub);
}

fn spinner(app: &App) -> char {
    const TURN: [char; 8] = ['⣾', '⣽', '⣻', '⢿', '⡿', '⣟', '⣯', '⣷'];
    TURN[(app.fx.clock() * 10.0) as usize % TURN.len()]
}

/// `eq bass boost · theme tide · zzz 12m · 1.50x`: the theme drops out
/// whole when the line is tight, never clipped.
fn draw_sound_line(buf: &mut Buffer, app: &App, status: &AudioStatus, r: Rect, p: &Palette) {
    let mut tail = String::new();
    if status.sleep_at_end {
        tail.push_str(" · zzz at track end");
    } else if let Some(d) = app.sleep_deadline {
        let secs = d.saturating_duration_since(std::time::Instant::now()).as_secs();
        tail.push_str(&format!(" · zzz {}m", secs / 60 + 1));
    }
    if status.speed > 0.0 && (status.speed - 1.0).abs() > 0.01 {
        tail.push_str(&format!(" · {:.2}x", status.speed));
    }
    let w = r.width as usize;
    let budget = w.saturating_sub(11 + cells(&tail));
    let eq = &app.settings.eq;
    let whole = format!("{eq} · theme {}", crate::ui::THEME.read().name);
    let shown = if cells(&whole) <= budget { whole } else { clip_words(eq, budget) };
    let faint = Style::new().fg(p.faint);
    let x = put(buf, r.x, r.y, w, "eq ", faint);
    let x = put(buf, x, r.y, budget, &shown, p.quiet());
    put(buf, x, r.y, w.saturating_sub((x - r.x) as usize), &tail, Style::new().fg(p.accent));
}

// ----------------------------------------------------------------- lyrics

/// Read the playing track's words once: from the file, or from what the
/// lookup brought back.
fn refresh_lyrics(app: &mut App, track: &Track) {
    if app.fx.lyrics.track != track.id {
        app.fx.lyrics = Default::default();
        app.fx.lyrics.track = track.id.clone();
        if let Some(raw) = crate::audio::decode::lyrics_for(track) {
            read_lyrics(&mut app.fx.lyrics, &raw);
            app.fx.lyrics.from_file = true;
        }
    }
    let ly = &mut app.fx.lyrics;
    if ly.from_file || !ly.timed.is_empty() || !ly.plain.is_empty() {
        return;
    }
    if let Some(hit) = app.lyrics_shared.read().get(&track.id) {
        // The answer is in, good or not: a later refetch may ask again.
        app.lyrics_pending.remove(&track.id);
        if let Some(raw) = hit.synced.as_deref().or(hit.plain.as_deref()) {
            read_lyrics(ly, raw);
        }
    }
}

fn read_lyrics(into: &mut crate::ui::fx::Lyrics, raw: &str) {
    into.timed = parse_lrc(raw);
    if into.timed.is_empty() {
        into.plain = raw
            .lines()
            .map(|l| l.trim().to_string())
            .skip_while(|l| l.is_empty())
            .collect();
    }
}

fn draw_lyrics(
    f: &mut ratatui::Frame,
    app: &mut App,
    status: &AudioStatus,
    area: Rect,
    p: &Palette,
) {
    let w = area.width as usize;
    let note = |f: &mut ratatui::Frame, head: String, rest: &[&str]| {
        let mut y = area.y + 1.min(area.height - 1);
        let accent = Style::new().fg(p.accent);
        for (i, l) in std::iter::once(head.as_str()).chain(rest.iter().copied()).enumerate() {
            for row in wrap(l, w) {
                if y < area.bottom() {
                    let style = if i == 0 { accent } else { p.quiet() };
                    put(f.buffer_mut(), area.x, y, w, &row, style);
                    y += 1;
                }
            }
        }
    };
    let Some(track) = status.now_playing.as_ref() else {
        return note(
            f,
            "lyrics go here while you listen".into(),
            &["pick a track and the line being sung lights up"],
        );
    };
    refresh_lyrics(app, track);
    if app.fx.lyrics.timed.is_empty() && app.fx.lyrics.plain.is_empty() {
        if app.lyrics_shared.read().contains_key(&track.id) {
            return note(
                f,
                "no lyrics turned up for this one".into(),
                &[
                    "checked the file and online — some songs just play without words",
                    "Press l to try again · the next track may bring them",
                ],
            );
        }
        if !app.lyrics_pending.contains(&track.id) {
            spawn_lyrics_fetch(app, &track.title, &track.artist, &track.id);
        }
        return note(
            f,
            format!("looking up lyrics for “{}”…", track.title),
            &["they'll appear here the moment they arrive"],
        );
    }

    let offset = app.lyrics_offset as f64;
    let now = status.elapsed_secs + offset;
    let App { fx, .. } = app;
    let ly = &fx.lyrics;
    let synced = !ly.timed.is_empty();
    let head = match (synced, app.lyrics_offset) {
        (true, 0) => "♪ synced lyrics · click a line to go there".to_string(),
        (true, n) => format!("♪ synced lyrics · {}{}s", if n > 0 { "+" } else { "" }, n),
        (false, _) => "♪ lyrics".into(),
    };
    let buf = f.buffer_mut();
    put(buf, area.x, area.y, w, &fit(&head, w), Style::new().fg(p.faint));
    let list = Rect::new(area.x, area.y + 1, area.width, area.height - 1);
    let room = list.height as usize;
    if room == 0 {
        return;
    }

    // Lay every line out at this width, long ones over several rows, and
    // find the row the singing is at.
    let text_w = w.saturating_sub(3).max(4);
    let active = ly.timed.iter().rposition(|(t, _)| *t <= now + 0.25);
    let mut rows: Vec<(usize, bool, String)> = Vec::new();
    let mut at = 0;
    let lines: Vec<&str> = if synced {
        ly.timed.iter().map(|(_, l)| l.as_str()).collect()
    } else {
        ly.plain.iter().map(|l| l.as_str()).collect()
    };
    for (i, l) in lines.iter().enumerate() {
        if active == Some(i) {
            at = rows.len();
        }
        let l = if l.is_empty() && synced { "♪" } else { l };
        for (k, row) in wrap(l, text_w).into_iter().enumerate() {
            rows.push((i, k == 0, row));
        }
    }
    let most = rows.len().saturating_sub(room);
    let top = if synced {
        at.saturating_sub(room * 2 / 5).min(most)
    } else {
        // No times to go by: drift through the words with the song.
        let t = (status.elapsed_secs / status.total_secs.max(1.0)).clamp(0.0, 1.0);
        (most as f64 * t).round() as usize
    };
    for (n, (i, first, text)) in rows.iter().enumerate().skip(top).take(room) {
        let y = list.y + (n - top) as u16;
        let on = synced && active == Some(*i);
        let style = if on {
            p.strong()
        } else if synced {
            // The further from the voice, the deeper into the page.
            let far = (n as f32 - at as f32).abs() / room.max(6) as f32;
            Style::new().fg(mix(p.soft, p.bg, (0.18 + far).min(0.68)))
        } else {
            Style::new().fg(p.soft)
        };
        if on && *first {
            put(buf, list.x, y, 2, "▶ ", Style::new().fg(p.accent));
        }
        put(buf, list.x + 2, y, text_w, text, style);
        if synced {
            let to = (ly.timed[*i].0 - offset).max(0.0);
            fx.hits.push((Rect::new(list.x, y, list.width, 1), Hit::Lyric(to)));
        }
    }
}

/// `(seconds, text)` pairs from LRC text, in order. A line may carry
/// several stamps (a chorus), and `[offset:±ms]` shifts the lot.
fn parse_lrc(raw: &str) -> Vec<(f64, String)> {
    let stamp = |s: &str| -> Option<f64> {
        let (m, s) = s.split_once(':')?;
        let (m, s): (f64, f64) = (m.trim().parse().ok()?, s.trim().parse().ok()?);
        (m >= 0.0 && s >= 0.0).then_some(m * 60.0 + s)
    };
    let mut out = Vec::new();
    let mut shift = 0.0;
    for line in raw.lines() {
        let mut rest = line.trim_start_matches('\u{feff}').trim();
        let mut times = Vec::new();
        while let Some((tag, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            if let Some(ms) = tag.strip_prefix("offset:") {
                shift = ms.trim().parse::<f64>().unwrap_or(0.0) / 1000.0;
            }
            let Some(t) = stamp(tag) else {
                break;
            };
            times.push(t);
            rest = after.trim_start();
        }
        // Word-by-word stamps would only be noise here.
        let mut text = String::new();
        let mut tail = rest;
        while let Some((before, after)) = tail.split_once('<') {
            text.push_str(before);
            match after.split_once('>') {
                Some((tag, after)) if stamp(tag).is_some() => tail = after,
                _ => {
                    text.push('<');
                    tail = after;
                }
            }
        }
        text.push_str(tail);
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        out.extend(times.into_iter().map(|t| (t, text.clone())));
    }
    for (t, _) in &mut out {
        *t = (*t - shift).max(0.0);
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// Kick off a background lyrics search; the shared cache is updated from
/// the worker thread and the next frame picks it up. Never blocks the UI.
pub fn spawn_lyrics_fetch(app: &mut App, title: &str, artist: &str, id: &str) {
    app.lyrics_pending.insert(id.to_string());
    let shared = app.lyrics_shared.clone();
    let (title, artist, id) = (title.to_string(), artist.to_string(), id.to_string());
    std::thread::spawn(move || {
        let (synced, plain) =
            crate::lyrics_net::fetch_from_network(&title, &artist).unwrap_or((None, None));
        // A miss is remembered too, so redraws do not hammer the service.
        shared
            .write()
            .insert(id, crate::lyrics_net::LyricsHit { synced, plain });
        // Written from a copy: the screen reads this cache every frame and
        // must never wait on the disk.
        let copy = shared.read().clone();
        crate::lyrics_net::save_cache(&copy);
    });
}

// ------------------------------------------------------------------ queue

fn draw_queue(
    f: &mut ratatui::Frame,
    app: &mut App,
    status: &AudioStatus,
    area: Rect,
    p: &Palette,
) {
    let buf = f.buffer_mut();
    let w = area.width as usize;
    let queue = &status.queue;
    if queue.is_empty() {
        let lines = [
            ("your queue is empty", p.strong()),
            ("press a on any track to line it up next", p.quiet()),
            ("s smart shuffle · e repeat", p.quiet()),
        ];
        for (i, (l, style)) in lines.into_iter().enumerate() {
            let y = area.y + 1 + i as u16;
            if y < area.bottom() {
                put(buf, area.x, y, w, &fit(l, w), style);
            }
        }
        return;
    }
    let secs: f64 = queue.iter().map(|t| t.duration_secs).sum();
    let tracks = if queue.len() == 1 { "track" } else { "tracks" };
    let mut head = format!(" · {} {tracks}", queue.len());
    if secs > 0.5 {
        head.push_str(&format!(" · {}", format_mmss(secs)));
    }
    let x = put(buf, area.x, area.y, w, "up next", p.strong());
    put(buf, x, area.y, w - 7.min(w), &fit(&head, w.saturating_sub(7)), p.quiet());

    let list = Rect::new(area.x, area.y + 1, area.width, area.height - 1);
    let (len, room) = (queue.len(), list.height as usize);
    app.queue_sel = app.queue_sel.min(len - 1);
    let top = scroll_to(app.fx.queue_top, app.queue_sel, room, len);
    app.fx.queue_top = top;
    let row_w = list.width - u16::from(len > room);
    let focused = app.focused_list != FocusList::Tabs;
    let num_w = len.to_string().len().max(2);
    let text_w = (row_w as usize).saturating_sub(2 + num_w + 2 + 9);
    let artist_w = text_w * 2 / 5;
    let title_w = text_w.saturating_sub(artist_w + 2);
    for (n, i) in (top..len.min(top + room)).enumerate() {
        let t = &queue[i];
        let r = Rect::new(list.x, list.y + n as u16, row_w, 1);
        let selected = i == app.queue_sel;
        let (style, sub) = if selected {
            let s = p.band(focused);
            buf.set_style(r, s);
            (s, s.remove_modifier(Modifier::BOLD))
        } else if i == 0 {
            (Style::new().fg(p.accent), p.quiet())
        } else {
            (Style::new().fg(p.soft), p.quiet())
        };
        put(buf, r.x, r.y, 2, if selected { "▶ " } else { "  " }, style);
        let x = put(buf, r.x + 2, r.y, num_w, &format!("{:>num_w$}", i + 1), sub) + 2;
        put(buf, x, r.y, title_w, &fit(&t.title, title_w), style);
        let ax = x + title_w as u16 + 2;
        put(buf, ax, r.y, artist_w, &fit(&t.artist, artist_w), sub);
        if t.duration_secs > 0.5 {
            let time = format_mmss(t.duration_secs);
            let tx = r.right().saturating_sub(cells(&time) as u16 + 1);
            put(buf, tx, r.y, 8, &time, sub);
        }
        app.fx.hits.push((r, Hit::QueueRow(i)));
    }
    app.fx.afterglow(buf, "queue", app.queue_sel, top, Rect { width: row_w, ..list }, p);
    scrollbar(buf, list, top, len, p);
}

// ----------------------------------------------------------------- visual

fn draw_visual(
    f: &mut ratatui::Frame,
    app: &mut App,
    status: &AudioStatus,
    area: Rect,
    p: &Palette,
) {
    let label = app.visualizer.label();
    let style = match app.visualizer {
        crate::ui::VisualizerKind::Spectrum => format!(" · {}", app.settings.viz_style),
        _ => String::new(),
    };
    let head = Rect::new(area.x, area.y, area.width, 1);
    let what = if status.now_playing.is_some() {
        format!("{label}{style}")
    } else {
        format!("{label} · wakes with the first track")
    };
    visual::rule(f.buffer_mut(), head, &fit(&what, area.width as usize), "c family · V style", p);
    let gap = 1 + u16::from(area.height > 8);
    let pane = Rect::new(
        area.x,
        area.y + gap,
        area.width,
        area.height.saturating_sub(gap + 1).max(1),
    );
    if pane.bottom() <= area.bottom() {
        visual::draw_pane(f, app, status, pane);
    }
}

// -------------------------------------------------------------- transport

/// The one transport row: times around a progress line fine enough to be
/// seen moving, the volume, and the buttons. Used by every screen that
/// shows progress, and every part of it answers to the mouse.
pub(crate) fn paint_seekbar(
    f: &mut ratatui::Frame,
    app: &mut App,
    status: &AudioStatus,
    area: Rect,
) {
    if area.width < 10 || area.height == 0 {
        return;
    }
    let p = Palette::now();
    let buf = f.buffer_mut();
    let y = area.y;
    let w = area.width as usize;
    let ink = if status.playing { p.accent } else { p.dim };
    let mut right = area.right();

    // Buttons, from the edge inward. Cramped rows give them up first.
    if w >= 40 {
        let play = if status.playing { "▶" } else { "⏸" };
        for (glyph, hit) in [("⏭", Hit::Next), (play, Hit::PlayPause), ("⏮", Hit::Prev)] {
            let x = right - 1;
            put(buf, x, y, 1, glyph, Style::new().fg(ink));
            app.fx.hits.push((Rect::new(x - 1, y, 3, 1), hit));
            right = right.saturating_sub(3);
        }
        right = right.saturating_sub(1);
    }
    // Narrow rows keep the number and leave the meter out: the space does
    // more good in the progress line.
    let segs = if w >= 50 { 8 } else { 0 };
    let label = if app.muted || status.muted {
        " MUTE".to_string()
    } else {
        format!("{:>4}%", (status.volume * 100.0).round() as u32)
    };
    let meter_w = if segs > 0 { segs + 2 + 5 } else { 5 };
    let mx = right.saturating_sub(meter_w as u16);
    let mut x = mx;
    if segs > 0 {
        let faint = Style::new().fg(p.faint);
        let on = ((status.volume * segs as f32).ceil() as usize).min(segs);
        let filled = if app.muted || status.muted { p.faint } else { p.dim };
        x = put(buf, x, y, 1, "[", faint);
        x = put(buf, x, y, segs, &"▪".repeat(on), Style::new().fg(filled));
        x = put(buf, x, y, segs, &"⋅".repeat(segs - on), faint);
        x = put(buf, x, y, 1, "]", faint);
        app.fx.hits.push((Rect::new(mx + 1, y, segs as u16, 1), Hit::Volume));
    }
    put(buf, x, y, 5, &label, p.quiet());

    // Times. What is left can be worked out from the other two, so it is
    // the one to go when the line itself would become a stub.
    let known = status.total_secs > 0.0;
    let id = status.now_playing.as_ref().map(|t| t.id.as_str());
    let pct = app.fx.seek_position(id, status.elapsed_secs, status.total_secs);
    let (elapsed, remaining, total) = if known {
        let at = match app.fx.scrub {
            Some(s) => s * status.total_secs,
            None => status.elapsed_secs,
        };
        (
            format_mmss(at),
            format!("-{}", format_mmss((status.total_secs - at).max(0.0))),
            format_mmss(status.total_secs),
        )
    } else {
        ("--:--".into(), String::new(), "--:--".into())
    };
    let space = (mx - area.x) as usize;
    let with_total = cells(&elapsed) + cells(&remaining) + cells(&total) + 5;
    let show_left = !known || space >= with_total + 10;
    let tail = match (known, show_left) {
        (true, true) => format!("{remaining} {total}"),
        (true, false) => total,
        (false, _) => total,
    };
    let x = put(buf, area.x, y, space, &elapsed, p.quiet()) + 1;
    let end = mx.saturating_sub(cells(&tail) as u16 + 2);
    if end <= x + 1 {
        app.wave_rect = None;
        return;
    }
    put(buf, end + 1, y, cells(&tail), &tail, p.quiet());

    let bar = Rect::new(x, y, end - x, 1);
    progress(buf, app, status, bar, pct as f32, &p);
    if status.now_playing.is_some() && known {
        app.wave_rect = Some(bar);
        app.fx.hits.push((bar, Hit::Seek));
    } else {
        app.wave_rect = None;
    }
}

/// The dotted line. The head grows a dot at a time, eight steps to a cell.
pub(crate) fn progress(buf: &mut Buffer, app: &App, s: &AudioStatus, bar: Rect, pct: f32, p: &Palette) {
    const HEAD: [&str; 8] = ["⠄", "⡄", "⡆", "⡇", "⣇", "⣧", "⣷", "⣿"];
    let w = bar.width as f32;
    let at = pct.clamp(0.0, 1.0) * w;
    let (full, part) = (at as usize, at.fract());
    let track = mix(p.bg, p.dim, 0.5);
    let white = p.glint;
    for i in 0..bar.width as usize {
        let x = i as f32 / w;
        let lit = if s.playing { p.sweep(x) } else { mix(p.sweep(x), p.bg, 0.35) };
        let (sym, fg) = if s.now_playing.is_none() || s.total_secs <= 0.0 {
            // Loading: a glow runs along the empty line.
            let d = (x - (app.fx.clock() * 0.7).fract() * 1.3 + 0.15).abs();
            let glow = if s.loading { (1.0 - d * 7.0).max(0.0) } else { 0.0 };
            ("⠄", mix(track, p.accent, glow))
        } else if i < full {
            // The last few cells warm toward the head.
            let near = (1.0 - (at - i as f32) / 8.0).max(0.0);
            (if s.playing { "⣿" } else { "⠶" }, mix(lit, white, near * 0.35))
        } else if i == full && part > 0.06 && s.playing {
            (HEAD[(part * 8.0) as usize % 8], mix(lit, white, 0.45))
        } else if i == full && !s.playing {
            ("⠶", mix(p.dim, white, 0.4))
        } else {
            ("⠄", track)
        };
        buf[(bar.x + i as u16, bar.y)].set_symbol(sym).set_fg(fg);
    }
}

fn draw_hints(f: &mut ratatui::Frame, app: &App, area: Rect, p: &Palette) {
    // Fall back to the short set before resorting to an ellipsis: a hint
    // row that ends mid-word teaches nothing.
    let mut hint = crate::ui::footer_hint(app);
    if cells(hint) > area.width as usize {
        hint = crate::ui::compact_footer_hint(app).unwrap_or(hint);
    }
    motif::hint_line(f.buffer_mut(), area, hint, p);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lrc_understands_the_wild() {
        let raw = "\u{feff}[ar:Someone]\n[00:10.50][01:10.50]Chorus line\n[00:05.00] <00:05.00>First <00:05.40>words\n[00:07.00]\nnot a lyric";
        let got = parse_lrc(raw);
        let want = [(5.0, "First words"), (7.0, ""), (10.5, "Chorus line"), (70.5, "Chorus line")];
        assert_eq!(got.len(), want.len(), "{got:?}");
        for (g, w) in got.iter().zip(want) {
            assert_eq!((g.0, g.1.as_str()), w);
        }
        let shifted = parse_lrc("[offset:+500]\n[00:02.00]early");
        assert_eq!(shifted[0].0, 1.5, "a positive offset shows words sooner");
    }

    #[test]
    fn the_transport_never_collides_with_its_neighbours() {
        for h in 16..90 {
            for (roomy, strip) in [(true, true), (true, false), (false, true), (false, false)] {
                let r = player_rows(h, roomy, strip);
                assert!(r.inset == 0 || r.inset + 4 < r.art, "h={h}: no room for the title");
                assert!(r.end > r.body + 1, "h={h}: no room for a list");
                assert!(r.dock < r.seek && r.seek < r.hint && r.hint < h);
                if let Some((y, sh)) = r.strip {
                    assert!(y >= r.end && y + sh <= r.dock, "h={h}: strip clear of its neighbours");
                }
            }
        }
    }

    #[test]
    fn clipped_sentences_end_on_a_word() {
        assert_eq!(clip_words("late night listening", 12), "late night…");
        assert_eq!(clip_words("short", 12), "short");
        assert_eq!(clip_words("extraordinarily", 6), "extra…");
    }
}

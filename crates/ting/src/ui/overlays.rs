//! Boxes you pick from: the command palette (Ctrl+P), instant search (/)
//! and the output device list. All filter as you type and share one look:
//! a line of text, a status line, rows, and the keys underneath.

use crate::app::App;
use crate::fuzzy::fuzzy_filter;
use crate::ui::fx::{scroll_to, Hit};
use crate::ui::look::{cells, fit, put, Palette};
use crate::ui::{motif, open_box, put_field};
use ratatui::layout::Rect;
use ratatui::style::Style;

/// Every action offered by the palette, in stable order.
pub const ACTIONS: &[&str] = &[
    "Play / pause",
    "Next track",
    "Previous track",
    "Shuffle queue",
    "Repeat: cycle off / one / all",
    "Mute / unmute",
    "Volume up",
    "Volume down",
    "Open player",
    "Open visualizers",
    "Open streaming",
    "Open discover",
    "Open listening stats",
    "Open settings",
    "Toggle spectrum strip",
    "Cycle visualizer",
    "Mini pill mode",
    "Desktop pill window",
    "Output device",
    "Fetch a link",
    "Rescan library",
    "Queue panel",
    "Lyrics view",
    "Now playing",
    "Crossfade: off",
    "Crossfade: 2s",
    "Crossfade: 4s",
    "Crossfade: 8s",
    "Quality: auto",
    "Quality: hi",
    "Quality: balanced",
    "Sleep: 15 minutes",
    "Sleep off",
    "Speed up",
    "Speed down",
    "Cycle theme",
    "Cycle equalizer",
    "Look up lyrics again",
    "New playlist",
    "Help",
    "Back to home",
    "Quit",
];

/// The key that does the same without opening the list.
fn key_of(action: &str) -> &'static str {
    match action {
        "Play / pause" => "space",
        "Next track" => "n",
        "Previous track" => "p",
        "Shuffle queue" => "s",
        "Repeat: cycle off / one / all" => "e",
        "Mute / unmute" => "0",
        "Volume up" => "+",
        "Volume down" => "-",
        "Open player" => "1",
        "Open discover" => "2",
        "Open listening stats" => "3",
        "Open settings" => "4",
        "Open visualizers" => "w",
        "Toggle spectrum strip" => "v",
        "Cycle visualizer" => "c",
        "Mini pill mode" => "m",
        "Desktop pill window" => "M",
        "Output device" => "d",
        "Fetch a link" => "F",
        "Rescan library" => "R",
        "Speed up" => "=",
        "Speed down" => ":",
        "Cycle theme" => "T",
        "Cycle equalizer" => "E",
        "Look up lyrics again" => "l",
        "New playlist" => "N",
        "Help" => "?",
        "Quit" => "q",
        _ => "",
    }
}

pub fn action_matches(query: &str, limit: usize) -> Vec<usize> {
    fuzzy_filter(query, ACTIONS.iter().copied(), limit)
}

/// One row of a pick list: a mark, the text, and what kind of thing it is.
pub(crate) struct PickRow<'a> {
    pub mark: &'a str,
    pub text: String,
    pub kind: &'a str,
}

/// Paint pick rows, the chosen one as a full-width band, and make them
/// clickable.
pub(crate) fn pick_rows<'a>(
    f: &mut ratatui::Frame,
    app: &mut App,
    area: Rect,
    first: usize,
    sel: usize,
    rows: impl Iterator<Item = PickRow<'a>>,
    hit: impl Fn(usize) -> Hit,
) {
    let p = Palette::now();
    let buf = f.buffer_mut();
    for (n, row) in rows.enumerate().take(area.height as usize) {
        let r = Rect::new(area.x, area.y + n as u16, area.width, 1);
        let on = first + n == sel;
        let (ink, quiet) = if on {
            buf.set_style(r, p.band(true));
            (p.band(true), p.band(true))
        } else {
            (Style::new().fg(p.soft), p.quiet())
        };
        let w = area.width as usize;
        let mark = if on { "▶" } else { row.mark };
        put(buf, r.x + 1, r.y, 2, mark, quiet);
        let kind_w = cells(row.kind);
        let room = w.saturating_sub(4 + kind_w + 2 * usize::from(kind_w > 0));
        put(buf, r.x + 3, r.y, room, &fit(&row.text, room), ink);
        if kind_w > 0 && w > kind_w + 12 {
            put(buf, r.right() - 1 - kind_w as u16, r.y, kind_w, row.kind, quiet);
        }
        app.fx.hits.push((r, hit(first + n)));
    }
}

pub fn draw_palette(f: &mut ratatui::Frame, app: &mut App) {
    let hits = action_matches(&app.palette_query, ACTIONS.len());
    app.palette_sel = app.palette_sel.min(hits.len().saturating_sub(1));
    let frame = f.area();
    let w = 64.min(frame.width.saturating_sub(4));
    // At most half the frame, so the box never runs to the screen floor.
    let visible = (frame.height.saturating_sub(10) as usize)
        .clamp(6, 16)
        .min(((frame.height / 2) as usize).saturating_sub(4).max(3))
        .min(hits.len().max(1));
    let start = scroll_to(
        app.palette_sel.saturating_sub(visible / 2),
        app.palette_sel,
        visible,
        hits.len(),
    );
    let below = hits.len().saturating_sub(start + visible);
    let h = (visible as u16 + 5 + u16::from(below > 0)).min(frame.height.saturating_sub(2));
    let x = frame.x + frame.width.saturating_sub(w) / 2;
    let y = frame.y + frame.height.saturating_sub(h) / 2;
    let inner = open_box(f, app, Rect::new(x, y, w, h), " Commands ");
    let p = Palette::now();
    let room = inner.width.saturating_sub(1) as usize;
    let buf = f.buffer_mut();
    put(buf, inner.x + 1, inner.y, room, "▸", Style::new().fg(p.accent));
    let at = (inner.x + 3, inner.y);
    put_field(buf, at, room.saturating_sub(3), &app.palette_query, true, &p);
    let status = if hits.is_empty() {
        "No matching command — keep typing or Esc to close".to_string()
    } else {
        format!("{} of {} commands", hits.len(), ACTIONS.len())
    };
    put(buf, inner.x + 1, inner.y + 1, room, &fit(&status, room), p.quiet());
    let list = Rect::new(inner.x, inner.y + 2, inner.width, inner.height.saturating_sub(3));
    let rows = hits.iter().skip(start).take(visible).map(|i| PickRow {
        mark: " ",
        text: ACTIONS[*i].to_string(),
        kind: key_of(ACTIONS[*i]),
    });
    let sel = app.palette_sel;
    pick_rows(f, app, list, start, sel, rows, Hit::PaletteRow);
    if below > 0 {
        let text = format!("↓ {below} more");
        let y = list.y + visible as u16;
        if y < inner.bottom() - 1 {
            put(f.buffer_mut(), inner.x + 3, y, room, &text, p.quiet());
        }
    }
    draw_keys(f, app, inner);
}

/// The box's own keys on its last inside row.
fn draw_keys(f: &mut ratatui::Frame, app: &App, inner: Rect) {
    let r = Rect::new(
        inner.x + 1,
        inner.bottom().saturating_sub(1),
        inner.width.saturating_sub(2),
        1,
    );
    motif::hint_line(f.buffer_mut(), r, crate::ui::footer_hint(app), &Palette::now());
}

/// Search box sized to its lines and anchored on the same band as every
/// other floating box: a third of the free rows above it.
pub fn search_rect(area: Rect, line_count: usize) -> Rect {
    let w = 72.min(area.width);
    let h = (line_count as u16 + 2)
        .min(area.height.saturating_sub(2))
        .max(5);
    let x = area.x + (area.width.saturating_sub(w)) / 2;
    let y = area.y + (area.height.saturating_sub(h)) / 3;
    Rect::new(x, y, w, h)
}

/// Kinds of search row, as `app.search_kinds` stores them.
const TRACK: u8 = 0;
const PLAYLIST: u8 = 1;
const COMMAND: u8 = 2;
const ALBUM: u8 = 3;
const ARTIST: u8 = 4;

/// Bring the result rows in line with the text and the library. Does the
/// matching only when one of them changed.
pub(crate) fn refresh_search(app: &mut App) {
    let library = app.library.clone();
    let lib = library.read();
    let now = (app.search_query.clone(), lib.version, lib.tracks.len());
    if app.fx.searched.as_ref() == Some(&now) {
        return;
    }
    app.fx.searched = Some(now);
    let index = &mut app.fx.index;
    if index.key != Some((lib.version, lib.tracks.len())) {
        index.key = Some((lib.version, lib.tracks.len()));
        // One query finds a song by title, artist or album.
        index.tracks = lib
            .tracks
            .iter()
            .map(|t| format!("{} — {} — {}", t.title, t.artist, t.album))
            .collect();
        let names = |of: fn(&ting_core::Track) -> &String, skip: &str| {
            let mut v: Vec<String> = lib
                .tracks
                .iter()
                .map(of)
                .filter(|s| !s.is_empty() && *s != skip)
                .cloned()
                .collect();
            v.sort_unstable();
            v.dedup();
            v
        };
        index.albums = names(|t| &t.album, "Local files");
        index.artists = names(|t| &t.artist, "Unknown artist");
    }

    app.search_results.clear();
    app.search_kinds.clear();
    app.search_labels.clear();
    let query = app.search_query.trim();
    if query.is_empty() {
        return;
    }
    let mut add = |kind: u8, label: String| {
        app.search_kinds.push(kind);
        app.search_labels.push(label);
    };
    for i in fuzzy_filter(query, index.tracks.iter().map(String::as_str), 8) {
        add(TRACK, lib.tracks[i].title.clone());
        app.search_results.push(lib.tracks[i].clone());
    }
    for i in fuzzy_filter(query, index.artists.iter().map(String::as_str), 2) {
        add(ARTIST, index.artists[i].clone());
    }
    for i in fuzzy_filter(query, index.albums.iter().map(String::as_str), 2) {
        add(ALBUM, index.albums[i].clone());
    }
    let playlists = app.playlists.read().names();
    for i in fuzzy_filter(query, playlists.iter().map(String::as_str), 3) {
        add(PLAYLIST, playlists[i].clone());
    }
    for i in fuzzy_filter(query, ACTIONS.iter().copied(), 3) {
        add(COMMAND, ACTIONS[i].to_string());
    }
}

pub fn draw_search(f: &mut ratatui::Frame, app: &mut App) {
    refresh_search(app);
    let len = app.search_kinds.len();
    app.search_sel = app.search_sel.min(len.saturating_sub(1));
    let frame = f.area();
    let note = app.fetch_log.last().map(fetch_note);
    let extra = 3 + usize::from(note.is_some());
    let room = (frame.height as usize).saturating_sub(4 + extra).clamp(1, 18);
    let visible = len.min(room);
    let area = search_rect(frame, visible + extra);
    let inner = open_box(f, app, area, " Search ");
    let p = Palette::now();
    let w = inner.width.saturating_sub(2) as usize;
    let buf = f.buffer_mut();
    put(buf, inner.x + 1, inner.y, w, "▸", Style::new().fg(p.accent));
    let at = (inner.x + 3, inner.y);
    put_field(buf, at, w.saturating_sub(2), &app.search_query, true, &p);
    let status = if app.search_query.is_empty() {
        "searches your music, playlists and commands at once".to_string()
    } else if crate::search::is_link(&app.search_query) {
        "ENTER fetches this link into your library".to_string()
    } else if len == 0 {
        format!("nothing for “{}” yet — a few letters usually finds it", app.search_query)
    } else {
        format!("{len} result{}", if len == 1 { "" } else { "s" })
    };
    put(buf, inner.x + 1, inner.y + 1, w, &fit(&status, w), p.quiet());

    let list = Rect::new(inner.x, inner.y + 2, inner.width, visible as u16);
    let start = scroll_to(app.search_sel.saturating_sub(visible / 2), app.search_sel, visible, len);
    let rows: Vec<PickRow> = (start..(start + visible).min(len))
        .map(|i| {
            let label = &app.search_labels[i];
            let (mark, kind) = match app.search_kinds[i] {
                TRACK => ("♪", ""),
                PLAYLIST => ("≡", "playlist"),
                COMMAND => ("→", "command"),
                ALBUM => ("▣", "album"),
                _ => ("◉", "artist"),
            };
            let text = match app.search_results.get(i) {
                Some(t) if app.search_kinds[i] == TRACK => format!("{label} — {}", t.artist),
                _ => label.clone(),
            };
            PickRow { mark, text, kind }
        })
        .collect();
    app.search_rects = (0..rows.len() as u16)
        .map(|n| Rect::new(list.x, list.y + n, list.width, 1))
        .collect();
    let sel = app.search_sel;
    pick_rows(f, app, list, start, sel, rows.into_iter(), Hit::SearchRow);
    if let Some(note) = note {
        let y = inner.bottom().saturating_sub(2);
        put(f.buffer_mut(), inner.x + 1, y, w, &fit(&note, w), p.quiet());
    }
    draw_keys(f, app, inner);
}

/// The latest word on a download, in plain language.
fn fetch_note(ev: &crate::fetch::FetchEvent) -> String {
    use crate::fetch::FetchEvent::*;
    match ev {
        Installing { pct } => {
            format!("setting up the download tool — {pct:.0}% (first run only)")
        }
        Installed => "the download tool is ready — fetching now".into(),
        Started { .. } => "fetching now — your new track will appear in the library".into(),
        Progress { pct } => format!("downloading… {pct:.0}%"),
        Failed { error, .. } => crate::fetch::friendly_fetch_error(error),
        Done { title, .. } => format!("got “{title}” — press Esc and it's in your library"),
    }
}

/// Pick an output device; Enter switches, Esc closes.
pub fn draw_device_chooser(f: &mut ratatui::Frame, app: &mut App) {
    let frame = f.area();
    let len = app.device_list.len();
    app.device_sel = app.device_sel.min(len.saturating_sub(1));
    let visible = len.min((frame.height as usize).saturating_sub(8).max(1));
    let w = 58.min(frame.width.saturating_sub(4));
    let area = crate::ui::center_rect(frame, w, visible.max(1) as u16 + 4);
    let inner = open_box(f, app, area, " Output device ");
    let p = Palette::now();
    let room = inner.width.saturating_sub(2) as usize;
    let title = if len == 0 {
        "No output devices found."
    } else {
        "Play through which device?"
    };
    put(f.buffer_mut(), inner.x + 1, inner.y, room, title, p.quiet());
    let list = Rect::new(inner.x, inner.y + 1, inner.width, visible as u16);
    let start = scroll_to(app.device_sel.saturating_sub(visible / 2), app.device_sel, visible, len);
    let names: Vec<String> = app.device_list.iter().skip(start).take(visible).cloned().collect();
    let rows = names.into_iter().map(|text| PickRow { mark: " ", text, kind: "" });
    let sel = app.device_sel;
    pick_rows(f, app, list, start, sel, rows, Hit::DeviceRow);
    draw_keys(f, app, inner);
}

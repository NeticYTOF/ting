//! Main player screen (layout B): sidebar lists left, now playing right,
//! spectrum strip bottom, vim-style key hints footer, tabbed views.
//! Same glyph/dotted/pill language as the splash screen.
use crate::ui::{ACCENT, BG, DIM};

use crate::app::{App, SidebarSection, Tab};
use crate::ui::art;
use crate::ui::motif;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph};
use ting_core::Track;

pub fn player_columns(area: Rect) -> Vec<Rect> {
    // Sidebar width adapts: mid-size terminals need a wider share so
    // names fit, wide ones keep a generous column for full titles, and
    // tiny ones keep the right panel usable.
    let left_pct = if area.width < 90 {
        34
    } else if area.width < 110 {
        44
    } else {
        34
    };
    Layout::horizontal([
        Constraint::Percentage(left_pct),
        Constraint::Percentage(100 - left_pct),
    ])
    .split(area)
    .iter()
    .copied()
    .collect()
}

pub fn player_art_heights(h: u16) -> (u16, u16) {
    if h >= 48 {
        (20, 3)
    } else if h >= 32 {
        (14, 3)
    } else if h >= 24 {
        (10, 3)
    } else {
        (6, 3)
    }
}

/// Every absolute frame row the Player body draws content on. The lyrics
/// and queue tabs and the empty player fill their own headline block at
/// the top of the band; the Now Playing tab spreads info and the seek
/// cluster. Empty rows are free space a toast may park in.
pub fn player_body_content(frame_h: u16, app: &App) -> std::collections::BTreeSet<u16> {
    use crate::app::Tab;
    let mut rows = std::collections::BTreeSet::new();
    if app.view != crate::app::View::Player {
        return rows;
    }
    let (art_h, spec_h) = player_art_heights(frame_h);
    let body_h = frame_h.saturating_sub(art_h + spec_h + 2).max(1);
    let tab_h = if body_h < 32 { 2 } else { 4 };
    let inner_h = body_h.saturating_sub(tab_h) as usize;
    let body_y = art_h + tab_h;
    if app.audio_status.borrow().now_playing.is_none() || app.tab != Tab::NowPlaying {
        // Lyrics copy, the queue rows and the empty welcome are a tight
        // blank-led block of at most three lines at the band head.
        for y in 0..3.min(inner_h) {
            rows.insert(body_y + y as u16);
        }
        return rows;
    }
    // The info block heads the band; the seek cluster closes it. Only
    // glyph rows count as content: the air rows between them stay free.
    let meta_rows =
        1 + usize::from(inner_h >= 5) + usize::from(inner_h >= 7) + usize::from(inner_h >= 8) * 2;
    if inner_h >= 14 {
        for y in 1..(meta_rows + 1).min(inner_h) {
            rows.insert(body_y + y as u16);
        }
        // Distributed panels close with the seek bar two rows up.
        rows.insert(body_y + inner_h.saturating_sub(2) as u16);
    } else {
        // Short panels stack tight and shed their air rows first: the
        // lead blank goes, then the one before the seek bar.
        let rows_n = meta_rows + 4;
        let trims = rows_n.saturating_sub(inner_h).min(2);
        let head = meta_rows.saturating_sub(trims);
        for y in 1..=head.min(inner_h.saturating_sub(1)) {
            rows.insert(body_y + y as u16);
        }
        let seek_at = (meta_rows + 2).saturating_sub(trims);
        if seek_at < inner_h {
            rows.insert(body_y + seek_at as u16);
        }
    }
    rows
}

pub fn draw(f: &mut ratatui::Frame, app: &mut App) {
    // One-cell margin on both sides: nothing on this screen touches the
    // terminal edge.
    let full = f.area();
    let area = Rect::new(
        full.x + 1,
        full.y,
        full.width.saturating_sub(2),
        full.height,
    );
    let cols = player_columns(area);
    let left_rows = Layout::vertical([
        Constraint::Length(2), // header pills
        Constraint::Min(10),   // lists
        Constraint::Length(2), // library switcher
    ])
    .split(cols[0]);
    let h = area.height;
    let (art_h, spec_h) = player_art_heights(h);
    let body_h = h.saturating_sub(art_h + spec_h + 2).max(1);
    let right_rows = Layout::vertical([
        Constraint::Length(art_h),
        Constraint::Length(body_h),
        Constraint::Length(spec_h),
        Constraint::Length(2),
    ])
    .split(cols[1]);

    fill_visible_tracks(app);
    motif::header(f, left_rows[0], app.pill_index, "PLAYER");
    if let Some(deadline) = app.sleep_deadline {
        let left = deadline
            .saturating_duration_since(std::time::Instant::now())
            .as_secs();
        if left == 0 {
            app.sleep_deadline = None;
        } else {
            motif::header_right(
                f,
                Rect::new(
                    left_rows[0].right().saturating_sub(22).max(left_rows[0].x),
                    left_rows[0].y,
                    22.min(right_rows[1].width),
                    1,
                ),
                &format!("sleep {}:{:02}", left / 60, left % 60),
            );
        }
    }
    // Two cells off the art panel: the header rule must not run into
    // the art frame's border.
    let side_area = Rect::new(
        left_rows[1].x + 1,
        left_rows[1].y,
        left_rows[1].width.saturating_sub(2),
        left_rows[1].height,
    );
    draw_sidebar(f, app, side_area);
    // One more cell of air at the very left so the row never reads as
    // starting at the screen edge.
    let switch_area = Rect::new(
        left_rows[2].x + 1,
        left_rows[2].y,
        left_rows[2].width.saturating_sub(1),
        left_rows[2].height,
    );
    draw_library_switcher(f, app, switch_area);
    let art_area = Rect::new(
        right_rows[0].x,
        right_rows[0].y,
        right_rows[0].width.saturating_sub(2),
        right_rows[0].height,
    );
    art::draw_art(f, app, art_area);
    draw_body(f, app, right_rows[1]);
    // Keep the strip off the panel edge the way every other row is:
    // two cells of air between the last bar and the screen margin.
    let spec_area = Rect::new(
        right_rows[2].x,
        right_rows[2].y,
        right_rows[2].width.saturating_sub(2),
        right_rows[2].height,
    );
    draw_spectrum(f, app, spec_area);
    draw_hints(f, app, right_rows[3]);
}

/// Rebuild the on-screen list for the active sidebar section. The selection
/// index always refers to this list, so Enter plays exactly what's highlighted.
/// Sorting and the artist/album filters apply to every section.
pub fn fill_visible_tracks(app: &mut App) {
    // Cache hit: same library version, sort, and filters → reuse the last
    // computed list. This is what keeps 10k+ track libraries snappy.
    let lib_ver = app.library.read().version;
    let sort_d = match app.sort_mode {
        ting_core::SortMode::Title => 0,
        ting_core::SortMode::Artist => 1,
        ting_core::SortMode::RecentlyAdded => 2,
    };
    let filt_d = {
        let mut d = 0u8;
        if app.filter_artist.is_some() {
            d += 1;
        }
        if app.filter_album.is_some() {
            d += 2;
        }
        d
    };
    let key = (lib_ver, sort_d, filt_d);
    let artist_same = app.list_cache_artist == app.filter_artist;
    let album_same = app.list_cache_album == app.filter_album;
    if app.list_cache_key == key && artist_same && album_same && !app.list_cache.is_empty() {
        app.visible_tracks = app.list_cache.clone();
        if app.selected_index >= app.visible_tracks.len() {
            app.selected_index = app.visible_tracks.len().saturating_sub(1);
        }
        return;
    }
    let computed = match app.selected_sidebar {
        SidebarSection::RecentlyPlayed => Vec::new(),
        SidebarSection::TopTracks => top_tracks(app),
        SidebarSection::TopArtists => top_artists(app),
    };
    // The Recent panel and the other sections source their rows from the
    // same library snapshot. Rebuilding Recent from play history instead
    // would trim the list to only what has played — sort and filter changes
    // would appear to drop tracks that are still in the library.
    let lib = app.library.read();
    // Trust the snapshot only while it matches the library's current
    // size AND version — a pushed-but-unbumped track still shows.
    if app.lib_snapshot.0 != lib.version || app.lib_snapshot.1.len() != lib.tracks.len() {
        app.lib_snapshot = (lib.version, std::sync::Arc::new(lib.tracks.clone()));
    }
    drop(lib);
    let mut list = match app.selected_sidebar {
        SidebarSection::RecentlyPlayed => app.lib_snapshot.1.to_vec(),
        _ if computed.is_empty() => app.lib_snapshot.1.to_vec(),
        _ => computed,
    };
    // Artist / album filters, when set.
    if let Some(artist) = app.filter_artist.clone() {
        list.retain(|t| t.artist == artist);
    }
    if let Some(album) = app.filter_album.clone() {
        list.retain(|t| t.album == album);
    }
    // Sorting.
    match app.sort_mode {
        ting_core::SortMode::Title => list.sort_by_key(|t| t.title.to_lowercase()),
        ting_core::SortMode::Artist => list.sort_by(|a, b| {
            a.artist
                .to_lowercase()
                .cmp(&b.artist.to_lowercase())
                .then(a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        }),
        ting_core::SortMode::RecentlyAdded => list.sort_by_key(|t| t.id.clone()),
    }
    app.visible_tracks = list;
    if app.selected_index >= app.visible_tracks.len() {
        app.selected_index = app.visible_tracks.len().saturating_sub(1);
    }
    app.list_cache_key = key;
    app.list_cache_artist = app.filter_artist.clone();
    app.list_cache_album = app.filter_album.clone();
    app.list_cache = app.visible_tracks.clone();
}

fn top_tracks(app: &App) -> Vec<Track> {
    let lib = app.library.read();
    let mut ranked: Vec<&ting_core::Track> = lib
        .tracks
        .iter()
        .filter(|t| app.play_counts.get(&t.id).copied().unwrap_or(0) > 0)
        .collect();
    ranked.sort_by(|a, b| {
        let ca = app.play_counts.get(&a.id).copied().unwrap_or(0);
        let cb = app.play_counts.get(&b.id).copied().unwrap_or(0);
        cb.cmp(&ca)
            .then(a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    ranked.into_iter().cloned().collect()
}

fn top_artists(app: &App) -> Vec<Track> {
    let lib = app.library.read();
    let mut counts: std::collections::HashMap<String, u32> = Default::default();
    for t in lib.tracks.iter() {
        let n = app.play_counts.get(&t.id).copied().unwrap_or(0);
        if n > 0 && !t.artist.is_empty() {
            *counts.entry(t.artist.clone()).or_insert(0) += n;
        }
    }
    let mut ranked: Vec<(String, u32)> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    ranked
        .into_iter()
        .filter_map(|(artist, _)| lib.tracks.iter().find(|t| t.artist == artist).cloned())
        .collect()
}

fn draw_sidebar(f: &mut ratatui::Frame, app: &mut App, area: Rect) {
    // Column budget scales with the sidebar: marker 2, title grows up to
    // 34 cells on wide terminals (that's where "Midnight Sta..." truncation
    // bit us), artist + last-heard take the rest with a hard floor.
    let area_w = area.width as usize;
    let usable = area_w.saturating_sub(2); // marker columns
                                           // Reserve room for " · just now " before clipping the artist, otherwise
                                           // the highlighted row runs under the art frame and the time disappears.
                                           // Narrow sidebars switch to compact labels ("now", "3m") so the
                                           // time never eats the title column.
    let compact_rel = area_w < 48;
    let rel_w = if compact_rel { 7 } else { 11 };
    let budget = usable.saturating_sub(rel_w + 4);
    // Titles carry the screen, artists support: give the title three
    // fifths of the budget so names stop clipping while artist cells
    // sit idle, and nothing reserved here goes unused.
    let title_w = (budget * 3 / 5).clamp(10, 34);
    let sub_w = budget.saturating_sub(title_w).clamp(6, 28);
    // One pass over history builds a lookup for this frame instead of a
    // linear scan per visible row — the difference that keeps 10k-track
    // lists smooth. Latest entry wins (entries are chronological).
    let mut heard_at: std::collections::HashMap<&str, u64> =
        std::collections::HashMap::with_capacity(app.scrobbles.entries.len());
    for e in app.scrobbles.entries.iter() {
        heard_at.insert(e.track_id.as_str(), e.at);
    }
    let playing_id = app
        .audio_status
        .borrow()
        .now_playing
        .as_ref()
        .map(|t| t.id.clone());
    let items: Vec<ListItem> = app
        .visible_tracks
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let selected = i == app.selected_index;
            let style = if selected {
                Style::new()
                    .fg(Color::Black)
                    .bg(ACCENT())
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::new().fg(Color::Gray)
            };
            let title = clip(&t.title, title_w);
            // The tag comes from live status, not history: the track
            // playing right now always wears it (a fresh skip has no
            // scrobble yet), and only it may say "just now" — a track
            // heard seconds ago floors at a minute so two rows never
            // both read as now.
            let heard = if playing_id.as_deref() == Some(t.id.as_str()) {
                Some("just now".to_string())
            } else {
                heard_at
                    .get(t.id.as_str())
                    .map(|at| ting_core::ScrobbleLog::relative(*at))
                    .map(|rel| {
                        if rel == "just now" {
                            "1m ago".to_string()
                        } else {
                            rel
                        }
                    })
            };
            let heard = heard.as_deref().map(|rel| {
                if compact_rel {
                    match rel.strip_suffix(" ago") {
                        Some(short) => short,
                        None if rel == "just now" => "now",
                        None => rel,
                    }
                } else {
                    rel
                }
            });
            let artist = clip(&t.artist, sub_w);
            let sub = match heard {
                Some(rel) => format!("{artist:<sub_w$} · {rel} "),
                None => format!("{artist:<sub_w$}"),
            };
            let content_w = 2 + title_w + 2 + sub.chars().count();
            let row_pad = area_w.saturating_sub(content_w);
            ListItem::new(Line::from(vec![
                Span::styled(
                    if selected { "▶ " } else { "♪ " },
                    if selected {
                        Style::new().fg(Color::Black).bg(ACCENT())
                    } else {
                        Style::new().fg(DIM())
                    },
                ),
                Span::styled(format!("{title:<title_w$}"), style),
                Span::styled(
                    format!("  {sub}{}", " ".repeat(row_pad)),
                    if selected {
                        style
                    } else {
                        Style::new().fg(DIM())
                    },
                ),
            ]))
        })
        .collect();
    let section = match app.selected_sidebar {
        SidebarSection::RecentlyPlayed => "recently played",
        SidebarSection::TopTracks => "top tracks",
        SidebarSection::TopArtists => "top artists",
    };
    let count = app.visible_tracks.len();
    let head_budget = area.width.saturating_sub(3) as usize;
    let mut head = format!(" {section} · {count} ");
    if let Some(a) = &app.filter_artist {
        head.push_str(&format!("· {} ", clip(a, 18)));
    }
    if let Some(al) = &app.filter_album {
        head.push_str(&format!("· album: {} ", clip(al, 18)));
    }
    head.push_str(&format!("· {}", app.sort_mode.label()));
    // Playlists ride in the sidebar header as a compact count strip, but
    // only when the sidebar is wide enough that nothing clips mid-word.
    if area.width >= 48 {
        let counts = app.playlists.read().with_counts();
        if !counts.is_empty() {
            let names: Vec<String> = counts
                .iter()
                .take(2)
                .map(|(name, n)| format!("{name}({n})"))
                .collect();
            head.push_str(&format!(" · {n} lists", n = names.join(" ")));
        }
    }
    head = clip(&head, head_budget.max(10));
    let block = Block::new()
        .borders(Borders::TOP)
        .border_style(Style::new().fg(DIM()))
        .title(Span::styled(
            head,
            Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
        ));
    let list = List::new(items).block(block);
    let mut state = ListState::default();
    if !app.visible_tracks.is_empty() {
        state.select(Some(app.selected_index));
    }
    f.render_stateful_widget(list, area, &mut state);
}

/// Clip to a cell budget with an ellipsis; blank becomes an em dash so
/// columns never collapse into invisible strings.
fn clip(s: &str, max: usize) -> String {
    if s.trim().is_empty() {
        return "—".into();
    }
    if s.chars().count() <= max {
        return s.to_string();
    }
    let t: String = s.chars().take(max.saturating_sub(1)).collect();
    format!("{t}…")
}

/// Ellipsis at a word boundary: a clipped sentence reads as clipped,
/// never sawn off in the middle of a word.
pub(crate) fn clip_words(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out = String::new();
    for word in s.split_whitespace() {
        let need = word.chars().count() + usize::from(!out.is_empty());
        // Reserve one cell for the ellipsis itself.
        if out.chars().count() + need + 1 > max {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    if out.is_empty() {
        let t: String = s.chars().take(max.saturating_sub(1)).collect();
        return format!("{t}…");
    }
    format!("{out}…")
}

fn draw_library_switcher(f: &mut ratatui::Frame, app: &App, area: Rect) {
    // Keep this row strictly inside the left column: on narrow terminals a
    // full "RECENT · TRACKS · ARTISTS · ←→ switch" ran into the key hints.
    let names: &[&str] = if area.width < 30 {
        &["R", "T", "A"]
    } else {
        &["RECENT", "TRACKS", "ARTISTS"]
    };
    let mut spans = Vec::new();
    for (i, name) in names.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled(" · ", Style::new().fg(DIM())));
        }
        let active = matches!(
            (app.selected_sidebar, i),
            (SidebarSection::RecentlyPlayed, 0)
                | (SidebarSection::TopTracks, 1)
                | (SidebarSection::TopArtists, 2)
        );
        spans.push(Span::styled(
            *name,
            if active {
                Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD)
            } else {
                Style::new().fg(DIM())
            },
        ));
    }
    if area.width >= 38 && !app.search_open {
        spans.push(Span::styled("   [ ] switch", Style::new().fg(DIM())));
    }
    f.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::new().bg(BG())),
        area,
    );
}

fn draw_body(f: &mut ratatui::Frame, app: &mut App, area: Rect) {
    let tab_h = if area.height < 32 { 2 } else { 4 };
    let rows = Layout::vertical([Constraint::Length(tab_h), Constraint::Min(1)]).split(area);
    let status = app.audio_status.borrow().clone();

    let titles = ["Now Playing", "Lyrics", "Queue"];
    let tab_idx = match app.tab {
        Tab::NowPlaying => 0,
        Tab::Lyrics => 1,
        Tab::Queue => 2,
    };
    // Menu-pill styling carries through from the splash: the active tab is
    // an accent pill, the rest stay dim. The row starts on the same left
    // edge as the body below it.
    let mut spans = Vec::new();
    for (i, title) in titles.iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw("  "));
        }
        if i == tab_idx {
            spans.push(Span::styled(
                format!("[{title}]"),
                Style::new()
                    .fg(Color::Black)
                    .bg(ACCENT())
                    .add_modifier(Modifier::BOLD),
            ));
        } else {
            // Same brackets, dim ink: switching tabs changes colour only,
            // never the row's width or left edge.
            spans.push(Span::styled(format!("[{title}]"), Style::new().fg(DIM())));
        }
    }
    f.render_widget(
        Paragraph::new("").style(Style::new().bg(crate::ui::BG())),
        rows[0],
    );
    f.render_widget(
        Paragraph::new(Line::from(spans)),
        Rect::new(
            rows[0].x + 2,
            rows[0].y,
            rows[0].width.saturating_sub(2),
            rows[0].height,
        ),
    );
    // Remember tab/list positions so mouse clicks and wheel scrolling act
    // on the same regions the user sees.
    app.tab_rects = (0..3)
        .map(|i| {
            let width = rows[0].width / 3;
            Rect::new(rows[0].x + i * width, rows[0].y, width, rows[0].height)
        })
        .collect();
    // The body column is inset from the panel edges; every tab shares it,
    // so titles, lists, rules and the seek bar start and end together.
    let body_area = Rect::new(
        rows[1].x + 2,
        rows[1].y,
        rows[1].width.saturating_sub(4),
        rows[1].height,
    );
    app.list_rect = Some(body_area);
    let mut seek_idx: Option<usize> = None;

    let body = match app.tab {
        Tab::NowPlaying => {
            if let Some(t) = &status.now_playing {
                let w = body_area.width as usize;
                let h = body_area.height as usize;
                // One shared left edge for the title, metadata and the seek
                // bar; tall panels spread the block across the band so no
                // dead gap opens up, short panels stack tight at the top.
                let meta = |label: &str, value: String, value_style: Style| {
                    Line::from(vec![
                        Span::styled(format!("{label:<7}"), Style::new().fg(DIM())),
                        Span::styled(value, value_style),
                    ])
                };
                let mut lines = vec![Line::from(Span::styled(
                    clip(&t.title, w),
                    Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
                ))];
                let mut has_flourish = false;
                if h >= 14 {
                    if let Some(fl) = flourish_line(t.id.as_str(), w) {
                        lines.push(fl);
                        has_flourish = true;
                    }
                }
                if h >= 5 {
                    lines.push(meta(
                        "artist",
                        clip(&t.artist, w.saturating_sub(7)),
                        Style::new().fg(Color::Gray),
                    ));
                }
                if h >= 7 {
                    lines.push(meta(
                        "album",
                        clip(&t.album, w.saturating_sub(7)),
                        Style::new().fg(Color::Gray),
                    ));
                }
                if h >= 8 {
                    let st = app.audio_status.borrow().clone();
                    let sleep = if st.sleep_at_end {
                        " · zzz at track end".to_string()
                    } else if let Some(d) = app.sleep_deadline {
                        let mins = d
                            .saturating_duration_since(std::time::Instant::now())
                            .as_secs()
                            / 60
                            + 1;
                        format!(" · zzz {mins}m")
                    } else {
                        String::new()
                    };
                    let speed = if st.speed > 0.0 && (st.speed - 1.0).abs() > 0.01 {
                        format!(" · {:.2}x", st.speed)
                    } else {
                        String::new()
                    };
                    let tail_txt = format!("{sleep}{speed}");
                    let eq_text = format!(
                        "{} · theme {}",
                        app.settings.eq,
                        crate::ui::THEME.read().name
                    );
                    lines.push(Line::from(vec![
                        Span::styled(format!("{:<7}", "eq"), Style::new().fg(DIM())),
                        Span::styled(
                            clip_words(&eq_text, w.saturating_sub(7 + tail_txt.chars().count())),
                            Style::new().fg(Color::Gray),
                        ),
                        Span::styled(tail_txt, Style::new().fg(ACCENT())),
                    ]));
                }
                if h >= 8 {
                    lines.push(meta(
                        "sound",
                        clip_words(
                            if status.audible {
                                "playing out loud"
                            } else {
                                "no speakers found yet — press d to pick a device"
                            },
                            w.saturating_sub(7),
                        ),
                        Style::new().fg(if status.audible { Color::Gray } else { DIM() }),
                    ));
                }
                // The progress cluster is air + seek bar + air: the seek bar
                // never touches the info block above or the spectrum strip
                // below, and no dotted rule is needed to separate them.
                if h >= 14 {
                    // Spread the head across the band above the cluster:
                    // the gaps above the title and between the metadata
                    // lines share the slack evenly, so the block reads as
                    // distributed instead of floating over a dead band.
                    let band = h - 3; // air, seek bar, air
                    let head = lines.len();
                    let first_seg = if has_flourish { 2 } else { 1 }; // title + flourish move together
                    let nseg = head - first_seg + 1;
                    let slack = band.saturating_sub(head);
                    let base = slack / nseg;
                    let extra = slack % nseg;
                    let mut out: Vec<Line> = Vec::with_capacity(h);
                    let push_gap = |out: &mut Vec<Line>, i: usize| {
                        for _ in 0..base + usize::from(i < extra) {
                            out.push(Line::from(""));
                        }
                    };
                    push_gap(&mut out, 0);
                    let mut idx = 0usize;
                    let mut seg = 0usize;
                    while idx < head {
                        let take = if idx == 0 { first_seg } else { 1 };
                        out.extend(lines.drain(..take));
                        idx += take;
                        seg += 1;
                        if idx < head {
                            push_gap(&mut out, seg);
                        }
                    }
                    out.push(Line::from(""));
                    seek_idx = Some(out.len());
                    out.push(seekbar_line(&status, w, app.muted));
                    out.push(Line::from(""));
                    out
                } else {
                    // Short panels stack tight at the top, still with air
                    // around the seek bar; when rows run out the lead blank
                    // goes first, then the mid one — the seek bar and its
                    // trailing blank outlive everything else.
                    let mut out = vec![Line::from("")];
                    out.extend(lines);
                    out.push(Line::from(""));
                    let mut seek_at = out.len();
                    out.push(seekbar_line(&status, w, app.muted));
                    out.push(Line::from(""));
                    while out.len() > h {
                        if out.first().is_some_and(|l| l.to_string().is_empty()) {
                            out.remove(0);
                            if seek_at > 0 {
                                seek_at -= 1;
                            }
                        } else if out.len() >= 3 && out[out.len() - 3].to_string().is_empty() {
                            out.remove(out.len() - 3);
                        } else {
                            break;
                        }
                    }
                    seek_idx = Some(seek_at);
                    out
                }
            } else {
                let w = body_area.width as usize;
                // A tight, centered welcome: every line centred by its own
                // width so the glyph, heading and hints stack on one axis.
                let centered = |text: &str, style: Style| {
                    let pad = w.saturating_sub(text.chars().count()) / 2;
                    Line::from(vec![
                        Span::raw(" ".repeat(pad)),
                        Span::styled(text.to_string(), style),
                    ])
                };
                let sub = if app.library.read().tracks.is_empty() {
                    if w >= 56 {
                        "no music yet — press o to add your folder"
                    } else {
                        "press o to add music"
                    }
                } else {
                    "♪ pick a track  ·  / search  ·  F fetch"
                };
                vec![
                    Line::from(""),
                    centered(
                        "nothing playing yet",
                        Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
                    ),
                    centered(
                        sub,
                        Style::new().fg(if app.library.read().tracks.is_empty() {
                            ACCENT()
                        } else {
                            Color::Gray
                        }),
                    ),
                ]
            }
        }
        Tab::Lyrics => {
            let budget = body_area.height.saturating_sub(1) as usize;
            if let Some(t) = &status.now_playing {
                let elapsed = status.elapsed_secs;
                // A finished fetch no longer counts as pending, so a
                // later refetch key can start a fresh lookup.
                if app.lyrics_shared.read().contains_key(&t.id) {
                    app.lyrics_pending.remove(&t.id);
                }
                match crate::audio::decode::lyrics_for(t) {
                    Some(raw) => synced_lyrics(
                        &raw,
                        elapsed + app.lyrics_offset as f64,
                        budget,
                        body_area.width as usize,
                    ),
                    None => {
                        let cached = app.lyrics_shared.read().get(&t.id).cloned();
                        match cached {
                            Some(hit) if hit.synced.is_some() || hit.plain.is_some() => {
                                let raw =
                                    hit.synced.as_deref().or(hit.plain.as_deref()).unwrap_or("");
                                synced_lyrics(
                                    raw,
                                    elapsed + app.lyrics_offset as f64,
                                    budget,
                                    body_area.width as usize,
                                )
                            }
                            Some(_) => vec![
                                Line::from(""),
                                Line::from(Span::styled(
                                    "no lyrics turned up for this one",
                                    Style::new().fg(ACCENT()),
                                )),
                                Line::from(Span::styled(
                                    "checked the file and online — some songs just play without words",
                                    Style::new().fg(DIM()),
                                )),
                                Line::from(Span::styled(
                                    "Press l to try again · the next track may bring them",
                                    Style::new().fg(DIM()),
                                )),
                            ],
                            None => {
                                if !app.lyrics_pending.contains(&t.id) {
                                    spawn_lyrics_fetch(app, &t.title, &t.artist, &t.id);
                                }
                                vec![
                                    Line::from(""),
                                    Line::from(Span::styled(
                                        format!("looking up lyrics for “{}”…", t.title),
                                        Style::new().fg(ACCENT()),
                                    )),
                                    Line::from(Span::styled(
                                        "they'll appear here the moment they arrive",
                                        Style::new().fg(DIM()),
                                    )),
                                ]
                            }
                        }
                    }
                }
            } else {
                vec![
                    Line::from(""),
                    Line::from(Span::styled(
                        "lyrics go here while you listen",
                        Style::new().fg(ACCENT()),
                    )),
                    Line::from(Span::styled(
                        "pick a track and the current line glows blue",
                        Style::new().fg(DIM()),
                    )),
                ]
            }
        }
        Tab::Queue => {
            if status.queue.is_empty() {
                vec![
                    Line::from(""),
                    Line::from(Span::styled(
                        "your queue is empty",
                        Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
                    )),
                    Line::from(Span::styled(
                        "press a on any track to line it up next",
                        Style::new().fg(DIM()),
                    )),
                    Line::from(Span::styled(
                        "s smart shuffle · e repeat",
                        Style::new().fg(DIM()),
                    )),
                ]
            } else {
                let sel = app.queue_sel.min(status.queue.len().saturating_sub(1));
                // Up-next preview sits above the list glows the next row.
                let mut rows: Vec<Line> = Vec::new();
                if let Some(next) = status.queue.first() {
                    let artist_part = format!(" — {}", next.artist);
                    // Clip the title with an ellipsis inside the remaining
                    // budget so the line never hard-truncates mid-word.
                    let t_budget =
                        (body_area.width as usize).saturating_sub(11 + artist_part.chars().count());
                    rows.push(Line::from(vec![
                        Span::styled(
                            "up next  ",
                            Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
                        ),
                        Span::styled(clip(&next.title, t_budget), Style::new().fg(Color::Gray)),
                        Span::styled(artist_part, Style::new().fg(DIM())),
                    ]));
                    rows.push(Line::from(""));
                }
                // Queue rows hold an extra inset on the right: the
                // selection band and artist column end before the panel
                // border instead of running into it.
                let row_w = body_area.width.saturating_sub(2) as usize;
                let title_w = 36.min(row_w.saturating_sub(26).max(12));
                let artist_w = 18.min(row_w.saturating_sub(title_w + 8).max(8));
                rows.extend(status.queue.iter().enumerate().map(|(i, t)| {
                    let selected = i == sel;
                    let next_up = i == 0;
                    // Clip one short of the column so a max-length title
                    // still leaves a gap before the artist column.
                    let queue_title: String =
                        format!("{:<title_w$}", clip(&t.title, title_w.saturating_sub(1)));
                    let queue_artist: String = format!("{:<artist_w$}", clip(&t.artist, artist_w));
                    let style = if selected {
                        Style::new()
                            .fg(Color::Black)
                            .bg(ACCENT())
                            .add_modifier(Modifier::BOLD)
                    } else if next_up {
                        Style::new().fg(ACCENT())
                    } else {
                        Style::new().fg(Color::Gray)
                    };
                    let marker = if selected {
                        "▶ "
                    } else if next_up {
                        "♪ "
                    } else {
                        "  "
                    };
                    // Fill the row so the selection band runs to the same
                    // right edge on every row, artist included.
                    let used = 2 + 3 + title_w + artist_w;
                    let pad = row_w.saturating_sub(used);
                    let sub_style = if selected {
                        style
                    } else {
                        Style::new().fg(DIM())
                    };
                    Line::from(vec![
                        Span::styled(
                            marker,
                            Style::new().fg(if selected { Color::Black } else { DIM() }),
                        ),
                        Span::styled(format!("{:<3}", i + 1), style),
                        Span::styled(queue_title, style),
                        Span::styled(format!("{queue_artist}{}", " ".repeat(pad)), sub_style),
                    ])
                }));
                rows
            }
        }
    };
    let block = Block::new()
        .borders(Borders::NONE)
        .style(Style::new().bg(BG()));
    f.render_widget(Paragraph::new(body).block(block), body_area);
    // Remember where the seek line landed so mouse clicks can seek.
    if app.tab == Tab::NowPlaying && status.now_playing.is_some() {
        app.wave_rect =
            seek_idx.map(|i| Rect::new(body_area.x, body_area.y + i as u16, body_area.width, 1));
    }
}

/// Render lyrics with time tags: the current line is highlighted; before the
/// first tag everything is shown plain. Plain text falls back to as-is.
fn synced_lyrics(raw: &str, elapsed: f64, budget: usize, width: usize) -> Vec<Line<'static>> {
    // Text starts after the 2-cell marker; clip with an ellipsis instead of
    // hard-truncating at the panel edge.
    let text_w = width.saturating_sub(2);
    let timed = parse_lrc(raw);
    if timed.is_empty() {
        return raw
            .lines()
            .map(|l| Line::from(Span::styled(clip(l, text_w), Style::new().fg(Color::Gray))))
            .collect();
    }
    // Index of the active line: last tag <= elapsed.
    let mut active = None;
    for (i, (t, _)) in timed.iter().enumerate() {
        if *t <= elapsed + 0.25 {
            active = Some(i);
        }
    }
    let mut out = Vec::with_capacity(11);
    out.push(Line::from(Span::styled(
        "♪ synced lyrics",
        Style::new().fg(DIM()),
    )));
    // Center a short window on the active line so the highlight stays visible.
    let total = timed.len();
    let window = budget.saturating_sub(3).clamp(2, 7).min(total);
    let start = active
        .map(|i| i.saturating_sub(window / 2))
        .unwrap_or(0)
        .min(total.saturating_sub(window));
    let end = (start + window).min(total);
    if start > 0 {
        out.push(Line::from(Span::styled(
            "  ↑ earlier lines",
            Style::new().fg(DIM()),
        )));
    }
    for (i, (_, text)) in timed.iter().enumerate().take(end).skip(start) {
        let is_active = active == Some(i);
        let style = if is_active {
            Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(Color::Rgb(120, 128, 150))
        };
        let marker = if is_active { "▶ " } else { "  " };
        out.push(Line::from(vec![
            Span::styled(marker.to_string(), Style::new().fg(ACCENT())),
            Span::styled(clip(text, text_w), style),
        ]));
    }
    if end < total {
        out.push(Line::from(Span::styled(
            "  ↓ more coming up",
            Style::new().fg(DIM()),
        )));
    }
    out
}

/// Extract `(seconds, text)` pairs from `[mm:ss(.xx)]` tags, in order.
fn parse_lrc(raw: &str) -> Vec<(f64, String)> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        let Some(rest) = trimmed.strip_prefix('[') else {
            continue;
        };
        let Some(close) = rest.find(']') else {
            continue;
        };
        let stamp = &rest[..close];
        let text = rest[close + 1..].trim().to_string();
        let Some((m, s)) = stamp.split_once(':') else {
            continue;
        };
        let (Ok(m), Ok(s)) = (m.trim().parse::<f64>(), s.trim().parse::<f64>()) else {
            continue;
        };
        out.push((m * 60.0 + s, text));
    }
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    out
}
/// The one seek bar: wave, volume meter, percent, transport. Shared by the
/// player body, the visualizer screen and the splash so no second gauge
/// is ever hand-rolled out of box-drawing glyphs.
pub(crate) fn seekbar_line(
    status: &crate::audio::AudioStatus,
    width: usize,
    muted: bool,
) -> Line<'static> {
    let pct = if status.total_secs > 0.0 {
        (status.elapsed_secs / status.total_secs).clamp(0.0, 1.0)
    } else {
        0.0
    };
    // Reserve room for the volume meter (and, when there is space, the
    // transport glyphs) before sizing the dotted wave.
    let compact = width < 58;
    // Compact rows shrink the meter to four segments; the wave's time
    // labels take 16 cells plus its four-dot floor, so reserve honestly.
    let wave_width = width.saturating_sub(if compact { 12 } else { 30 });
    let wave = motif::wave(
        pct,
        status.playing,
        wave_width,
        status.total_secs,
        status.elapsed_secs,
    );
    let segs_total = if compact { 4 } else { 8 };
    let segs = ((status.volume * segs_total as f32).ceil() as usize).min(segs_total);
    let mut meter = String::from("[");
    for i in 0..segs_total {
        meter.push(if i < segs { '▪' } else { '⋅' });
    }
    meter.push(']');
    let vol_label = if muted {
        " MUTE".to_string()
    } else if compact {
        // The wave string carries its own padding; a leading space here
        // would push the % past the panel edge on narrow terminals.
        format!("{:>3}%", (status.volume * 100.0) as u32)
    } else {
        format!(" {:>3}%", (status.volume * 100.0) as u32)
    };
    let play_pause = if status.playing { "▶" } else { "⏸" };
    let transport = if compact {
        String::new()
    } else {
        format!("   ⏮  {play_pause}  ⏭")
    };
    Line::from(vec![
        Span::styled(wave, Style::new().fg(ACCENT())),
        Span::styled(format!("  {meter}{vol_label}"), Style::new().fg(DIM())),
        Span::styled(
            transport.to_string(),
            Style::new().fg(if status.playing { ACCENT() } else { DIM() }),
        ),
    ])
}

/// Paint the shared seek bar into one row of a frame. The screen itself
/// owns placement; this only draws the bar.
pub(crate) fn paint_seekbar(
    f: &mut ratatui::Frame,
    status: &crate::audio::AudioStatus,
    area: Rect,
    muted: bool,
) {
    if area.width < 10 || area.height == 0 {
        return;
    }
    f.render_widget(
        ratatui::widgets::Paragraph::new(seekbar_line(status, area.width as usize, muted))
            .style(Style::new().bg(BG())),
        area,
    );
}

fn draw_spectrum(f: &mut ratatui::Frame, app: &App, area: Rect) {
    if !app.show_visualizer {
        return;
    }
    let status = app.audio_status.borrow().clone();
    let kind = app.visualizer;
    let live = status.now_playing.is_some() && status.playing;
    let cells = area.width as usize;
    let mut spans: Vec<Span<'static>> = Vec::with_capacity(cells);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f32())
        .unwrap_or(0.0);
    let breath = if app.settings.reduced_motion {
        0.5
    } else {
        ((t * std::f32::consts::TAU / 6.0).sin() + 1.0) * 0.5
    };
    match kind {
        crate::ui::VisualizerKind::Spectrum => {
            let blocks = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
            // One glyph per cell across the whole strip: no stranded right
            // third, and quiet bands sit on a dim block baseline instead of
            // thin underscores ragged against the filled blocks.
            for i in 0..cells {
                let band = i * status.spectrum.len() / cells.max(1);
                let b = status.spectrum[band.min(status.spectrum.len().saturating_sub(1))];
                let level = if live {
                    (b * 7.0).round() as usize
                } else {
                    let hill = ((i as f32 * 0.7).sin() + ((i as f32 * 0.31) + t).cos()) * 0.5;
                    ((hill * 0.5 + 0.5) * (1.0 + breath)).round() as usize
                };
                let frac = if cells <= 1 {
                    0.0
                } else {
                    i as f32 / (cells - 1) as f32
                };
                let sky = Color::Rgb(138, 212, 255);
                let violet = Color::Rgb(183, 156, 255);
                if level == 0 {
                    spans.push(Span::styled("▂", Style::new().fg(DIM())));
                    continue;
                }
                let bar = blocks[level.min(7)];
                let height_frac = level as f32 / 7.0;
                let horizontal = gradient_between(violet, sky, frac);
                let color = gradient_between(horizontal, sky, height_frac * 0.4);
                spans.push(Span::styled(bar.to_string(), Style::new().fg(color)));
            }
        }
        crate::ui::VisualizerKind::Waveform => {
            let dots = ['⠄', '⠆', '⠶', '⠾', '⠿', '⡿', '⣿'];
            let band_pairs = (cells / 2).min(status.spectrum.len());
            let band_pairs = band_pairs.max(1);
            for (i, b) in status.spectrum.iter().enumerate().take(band_pairs) {
                let (amp, even) = if live {
                    (*b, i % 2 == 0)
                } else {
                    let sway = ((i as f32 * 0.5) + t * 2.0).sin();
                    (((sway * 0.5 + 0.5) * (0.4 + breath * 0.6)), true)
                };
                let level = if live {
                    (amp * 6.0).round() as usize
                } else {
                    (amp * 2.5).round() as usize
                };
                let frac = i as f32 / band_pairs.max(1) as f32;
                let color =
                    gradient_between(crate::ui::ACCENT_BRIGHT(), crate::ui::ACCENT_DEEP(), frac);
                spans.push(Span::styled(
                    if even {
                        dots[level.min(6)].to_string()
                    } else {
                        " ".to_string()
                    },
                    Style::new().fg(color),
                ));
            }
        }
        crate::ui::VisualizerKind::Oscilloscope => {
            let w = cells;
            for x in 0..w {
                let ft = x as f32 / w.max(1) as f32;
                let phase = ft * std::f32::consts::TAU;
                let (amp, freq) = if live {
                    (
                        status.spectrum.iter().sum::<f32>() / status.spectrum.len() as f32,
                        3.0,
                    )
                } else {
                    (0.18 + breath * 0.22, 1.0)
                };
                let v = (amp * (phase * freq + t).sin() * 4.0).round() as i32;
                let ch = match v {
                    3.. => '▄',
                    2 => '▂',
                    1 => '▁',
                    -1 => '▔',
                    -2 => '▒',
                    -3.. => '▀',
                    _ => '─',
                };
                let color =
                    gradient_between(crate::ui::ACCENT_BRIGHT(), crate::ui::ACCENT_DEEP(), ft);
                spans.push(Span::styled(ch.to_string(), Style::new().fg(color)));
            }
        }
    }
    let block = Block::new()
        .borders(Borders::TOP)
        .border_style(Style::new().fg(DIM()))
        .title(Span::styled(
            format!(" {} ", kind.label()),
            Style::new().fg(DIM()),
        ));
    f.render_widget(Paragraph::new(Line::from(spans)).block(block), area);
}

fn gradient_between(a: Color, b: Color, f: f32) -> Color {
    let f = f.clamp(0.0, 1.0);
    if let (Color::Rgb(r1, g1, b1), Color::Rgb(r2, g2, b2)) = (a, b) {
        let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * f).round() as u8;
        Color::Rgb(mix(r1, r2), mix(g1, g2), mix(b1, b2))
    } else {
        a
    }
}

fn draw_hints(f: &mut ratatui::Frame, app: &App, area: Rect) {
    let hint = crate::ui::footer_hint(app);
    // Switch to the compact set before resorting to an ellipsis: a hint row
    // that ends mid-word teaches nothing.
    let hint = if hint.chars().count() > area.width as usize {
        crate::ui::compact_footer_hint(app).unwrap_or(hint)
    } else {
        hint
    };
    let hint = clip(hint, area.width as usize);
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(hint, Style::new().fg(DIM()))))
            .style(Style::new().bg(BG())),
        area,
    );
}

/// Kick a background lyrics search; the shared cache is updated from the
/// worker thread, and the next frame picks it up. Never blocks the UI.
pub fn spawn_lyrics_fetch(app: &mut App, title: &str, artist: &str, id: &str) {
    app.lyrics_pending.insert(id.to_string());
    let shared = app.lyrics_shared.clone();
    let (title, artist, id) = (title.to_string(), artist.to_string(), id.to_string());
    std::thread::spawn(move || {
        let hit = crate::lyrics_net::fetch_from_network(&title, &artist)
            .map(|(synced, plain)| crate::lyrics_net::LyricsHit { synced, plain });
        let mut cache = shared.write();
        match hit {
            Some(h) => {
                cache.insert(id.clone(), h);
            }
            None => {
                // Remember a miss so we don't hammer the service on redraws.
                cache
                    .entry(id.clone())
                    .or_insert_with(|| crate::lyrics_net::LyricsHit {
                        plain: None,
                        synced: None,
                    });
            }
        }
        crate::lyrics_net::save_cache(&cache);
    });
}

/// Track-change flourish: for the first seconds of a track, an accent
/// underline sweeps out from the left under the title, then fades away so
/// the screen settles into its calm resting rhythm.
fn flourish_line(track_id: &str, width: usize) -> Option<Line<'static>> {
    static LAST_ID: std::sync::LazyLock<parking_lot::Mutex<(String, u64)>> =
        std::sync::LazyLock::new(|| parking_lot::Mutex::new((String::new(), 0)));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let mut state = LAST_ID.lock();
    let started = if state.0 != track_id {
        *state = (track_id.to_string(), now);
        now
    } else {
        state.1
    };
    drop(state);
    let age_ms = now.saturating_sub(started);
    let total_ms = 2400u64;
    if age_ms >= total_ms || width < 6 {
        return None;
    }
    // Sweep across for the first half, fade for the second.
    let p = age_ms as f64 / total_ms as f64;
    let sweep = ((p * 2.0).min(1.0) * (width as f64 - 2.0)) as usize;
    let alpha = ((2.0 - p * 2.0).clamp(0.0, 1.0) * 0.7 + 0.3) as f32;
    let _ = alpha; // density conveyed by glyph choice below
    let strong = if age_ms < total_ms / 2 { '▁' } else { '▂' };
    let mut s = String::new();
    s.extend(std::iter::repeat_n(strong, sweep.max(1)));
    Some(Line::from(Span::styled(s, Style::new().fg(ACCENT()))))
}

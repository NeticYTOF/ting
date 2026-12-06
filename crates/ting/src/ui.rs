//! Terminal UI: splash (A) + player (B) layouts, input, art integration.
#![allow(non_snake_case)]
pub mod art;
pub mod artimg;
pub mod desktop_pill;
mod detail;
mod discover;
mod motif;
pub mod overlays;
mod pill;
pub mod brand;
pub mod gfx;
pub mod player;
mod playlists_ui;
pub mod settings_ui;
pub mod splash;
mod stats_ui;
pub mod viznow;

use crate::app::{App, FocusList, Tab, View};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph};
use std::future::Future;

/// Short footer key hint for the current screen and modal overlay.
pub fn footer_hint(app: &App) -> &'static str {
    if app.show_help {
        "any key closes help"
    } else if app.search_open {
        "↑↓ choose · ENTER open · Esc close"
    } else if app.palette_open {
        "↑↓ choose · ENTER run · Esc close"
    } else if app.show_fetch_prompt {
        "ENTER fetch · Esc cancel"
    } else if app.playlist_prompt.is_some() {
        "ENTER add · N new · Esc close"
    } else if app.device_chooser_open {
        "↑↓ choose · ENTER switch · Esc close"
    } else {
        match app.view {
            View::Settings => "↑↓ move · ←→ change · ? help · Esc back · q quit",
            View::Discover => "ENTER play · ? help · Esc back · q quit",
            View::Stats => "S switch view · ? help · Esc back · q quit",
            View::NowPlayingViz => "V style · c family · SPACE pause · Esc back · q quit",
            View::Splash => "←→ choose · ENTER open · ? help · q quit",
            View::AlbumDetail | View::ArtistDetail => "↑↓ choose · ENTER play · a queue · Esc back · q quit",
            View::Player => match app.tab {
                Tab::Queue => "J/K move · x remove · C clear · L save · Esc back · q quit",
                Tab::Visual => "c style · space pause · ←→ tabs · Esc back · q quit",
                Tab::Lyrics => "l refetch · Ctrl-[ ] sync · TAB view · Esc back · q quit",
                Tab::NowPlaying => match app.selected_sidebar {
                    crate::app::SidebarSection::TopTracks => {
                        "↑↓ browse · ENTER play · > sort · G/B filter · Esc back · q quit"
                    }
                    crate::app::SidebarSection::TopArtists => {
                        "↑↓ browse · ENTER artist · G filter · Esc back · q quit"
                    }
                    crate::app::SidebarSection::RecentlyPlayed => {
                        "space play/pause · n/b skip · ←→ tabs · Ctrl-←→ seek · / search"
                    }
                },
            },
        }
    }
}

/// Shorter hint set for narrow columns: same keys, fewer words, so the
/// footer never ellipsizes mid-hint. `None` where the full hint is already
/// the short one.
pub fn compact_footer_hint(app: &App) -> Option<&'static str> {
    match app.view {
        View::Player => match app.tab {
            Tab::Queue => Some("J/K move · x remove · C clear · ? help"),
            Tab::Visual => Some("c style · space pause · ←→ tabs · ? help"),
            Tab::Lyrics => Some("l refetch · TAB view · ? help"),
            Tab::NowPlaying => match app.selected_sidebar {
                crate::app::SidebarSection::TopTracks => {
                    Some("↑↓ browse · ENTER play · G/B filter · ? help")
                }
                crate::app::SidebarSection::TopArtists => Some("↑↓ browse · ENTER artist · ? help"),
                crate::app::SidebarSection::RecentlyPlayed => {
                    Some("space play/pause · n/b skip · ←→ tabs · Ctrl-←→ seek · ? help")
                }
            },
        },
        View::Settings => Some("↑↓ move · ←→ change · ? help"),
        _ => None,
    }
}

use std::pin::Pin;

pub use art::ArtState;

/// Live theme; apply_theme swaps it and every screen follows.
pub static THEME: std::sync::LazyLock<parking_lot::RwLock<ting_core::Theme>> =
    std::sync::LazyLock::new(|| {
        parking_lot::RwLock::new(ting_core::theme_by_name("midnight").unwrap())
    });

/// Album-theme runtime: when set, the effective theme is derived from the
/// current cover art and eased toward the target on track change.
pub static ALBUM_THEME: std::sync::LazyLock<parking_lot::RwLock<Option<AlbumThemeState>>> =
    std::sync::LazyLock::new(|| parking_lot::RwLock::new(None));

/// Track id whose cover palette was last requested, so entering album
/// mode mid-song still derives colours once for the current cover instead
/// of waiting for a track change.
pub static ALBUM_PALETTE_TRACK: std::sync::LazyLock<parking_lot::RwLock<Option<String>>> =
    std::sync::LazyLock::new(|| parking_lot::RwLock::new(None));

#[derive(Clone, Copy)]
pub struct AlbumThemeState {
    pub enabled: bool,
    pub from: ting_core::Theme,
    pub pub_target: ting_core::Theme,
    pub started: std::time::Instant,
}

impl AlbumThemeState {
    /// Blend from → target by eased t (0..1).
    pub fn blend(&self, t: f32) -> ting_core::Theme {
        let lerp = |a: (u8, u8, u8), b: (u8, u8, u8)| -> (u8, u8, u8) {
            let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
            (f(a.0, b.0), f(a.1, b.1), f(a.2, b.2))
        };
        ting_core::Theme {
            name: self.pub_target.name,
            accent: lerp(self.from.accent, self.pub_target.accent),
            dim: lerp(self.from.dim, self.pub_target.dim),
            bg: lerp(self.from.bg, self.pub_target.bg),
        }
    }

    /// Advance the ease and write the blended theme; no-op when settled.
    pub fn tick(&self) {
        let dur = self.started.elapsed().as_millis();
        let t = (dur as f32 / 500.0).clamp(0.0, 1.0);
        let eased = t * t * (3.0 - 2.0 * t); // smoothstep
        *THEME.write() = self.blend(eased);
    }
}

/// Is the album (art-derived) theme the active one?
pub fn album_theme_on() -> bool {
    ALBUM_THEME.read().as_ref().is_some_and(|s| s.enabled)
}

pub fn apply_theme(name: &str) {
    if let Some(t) = ting_core::theme_by_name(name) {
        *THEME.write() = t;
        // The splash art is pixels under the text layer: a new palette repaints every cell and wipes them, so it must be placed again.
        gfx::forget_all();
    }
}

/// Point the album theme at a freshly derived palette and start the ease.
pub fn set_album_palette(target: ting_core::Theme) {
    let from = THEME.read();
    let state = AlbumThemeState {
        enabled: true,
        from: *from,
        pub_target: target,
        started: std::time::Instant::now(),
    };
    drop(from);
    *ALBUM_THEME.write() = Some(state);
}

/// Leave album mode; returns the theme name to restore. Clears the
/// per-track palette key so re-entering album mode for the same cover
/// derives the palette again instead of keeping the gate shut.
pub fn disable_album_theme() -> &'static str {
    *ALBUM_THEME.write() = None;
    *ALBUM_PALETTE_TRACK.write() = None;
    "midnight"
}

/// Enable album mode with the fallback palette until real art colors
/// arrive. Used at startup and when the cycle first enters album.
pub fn start_album_theme_fallback() {
    let fallback = ting_core::Theme {
        name: "album",
        accent: (122, 162, 247),
        dim: (96, 104, 128),
        bg: (18, 20, 28),
    };
    *THEME.write() = fallback;
    *ALBUM_THEME.write() = Some(AlbumThemeState {
        enabled: true,
        from: fallback,
        pub_target: fallback,
        started: std::time::Instant::now(),
    });
}

pub fn ACCENT() -> Color {
    let (r, g, b) = THEME.read().accent;
    Color::Rgb(r, g, b)
}

/// Brighter edge of the accent: the top cell of a spectrum column.
pub fn ACCENT_BRIGHT() -> Color {
    let (r, g, b) = THEME.read().accent;
    let lift = |v: u8| (v as u16 * 65 / 100 + 255 * 35 / 100).min(255) as u8;
    Color::Rgb(lift(r), lift(g), lift(b))
}

/// Deeper accent for filled areas: derives from the same album color.
pub fn ACCENT_DEEP() -> Color {
    let (r, g, b) = THEME.read().accent;
    let dark = |v: u8| (v as u16 * 72 / 100).min(255) as u8;
    Color::Rgb(dark(r), dark(g), dark(b))
}

pub fn DIM() -> Color {
    let (r, g, b) = THEME.read().dim;
    Color::Rgb(r, g, b)
}

/// Quieter than dim: brackets and scaffolding ink that must not compete
/// with the labels they frame. Halfway between dim and the background.
pub fn DIM_FAINT() -> Color {
    let t = THEME.read();
    let mix = |d: u8, b: u8| ((d as u16 + b as u16) / 2) as u8;
    Color::Rgb(
        mix(t.dim.0, t.bg.0),
        mix(t.dim.1, t.bg.1),
        mix(t.dim.2, t.bg.2),
    )
}

pub fn BG() -> Color {
    let (r, g, b) = THEME.read().bg;
    Color::Rgb(r, g, b)
}

/// The visualizer family shown in the strip; cycles with `c`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VisualizerKind {
    #[default]
    Spectrum,
    Waveform,
    Oscilloscope,
}

impl VisualizerKind {
    pub fn next(self) -> Self {
        match self {
            VisualizerKind::Spectrum => VisualizerKind::Waveform,
            VisualizerKind::Waveform => VisualizerKind::Oscilloscope,
            VisualizerKind::Oscilloscope => VisualizerKind::Spectrum,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            VisualizerKind::Spectrum => "SPECTRUM",
            VisualizerKind::Waveform => "WAVEFORM",
            VisualizerKind::Oscilloscope => "OSCILLOSCOPE",
        }
    }
}

pub fn draw(f: &mut ratatui::Frame, app: &mut App) {
    // Graphics rects are re-recorded every frame by whichever view owns
    // them; a clear slate here means leaving a view also retires its
    // images.
    app.gfx = Default::default();
    // A toast belongs to the screen that raised it: switching views
    // retires it so stale messages never leak across screens.
    if app.last_drawn_view.is_some() && app.last_drawn_view != Some(app.view) {
        app.toast = None;
    }
    app.last_drawn_view = Some(app.view);
    if app.pill_mode {
        // Mini pill mode: pill::draw clears the screen and paints the
        // theme background itself, then parks the pill panel on it.
        pill::draw(f, app);
        if let Some((msg, at)) = &app.toast {
            if at.elapsed() < std::time::Duration::from_secs(3) {
                draw_toast(f, app, msg);
            } else {
                app.toast = None;
            }
        }
        return;
    }
    let bg = Block::new().style(Style::new().bg(BG()));
    f.render_widget(bg, f.area());
    match app.view {
        View::Splash => splash::draw(f, app),
        View::Player => player::draw(f, app),
        View::NowPlayingViz => viznow::draw(f, app),
        View::Settings => settings_ui::draw(f, app),
        View::ArtistDetail => detail::draw(f, app),
        View::AlbumDetail => detail::draw(f, app),
        View::Stats => stats_ui::draw(f, app),
        View::Discover => discover::draw(f, app),
    }
    if app.tag_edit.is_some() {
        draw_tag_edit(f, app);
    }
    if app.tour_step.is_some() {
        draw_tour(f, app);
    }
    if app.palette_open {
        overlays::draw_palette(f, app);
    }
    if app.search_open {
        overlays::draw_search(f, app);
    }
    if app.device_chooser_open {
        overlays::draw_device_chooser(f, app);
    }
    if app.playlist_prompt.is_some() {
        playlists_ui::draw(f, app);
    }
    let overlays_open = app.palette_open
        || app.search_open
        || app.playlist_prompt.is_some()
        || app.show_fetch_prompt
        || app.device_chooser_open
        || app.show_help
        || app.show_fetch_prompt
        || app.tour_step.is_some()
        || app.tag_edit.is_some();
    let toast_alive = app
        .toast
        .as_ref()
        .is_some_and(|(_, at)| at.elapsed() < std::time::Duration::from_secs(4));
    if !toast_alive {
        // Drop the stale pointer this frame: the next draw must already
        // show the unobstructed screen, so a parked toast dies with its
        // message instead of lingering one extra frame.
        app.toast = None;
    }
    if let Some((msg, _)) = &app.toast {
        if !overlays_open {
            draw_toast(f, app, msg);
        }
    }
    if app.show_fetch_prompt {
        draw_fetch_prompt(f, app);
    }
    if app.show_help {
        draw_help(f, app);
    }
}

/// Safe, small tag editor: two fields, plain instructions, no raw paths.
fn draw_tag_edit(f: &mut ratatui::Frame, app: &App) {
    let Some(edit) = &app.tag_edit else {
        return;
    };
    let w = 64.min(f.area().width.saturating_sub(2));
    let inner = w.saturating_sub(16) as usize;
    let field = |n: u8, label: &str, value: &str| {
        let style = if edit.field == n {
            Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(Color::Gray)
        };
        let shown: String = value.chars().take(inner).collect();
        // The caret is a cursor, not decoration: only the focused field
        // carries it, so exactly one caret rides the dialog at a time.
        let mut spans = vec![
            Span::styled(format!(" {label:<7} "), style),
            Span::styled(shown, style),
        ];
        if edit.field == n {
            spans.push(Span::styled("▏", style));
        }
        Line::from(spans)
    };
    let lines = vec![
        field(0, "title", &edit.title),
        field(1, "artist", &edit.artist),
        Line::from(Span::styled(
            " Tab · Ctrl-S save · Esc cancel",
            Style::new().fg(DIM()),
        )),
    ];
    let area = center_rect(f.area(), w, lines.len() as u16 + 2);
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(ACCENT()))
        .title(" Edit tags ")
        .style(Style::new().bg(Color::Rgb(24, 26, 38)));
    dim_backdrop(f);
    f.render_widget(Clear, area);
    f.render_widget(Paragraph::new(lines).block(block), area);
}

fn tour_content(step: u8) -> (&'static str, &'static [&'static str], &'static str) {
    match step {
        0 => (
            "Welcome to ting",
            &[
                "Pick a song on the left, then press Enter to play.",
                "Space pauses. n and p skip. That's enough to start.",
            ],
            "ENTER next · Esc skip",
        ),
        1 => (
            "Find anything, fast",
            &[
                "Press / and type a few letters — title, artist or album.",
                "Paste a link there and press Enter to fetch it.",
            ],
            "ENTER next · Esc skip",
        ),
        2 => (
            "Keep the good ones",
            &[
                "Press a to queue a track, P to add it to a playlist.",
                "Tab switches Now Playing, Lyrics and Queue.",
            ],
            "ENTER next · Esc skip",
        ),
        _ => (
            "Make it yours",
            &[
                "T changes colors, o opens settings, V changes the visuals.",
                "Press ? whenever you want the full key list.",
            ],
            "ENTER next · Esc skip",
        ),
    }
}

fn wrap_words(text: &str, max: usize) -> Vec<String> {
    let mut rows = Vec::new();
    let mut row = String::new();
    for word in text.split_whitespace() {
        let needed = word.chars().count() + usize::from(!row.is_empty());
        if !row.is_empty() && row.chars().count() + needed > max {
            rows.push(std::mem::take(&mut row));
        }
        if !row.is_empty() {
            row.push(' ');
        }
        row.push_str(word);
    }
    if !row.is_empty() {
        rows.push(row);
    }
    rows
}

/// Wrapped tour lines for a given inner width. Exposed so render tests can
/// assert every line fits before checking the frame.
pub fn tour_lines(step: u8, inner_w: usize) -> Vec<String> {
    let (title, body, hint) = tour_content(step);
    let mut lines = vec![title.to_string()];
    for row in body {
        lines.extend(wrap_words(row, inner_w.max(8)));
    }
    lines.push(hint.to_string());
    lines
}

/// Compact tour rectangle, centred horizontally and placed just below the
/// top info strip so the wordmark remains visible below it.
pub fn tour_rect(area: Rect, step: u8) -> Rect {
    let w = 60.min(area.width.saturating_sub(4)).max(12);
    let inner = w.saturating_sub(4) as usize;
    let h = (tour_lines(step, inner).len() as u16 + 2).min(area.height.saturating_sub(2));
    let x = area.x + (area.width.saturating_sub(w)) / 2;
    Rect::new(x, area.y + 4, w, h)
}

/// A four-step, twenty-second first-run tour. Plain language, one idea per
/// screen, always skippable; finishing it is remembered in settings.
fn draw_tour(f: &mut ratatui::Frame, app: &mut App) {
    let Some(step) = app.tour_step else {
        return;
    };
    let area = tour_rect(f.area(), step);
    let inner = area.width.saturating_sub(4) as usize;
    let text_lines = tour_lines(step, inner);
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(ACCENT()))
        .title(format!(" A quick tour · {}/4 ", step + 1))
        .style(Style::new().bg(Color::Rgb(24, 26, 38)));
    let pad = Span::raw(" ");
    let mut lines = Vec::new();
    for (i, row) in text_lines.iter().enumerate() {
        let style = if i == 0 {
            Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD)
        } else if i + 1 == text_lines.len() {
            Style::new().fg(Color::Gray)
        } else {
            Style::new().fg(Color::White)
        };
        lines.push(Line::from(vec![
            pad.clone(),
            Span::styled(row.clone(), style),
        ]));
    }
    // No backdrop for the tour: it walks the splash, so the wordmark and
    // art stay alive behind the box.
    f.render_widget(Clear, area);
    f.render_widget(Paragraph::new(lines).block(block), area);
}

/// Dim every cell behind a modal overlay: foregrounds sink toward the
/// background and backgrounds deepen, so the screen reads as present but
/// recessed instead of either untouched or wiped to black.
pub fn dim_backdrop(f: &mut ratatui::Frame) {
    // Modal backdrop: keep the underlying screen's glyphs in place and
    // sink every colour toward the background, so it stays faintly
    // visible behind the box instead of being wiped flat.
    let area = f.area();
    let buf = f.buffer_mut();
    let shade = |c: Color| -> Color {
        match c {
            Color::Rgb(r, g, b) => Color::Rgb(r / 3, g / 3, b / 3),
            Color::White => Color::Rgb(90, 92, 110),
            Color::Gray => Color::Rgb(58, 60, 74),
            Color::DarkGray => Color::Rgb(42, 44, 56),
            other => other,
        }
    };
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            let cell = &mut buf[(x, y)];
            let fg = shade(cell.fg);
            let bg = shade(cell.bg);
            cell.set_fg(fg);
            cell.set_bg(bg);
        }
    }
}

pub fn toast_rect(frame: Rect, app: &App, line_count: usize, text_w: usize) -> Rect {
    // Sized to the message: border + one cell of padding each side.
    let w = ((text_w as u16) + 4)
        .max(24)
        .min(frame.width.saturating_sub(4));
    let h = (line_count as u16 + 2)
        .min(frame.height.saturating_sub(2))
        .max(3);
    // Float just above the bottom chrome of the current screen so the
    // toast never covers the progress row or the footer hints.
    let lift = match app.view {
        View::Splash => 2,
        // Player chrome is hints + a spectrum strip + the progress cluster
        // (air, seek bar, air): lift past all of it so the toast never sits
        // on the seek bar or the visualizer.
        View::Player => 6 + crate::ui::player::player_art_heights(frame.height).1,
        // The showcase visualizer's mirrored style paints its lowest
        // rows right up to the chrome: one extra row of air keeps the
        // toast box clear of them (pass 41, fix 3).
        View::NowPlayingViz => 4,
        View::Settings => 2,
        View::Stats => 3,
        View::Discover => 2,
        View::AlbumDetail | View::ArtistDetail => 3,
    };
    let x = frame.x + (frame.width.saturating_sub(w)) / 2;
    let above_chrome = Rect::new(x, frame.bottom().saturating_sub(h + lift), w, h);
    // The showcase visualizer (pass 43, fix 1): its visuals paint the
    // whole width down to the bottom chrome, so the toast parks in the
    // frame's top air — over the pill gap, covering nothing, never
    // kissing the lowest bars.
    if app.view == View::NowPlayingViz {
        return Rect::new(x, frame.y + 3, w, h);
    }
    if app.view != View::Player {
        return above_chrome;
    }
    let lane = crate::ui::player::player_toast_lane_rows(frame.height, h);
    if lane.len() as u16 == h {
        let y = lane.start.min(frame.bottom().saturating_sub(h));
        return Rect::new(x, y.max(frame.y), w, h);
    }
    above_chrome
}

fn toast_lines(msg: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in msg.split_whitespace() {
        if !current.is_empty() && current.chars().count() + 1 + word.chars().count() > width {
            lines.push(std::mem::take(&mut current));
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}
fn draw_toast(f: &mut ratatui::Frame, app: &App, msg: &str) {
    // Wrap to the narrowest width that still fits the message, so the box
    // hugs its text instead of spanning an arbitrary band.
    let max_inner = f.area().width.saturating_sub(8) as usize;
    let msg_w = msg.chars().count();
    let inner = msg_w.min(max_inner).max(20);
    let mut lines = toast_lines(msg, inner);
    let text_w = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
    let area = if app.pill_mode {
        // In pill mode the toast parks right beside the pill: one row of
        // air between them, same corner, so the message and the pill always
        // read as one unit and the toast never covers the pill's text.
        let w = (text_w as u16 + 4)
            .max(24)
            .min(f.area().width.saturating_sub(4));
        let h = (lines.len() as u16 + 2)
            .min(f.area().height.saturating_sub(2))
            .max(3);
        let screen = f.area();
        let corner = app.settings.pill.corner.as_str();
        let pill = pill::pill_rect(screen, corner);
        let max_x = screen.right().saturating_sub(w + 2);
        let x = if corner.ends_with("left") {
            pill.x
        } else {
            pill.right().saturating_sub(w)
        };
        let x = if max_x <= screen.x + 2 {
            screen.x + 1
        } else {
            x.clamp(screen.x + 2, max_x)
        };
        let y = if corner.starts_with("top") {
            (pill.bottom() + 1).min(screen.bottom().saturating_sub(h + 1))
        } else {
            pill.y.saturating_sub(h + 1).max(screen.y + 1)
        };
        Rect::new(x, y, w, h)
    } else {
        toast_rect(f.area(), app, lines.len(), text_w)
    };
    let h = area.height;
    if lines.len() > h.saturating_sub(2) as usize {
        lines.truncate((h - 2) as usize);
        if let Some(last) = lines.last_mut() {
            let trimmed: String = last
                .chars()
                .take(inner.saturating_sub(1))
                .collect::<String>()
                .trim_end()
                .to_string();
            *last = format!("{trimmed}…");
        }
    }
    // Chip, not slab: the border cells keep the screen background so no
    // halo rectangle shows outside the rounded border; only the inside is
    // filled, with one cell of air between text and border.
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(ACCENT()))
        .style(Style::new().bg(BG()));
    let inside = block.inner(area);
    // The chip fill follows the live theme: a surface one shade lighter
    // than the bg (accent-tinted), so album palettes carry into toasts
    // instead of a fixed navy slab.
    let surface = {
        let (br, bg_, bb) = THEME.read().bg;
        let (ar, ag, ab) = THEME.read().accent;
        let lift = |b: u8, a: u8| ((b as u16 + ((a as u16 * 3) / 8)) as u16).min(255) as u8;
        Color::Rgb(lift(br, ar), lift(bg_, ag), lift(bb, ab))
    };
    let text = Paragraph::new(
        lines
            .into_iter()
            .map(|l| Line::from(Span::styled(l, Style::new().fg(Color::White))))
            .collect::<Vec<_>>(),
    )
    .style(Style::new().bg(surface))
    .alignment(ratatui::layout::Alignment::Center);
    f.render_widget(Clear, area);
    f.render_widget(block, area);
    f.render_widget(text, inside);
}

fn draw_fetch_prompt(f: &mut ratatui::Frame, app: &App) {
    // Keep clear of the right column (pass 51): a surface with a
    // cover frame gets the prompt centred wholly inside its left
    // column with a 1-col gap to the seam — the box never touches the
    // art frame, at any size.
    let screen = f.area();
    let plays_right = matches!(
        app.view,
        View::Player | View::AlbumDetail | View::ArtistDetail | View::Stats | View::Discover
    );
    let area = if plays_right {
        // Dock to the page's own left margin (pass 54): the box opens
        // on the content column (col 2), same edge as the lists, and
        // keeps a clear column to the cover frame's seam.
        let cols = crate::ui::player::player_columns(screen);
        let left = cols[0];
        let seam_gap = 1u16;
        let w_box = left
            .width
            .saturating_sub(2 + seam_gap)
            .clamp(8, 60);
        let x = 2 + (left.width.saturating_sub(2).saturating_sub(w_box + seam_gap)) / 2;
        let y = screen.y + (screen.height.saturating_sub(4)) / 3;
        Rect::new(x, y, w_box, 4)
    } else {
        center_rect(screen, 60.min(screen.width.saturating_sub(4)), 4)
    };
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(ACCENT()))
        .title(" Fetch a link ")
        .style(Style::new().bg(Color::Rgb(28, 30, 44)));
    let lines = vec![
        Line::from(Span::styled(
            // One pad column off the border (pass 58) and still
            // whole in the narrowest box.
            " Paste URL · ENTER fetch · Esc cancels ",
            Style::new().fg(DIM()),
        )),
        Line::from(vec![
            Span::styled("  > ", Style::new().fg(ACCENT())),
            Span::styled(app.fetch_prompt_text.clone(), Style::new().fg(Color::White)),
            Span::styled("_", Style::new().fg(ACCENT())),
        ]),
    ];
    dim_backdrop(f);
    f.render_widget(Clear, area);
    f.render_widget(Paragraph::new(lines).block(block), area);
}

/// Help box sized to its content, with a one-row header gap.
pub fn help_rect(area: Rect, line_count: usize) -> Rect {
    let w = 72.min(area.width);
    let h = (line_count as u16 + 2)
        .min(area.height.saturating_sub(2))
        .max(8);
    let x = area.x + (area.width.saturating_sub(w)) / 2;
    let y = area.y + 1 + area.height.saturating_sub(1).saturating_sub(h) / 3;
    Rect::new(x, y, w, h)
}
fn draw_help(f: &mut ratatui::Frame, app: &App) {
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(ACCENT()))
        .title(" Keys — any key closes ")
        .style(Style::new().bg(Color::Rgb(24, 26, 38)));

    let compact = f.area().height < 36;
    let global: &[(&str, &str)] = if compact {
        &[
            ("SPACE n p", "play/pause/next/prev"),
            ("← →  Ctrl← →", "tabs · seek"),
            ("+ -  = : 0", "volume · speed · mute"),
            ("/ j ; i ^P", "search · jump · palette"),
            ("m M , .", "pill · park"),
            ("s e t z", "shuffle · repeat · sleep"),
            ("V d F R", "style · device · fetch · rescan"),
            ("o S T E", "settings · stats · theme · EQ"),
            ("N P U Ctrl-E", "playlists · add · undo · tag edit"),
            ("D q", "discover · quit"),
        ]
    } else {
        &[
            ("SPACE n p", "play / pause / next / prev"),
            ("← →  Ctrl← →", "tabs · seek"),
            ("+ -  = : 0", "volume · speed · mute"),
            ("/", "search music, playlists, commands"),
            ("j  ; i ^P", "jump · command palette"),
            ("m M  , .", "mini / desktop pill · park"),
            ("s  e", "smart shuffle · repeat"),
            ("t  z", "sleep · sleep-at-end"),
            ("V", "cycle visualizer style"),
            ("d  F  R", "device · fetch link · rescan"),
            ("o  S", "settings · stats"),
            ("T  E", "theme · cycle sound shape"),
            ("N  P  U", "new playlist · add · undo"),
            ("Ctrl-E", "edit tags · Ctrl-Z undo"),
            ("D", "discover — listen again"),
            ("q", "back / quit"),
        ]
    };
    let mut lines = vec![section(" everywhere ")];
    lines.extend(global.iter().map(|(k, w)| hint(k, w)));
    match app.view {
        View::Splash => {
            lines.push(section(" splash "));
            lines.extend(
                [("← →", "choose pill"), ("ENTER", "open that view")]
                    .iter()
                    .map(|(k, w)| hint(k, w)),
            );
        }
        View::Player => {
            lines.push(section(match app.tab {
                Tab::NowPlaying => " player · now playing ",
                Tab::Lyrics => " player · lyrics ",
                Tab::Queue => " player · queue ",
                Tab::Visual => " player · visual ",
            }));
            let rows: &[(&str, &str)] = match app.tab {
                Tab::NowPlaying => &[
                    ("↑ ↓", "browse the sidebar list"),
                    ("[ ]", "switch Recent / Tracks / Artists"),
                    ("ENTER", "play the selected track"),
                    ("a", "queue the selected track"),
                    ("TAB", "next tab — Now Playing / Lyrics / Queue / Visual"),
                    ("c", "cycle visualizer kind"),
                    ("v", "toggle the visualizer strip"),
                    ("s", "smart shuffle — unheard first"),
                    ("j", "jump straight to any song"),
                    ("g", "open this track's album"),
                    (">", "change sort: name / artist / newest"),
                    ("G / B !", "filter to this artist / album · clear"),
                ],
                Tab::Lyrics => &[
                    ("TAB", "next tab — Now Playing / Lyrics / Queue / Visual"),
                    ("Ctrl-[ ]", "shift sync earlier / later"),
                    ("l", "look up these lyrics again"),
                ],
                Tab::Visual => &[
                    ("c", "cycle visualizer style"),
                    ("TAB", "move on to the next tab"),
                    ("ESC", "back"),
                ],
                Tab::Queue => &[
                    ("↑ ↓", "choose a queue row"),
                    ("J / K", "move the chosen row"),
                    ("x", "remove the chosen row"),
                    ("C", "clear the queue"),
                    ("L", "save the queue as a playlist"),
                    ("s", "smart shuffle"),
                    ("e", "repeat off / one / all"),
                ],
            };
            lines.extend(rows.iter().map(|(k, w)| hint(k, w)));
        }
        View::ArtistDetail | View::AlbumDetail => {
            lines.push(section(" detail "));
            lines.extend(
                [
                    ("↑ ↓", "choose a track"),
                    ("ENTER", "play the chosen track"),
                    ("a", "queue the chosen track"),
                    ("Esc", "back to the player"),
                ]
                .iter()
                .map(|(k, w)| hint(k, w)),
            );
        }
        View::Discover => {
            lines.push(section(" discover "));
            lines.extend(
                [("ENTER", "play the newest find"), ("Esc", "back")]
                    .iter()
                    .map(|(k, w)| hint(k, w)),
            );
        }
        View::NowPlayingViz => {
            lines.push(section(" full-screen player "));
            lines.extend(
                [
                    ("w", "open the full-screen player"),
                    ("V", "cycle the visual style"),
                    ("c", "cycle the visual family"),
                    ("SPACE", "play or pause"),
                    ("Esc", "back"),
                ]
                .iter()
                .map(|(k, w)| hint(k, w)),
            );
        }
        View::Stats => {
            lines.push(section(" stats "));
            lines.extend(
                [("S", "back to the player"), ("q", "home")]
                    .iter()
                    .map(|(k, w)| hint(k, w)),
            );
        }
        View::Settings => {
            lines.push(section(" settings "));
            lines.extend(
                [
                    ("↑ ↓", "choose a row"),
                    ("← →", "change the value"),
                    ("A", "add a folder or art CLI path"),
                    ("D", "remove the last music folder"),
                    ("Esc", "back to splash"),
                ]
                .iter()
                .map(|(k, w)| hint(k, w)),
            );
        }
    }
    let area = help_rect(f.area(), lines.len());
    dim_backdrop(f);
    f.render_widget(Clear, area);
    f.render_widget(Paragraph::new(lines).block(block), area);
}
fn section(label: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(
            " ▛▀ ",
            Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            label.to_string(),
            Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" ▀▜", Style::new().fg(DIM())),
    ])
}

fn hint(key: &str, what: &str) -> Line<'static> {
    // Fixed 14-cell key column with a single gutter. Keys are clipped
    // cleanly and descriptions never start inside the key column.
    let key_cell: String = key.chars().take(14).collect();
    Line::from(vec![
        Span::styled(
            format!("{key_cell:<14}  "),
            Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
        ),
        Span::styled(what.to_string(), Style::new().fg(Color::Gray)),
    ])
}

fn open_palette(app: &mut App) {
    // Ctrl-P is a global escape hatch: clear every overlay, then show the
    // command palette so no stale art or text bleeds through.
    app.show_help = false;
    app.search_open = false;
    app.search_query.clear();
    app.search_results.clear();
    app.playlist_prompt = None;
    app.tag_edit = None;
    app.show_fetch_prompt = false;
    app.device_chooser_open = false;
    app.tour_step = None;
    app.tour_at = None;
    app.palette_open = true;
    app.palette_query.clear();
    app.palette_sel = 0;
}

fn center_rect(r: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(r.width);
    let h = h.min(r.height);
    let x = r.x + (r.width - w) / 2;
    let y = r.y + (r.height.saturating_sub(h)) / 3;
    Rect::new(x, y, w, h)
}

/// A search query that looks like a link is a fetch request.
pub fn is_fetch_url(s: &str) -> bool {
    let s = s.trim();
    s.starts_with("http://") || s.starts_with("https://")
}

/// Enter in the live box: a link fetches; a local row plays; a greyed
/// catalogue row downloads and plays the moment it lands.
fn live_enter(app: &mut App) {
    let text = app.live.query.trim().to_string();
    if text.is_empty() {
        return;
    }
    if crate::search::is_link(&text) {
        let _ = app
            .fetch_cmds
            .send(crate::fetch::FetchCommand::Fetch {
                url: text.clone(),
                meta: None,
            });
        app.toast = Some((
            "fetching that link — it lands in your library".into(),
            std::time::Instant::now(),
        ));
        app.live.clear_query();
        return;
    }
    match app.live_selected() {
        Some(crate::app::LiveSelection::Local(t)) => {
            let _ = app.audio_cmd.send(crate::audio::AudioCommand::Play(t));
        }
        Some(crate::app::LiveSelection::Remote(s)) => {
            if app.live.downloads.contains_key(&s.ytid) {
                return;
            }
            app.live.downloads.insert(s.ytid.clone(), 0.0);
            let url = s.watch_url();
            // Carry the row's identity into the fetch: the engine names
            // files after the video, so title, artist, album and the
            // square cover come from here, not from the download.
            let meta = crate::fetch::FetchMeta {
                title: s.title.clone(),
                artist: s.artist.clone(),
                album: s.album.clone(),
                thumb: s.thumb.clone(),
            };
            app.live.fetch_meta = Some(meta.clone());
            let _ = app
                .fetch_cmds
                .send(crate::fetch::FetchCommand::Fetch {
                    url,
                    meta: Some(meta),
                });
            app.toast = Some((
                format!("fetching “{}” — it plays the moment it lands", s.title),
                std::time::Instant::now(),
            ));
        }
        None => {}
    }
}

pub async fn on_key(app: &mut App, key: KeyEvent) {
    if key.code == KeyCode::Char('p') && key.modifiers.contains(KeyModifiers::CONTROL) {
        open_palette(app);
        return;
    }
    // Tab belongs to the box⇄list handoff on the first tab, so the tab
    // strip answers to Ctrl-Tab (and Shift with it for the other way).
    if key.code == KeyCode::Tab && key.modifiers.contains(KeyModifiers::CONTROL) {
        app.tab = if key.modifiers.contains(KeyModifiers::SHIFT) {
            match app.tab {
                Tab::NowPlaying => Tab::Visual,
                Tab::Lyrics => Tab::NowPlaying,
                Tab::Queue => Tab::Lyrics,
                Tab::Visual => Tab::Queue,
            }
        } else {
            match app.tab {
                Tab::NowPlaying => Tab::Lyrics,
                Tab::Lyrics => Tab::Queue,
                Tab::Queue => Tab::Visual,
                Tab::Visual => Tab::NowPlaying,
            }
        };
        if app.tab == Tab::NowPlaying {
            app.focused_list = FocusList::Live;
        }
        return;
    }
    if key.code == KeyCode::Char('e') && key.modifiers.contains(KeyModifiers::CONTROL) {
        let track = app
            .visible_tracks
            .get(app.selected_index)
            .cloned()
            .or_else(|| app.audio_status.borrow().now_playing.clone());
        if let Some(track) = track {
            app.tag_edit = Some(crate::app::TagEdit {
                title: track.title.clone(),
                artist: track.artist.clone(),
                original: (track.title.clone(), track.artist.clone()),
                field: 0,
                track,
            });
        } else {
            app.toast = Some((
                "Pick a track to edit first".into(),
                std::time::Instant::now(),
            ));
        }
        return;
    }
    if key.code == KeyCode::Char('z')
        && key.modifiers.contains(KeyModifiers::CONTROL)
        && app.tag_undo.is_some()
    {
        let undo = app.tag_undo.take().expect("undo checked");
        if let Some(path) = undo.track.path.clone() {
            if let Ok((old_title, old_artist)) =
                crate::tag_edit::write_tags(&path, &undo.track.title, &undo.track.artist)
            {
                let lib = app.library.clone();
                let id = undo.track.id.clone();
                let (title, artist) = (undo.track.title.clone(), undo.track.artist.clone());
                tokio::spawn(async move {
                    let mut guard = lib.write();
                    if let Some(t) = guard.tracks.iter_mut().find(|t| t.id == id) {
                        t.title = title;
                        t.artist = artist;
                    }
                    guard.bump();
                });
                app.tag_undo = Some(crate::app::TagEdit {
                    title: old_title,
                    artist: old_artist,
                    original: undo.original.clone(),
                    field: 0,
                    track: undo.track.clone(),
                });
                app.toast = Some(("Tag restored".into(), std::time::Instant::now()));
            }
        }
        return;
    }
    if app.tour_step.is_some() {
        match key.code {
            KeyCode::Char(' ') => {
                let step = app.tour_step.unwrap_or(0) + 1;
                if step >= 4 {
                    app.tour_step = None;
                    app.tour_at = None;
                    app.settings.tour_seen = true;
                    let _ = app.settings.save();
                    app.toast = Some((
                        "You're all set — press ? for every key".into(),
                        std::time::Instant::now(),
                    ));
                } else {
                    app.tour_step = Some(step);
                    app.tour_at = Some(std::time::Instant::now());
                }
            }
            KeyCode::Esc | KeyCode::Char('q') => {
                app.tour_step = None;
                app.tour_at = None;
                app.settings.tour_seen = true;
                let _ = app.settings.save();
            }
            // Enter on the splash means "open the chosen view", not
            // "next tour page": close the tour and let the key through.
            KeyCode::Enter if app.view == View::Splash => {
                app.tour_step = None;
                app.tour_at = None;
                app.settings.tour_seen = true;
                let _ = app.settings.save();
            }
            _ => {}
        }
        if !matches!(key.code, KeyCode::Enter) || app.view != View::Splash {
            return;
        }
    }
    if let Some(mut edit) = app.tag_edit.take() {
        match key.code {
            KeyCode::Esc => {
                edit.title = edit.original.0;
                edit.artist = edit.original.1;
                app.toast = Some(("Tag edit cancelled".into(), std::time::Instant::now()));
                return;
            }
            KeyCode::Tab => edit.field = (edit.field + 1) % 2,
            KeyCode::Char('s') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                if let Some(path) = edit.track.path.clone() {
                    match crate::tag_edit::write_tags(&path, &edit.title, &edit.artist) {
                        Ok((old_title, old_artist)) => {
                            app.tag_undo = Some(crate::app::TagEdit {
                                title: old_title,
                                artist: old_artist,
                                original: edit.original.clone(),
                                field: 0,
                                track: edit.track.clone(),
                            });
                            let lib = app.library.clone();
                            let id = edit.track.id.clone();
                            let (title, artist) = (edit.title.clone(), edit.artist.clone());
                            tokio::spawn(async move {
                                let mut guard = lib.write();
                                if let Some(t) = guard.tracks.iter_mut().find(|t| t.id == id) {
                                    t.title = title;
                                    t.artist = artist;
                                }
                                guard.bump();
                            });
                            app.toast = Some((
                                "Tags saved — press Ctrl-Z to undo".into(),
                                std::time::Instant::now(),
                            ));
                        }
                        Err(err) => app.toast = Some((err, std::time::Instant::now())),
                    }
                } else {
                    app.toast = Some((
                        "This track has no file to edit".into(),
                        std::time::Instant::now(),
                    ));
                }
                edit.title = edit.original.0;
                edit.artist = edit.original.1;
                return;
            }
            KeyCode::Backspace => {
                let target = if edit.field == 0 {
                    &mut edit.title
                } else {
                    &mut edit.artist
                };
                let _ = target.pop();
            }
            KeyCode::Char(c) if key.modifiers.is_empty() => {
                let target = if edit.field == 0 {
                    &mut edit.title
                } else {
                    &mut edit.artist
                };
                target.push(c);
            }
            _ => {}
        }
        app.tag_edit = Some(edit);
        return;
    }
    if matches!(app.view, View::ArtistDetail | View::AlbumDetail) {
        match key.code {
            KeyCode::Esc => {
                app.back();
                app.detail_tracks.clear();
                app.detail_sel = 0;
            }
            KeyCode::Char('q') => app.should_quit = true,
            KeyCode::Up => app.detail_sel = app.detail_sel.saturating_sub(1),
            KeyCode::Down => {
                let len = app.detail_tracks.len();
                if app.detail_sel + 1 < len {
                    app.detail_sel += 1;
                }
            }
            KeyCode::Enter => {
                if let Some(t) = app.detail_tracks.get(app.detail_sel).cloned() {
                    crate::audio::play(app, t).await;
                }
            }
            KeyCode::Char('a') => {
                if let Some(t) = app.detail_tracks.get(app.detail_sel).cloned() {
                    crate::audio::queue_track(app, t).await;
                    app.toast = Some((
                        "Queued — it will play in a bit".into(),
                        std::time::Instant::now(),
                    ));
                }
            }
            _ => {}
        }
        return;
    }
    if app.show_help {
        app.show_help = false;
        return;
    }
    if app.pill_mode {
        match key.code {
            KeyCode::Char('m') => app.pill_mode = false,
            KeyCode::Char('e') => app.pill_expanded = !app.pill_expanded,
            KeyCode::Char(',') => shift_pill_corner(app),
            KeyCode::Char('.') => shift_pill_corner(app),
            KeyCode::Char(' ') => crate::audio::toggle(app).await,
            KeyCode::Char('n') => crate::audio::skip(app).await,
            KeyCode::Char('p') => crate::audio::prev(app).await,
            KeyCode::Char('q') => app.should_quit = true,
            _ => {}
        }
        return;
    }
    if app.view == View::Settings {
        handle_settings_key(app, key).await;
        return;
    }
    if app.device_chooser_open {
        match key.code {
            KeyCode::Esc => app.device_chooser_open = false,
            KeyCode::Up => app.device_sel = app.device_sel.saturating_sub(1),
            KeyCode::Down => app.device_sel += 1,
            KeyCode::Enter => {
                app.device_chooser_open = false;
                if let Some(name) = app.device_list.get(app.device_sel).cloned() {
                    let _ = app
                        .audio_cmd
                        .send(crate::audio::AudioCommand::SetDevice(Some(name.clone())));
                    // Remember it; the engine rebuilds the stream on next tick.
                    app.toast =
                        Some((format!("Playing through {name}"), std::time::Instant::now()));
                }
            }
            _ => {}
        }
        return;
    }
    if app.playlist_prompt.is_some() {
        handle_playlist_key(app, key).await;
        return;
    }
    if app.palette_open {
        match key.code {
            KeyCode::Esc => {
                app.palette_open = false;
                app.palette_query.clear();
                app.palette_sel = 0;
            }
            KeyCode::Enter => {
                let idx = overlays::action_matches(&app.palette_query, usize::MAX)
                    .get(app.palette_sel)
                    .copied();
                app.palette_open = false;
                app.palette_query.clear();
                app.palette_sel = 0;
                if let Some(action) = idx.map(|i| overlays::ACTIONS[i]) {
                    run_action(app, action).await;
                }
            }
            KeyCode::Up => app.palette_sel = app.palette_sel.saturating_sub(1),
            KeyCode::Down => app.palette_sel += 1,
            KeyCode::Backspace => {
                app.palette_query.pop();
                app.palette_sel = 0;
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                app.palette_query.push(c);
                app.palette_sel = 0;
            }
            _ => {}
        }
        return;
    }
    if app.search_open {
        match key.code {
            KeyCode::Esc => {
                app.search_open = false;
                app.search_query.clear();
                app.search_sel = 0;
                app.search_results.clear();
                app.search_kinds.clear();
                app.search_labels.clear();
            }
            KeyCode::Enter => {
                let query = app.search_query.trim().to_string();
                if is_fetch_url(&query) {
                    // A link in the search box is a fetch request: ratata
                    // downloads it, progress arrives through fetch_events.
                    let _ = app
                        .fetch_cmds
                        .send(crate::fetch::FetchCommand::Fetch {
                            url: query,
                            meta: None,
                        });
                    app.toast = Some((
                        "Fetching — progress appears in the search box".into(),
                        std::time::Instant::now(),
                    ));
                } else {
                    let kind = app.search_kinds.get(app.search_sel).copied().unwrap_or(0);
                    let label = app
                        .search_labels
                        .get(app.search_sel)
                        .cloned()
                        .unwrap_or_default();
                    match kind {
                        0 => {
                            if let Some(t) = app.search_results.get(app.search_sel).cloned() {
                                crate::audio::play(app, t).await;
                                app.goto(View::Player);
                            }
                        }
                        3 | 4 => {
                            let lib = app.library.read();
                            let tracks: Vec<_> = lib
                                .tracks
                                .iter()
                                .filter(|t| {
                                    if kind == 3 {
                                        t.album == label
                                    } else {
                                        t.artist == label
                                    }
                                })
                                .cloned()
                                .collect();
                            drop(lib);
                            app.detail_tracks = tracks;
                            app.detail_sel = 0;
                            app.goto(if kind == 3 {
                                View::AlbumDetail
                            } else {
                                View::ArtistDetail
                            });
                        }
                        _ => {
                            app.toast = Some((
                                format!("{label} — open it from its own screen"),
                                std::time::Instant::now(),
                            ));
                        }
                    }
                }
                app.search_open = false;
                app.search_query.clear();
                app.search_sel = 0;
                app.search_results.clear();
                app.search_kinds.clear();
                app.search_labels.clear();
            }
            KeyCode::Up => app.search_sel = app.search_sel.saturating_sub(1),
            KeyCode::Down => app.search_sel += 1,
            KeyCode::Backspace => {
                app.search_query.pop();
                app.search_sel = 0;
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                app.search_query.push(c);
                app.search_sel = 0;
            }
            _ => {}
        }
        return;
    }
    if app.show_fetch_prompt {
        match key.code {
            KeyCode::Esc => {
                app.show_fetch_prompt = false;
                app.fetch_prompt_text.clear();
                app.focused_list = FocusList::Sidebar;
            }
            KeyCode::Enter => {
                let url = std::mem::take(&mut app.fetch_prompt_text);
                app.show_fetch_prompt = false;
                if url.trim().is_empty() {
                    app.toast = Some((
                        "Nothing to fetch — the link was empty".into(),
                        std::time::Instant::now(),
                    ));
                } else {
                    let _ = app.fetch_cmds.send(crate::fetch::FetchCommand::Fetch {
                        url: url.trim().to_string(),
                        meta: None,
                    });
                }
                app.focused_list = FocusList::Sidebar;
            }
            KeyCode::Backspace => {
                app.fetch_prompt_text.pop();
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                app.fetch_prompt_text.push(c);
            }
            _ => {}
        }
        return;
    }

    // First-tab search: the box holds the caret by default, so letters are
    // text and never hotkeys. Esc clears it, then walks back; Tab or the
    // arrows hand control to the list, where the hotkeys live again.
    let live_tab = app.view == View::Player && app.tab == Tab::NowPlaying;
    // The strip itself: arrows switch tabs, down enters the pane.
    if app.view == View::Player && app.focused_list == FocusList::Tabs {
        let mut pass = false;
        match key.code {
            KeyCode::Left => app.tab = app.tab.prev(),
            KeyCode::Right => app.tab = app.tab.next(),
            KeyCode::Up => app.focused_list = FocusList::Sidebar,
            KeyCode::Down | KeyCode::Enter | KeyCode::Tab => {
                app.focused_list = if app.tab == Tab::NowPlaying {
                    FocusList::Live
                } else {
                    FocusList::Sidebar
                };
            }
            KeyCode::Esc => app.focused_list = FocusList::Sidebar,
            _ => pass = true,
        }
        if !pass {
            return;
        }
    }

    if live_tab && app.focused_list == FocusList::Live {
        let empty = app.live.query.is_empty();
        let mut pass = false;
        match key.code {
            KeyCode::Esc => {
                if empty {
                    // Nothing to clear: leave the screen instead.
                    let _ = app.back();
                } else {
                    app.live.clear_query();
                }
            }
            // Hand the list the keyboard; Tab on the list cycles tabs.
            KeyCode::Tab => app.focused_list = FocusList::Sidebar,
            KeyCode::BackTab => app.focused_list = FocusList::Tabs,
            KeyCode::Up => app.live.sel = app.live.sel.saturating_sub(1),
            KeyCode::Down => {
                let n = app.live_count();
                if n > 0 && app.live.sel + 1 < n {
                    app.live.sel += 1;
                } else {
                    // Past the last row the next thing up-screen is the
                    // strip: the keyboard walks the layout instead of
                    // trapping you in the box.
                    app.focused_list = FocusList::Tabs;
                }
            }
            KeyCode::Enter => live_enter(app),
            KeyCode::Backspace => {
                if app.live.query.pop().is_some() {
                    if app.live.query.is_empty() {
                        // Deleting back to an empty box is the same as
                        // clearing it: no stale "searching…" may stay.
                        app.live.clear_query();
                    } else {
                        app.live.seq += 1;
                        app.live.some_typed();
                    }
                }
            }
            // Transport and the palette stay usable while the box is
            // empty; with text in it they are ordinary characters.
            KeyCode::Char(' ') if empty => pass = true,
            KeyCode::Char('/') if empty => pass = true,
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                app.live.query.push(c);
                app.live.seq += 1;
                app.live.some_typed();
            }
            _ => {}
        }
        if !pass {
            return;
        }
    }
    // F focuses the box on the first tab from anywhere.
    if live_tab && matches!(key.code, KeyCode::Char('f') | KeyCode::Char('F')) {
        app.focused_list = FocusList::Live;
        return;
    }

    match key.code {
        // On the first tab Tab is the box⇄list switch; the strip
        // answers to Ctrl-Tab instead.
        KeyCode::Tab if app.view == View::Player && app.tab == Tab::NowPlaying => {
            app.focused_list = FocusList::Live;
        }
        KeyCode::Tab if app.view == View::Player => {
            app.tab = app.tab.next();
            if app.tab == Tab::NowPlaying {
                app.focused_list = FocusList::Live;
            }
        }
        // Shift-Tab climbs to the strip; arrows switch it from there —
        // and from anywhere on the player where nothing else eats them.
        KeyCode::BackTab if app.view == View::Player => {
            app.focused_list = FocusList::Tabs;
        }
        KeyCode::Left
            if app.view == View::Player && key.modifiers.contains(KeyModifiers::CONTROL) =>
        {
            let _ = app.audio_cmd.send(crate::audio::AudioCommand::Seek(-5.0));
        }
        KeyCode::Right
            if app.view == View::Player && key.modifiers.contains(KeyModifiers::CONTROL) =>
        {
            let _ = app.audio_cmd.send(crate::audio::AudioCommand::Seek(5.0));
        }
        KeyCode::Left if app.view == View::Player => {
            app.tab = app.tab.prev();
            app.focused_list = FocusList::Tabs;
        }
        KeyCode::Right if app.view == View::Player => {
            app.tab = app.tab.next();
            app.focused_list = FocusList::Tabs;
        }
        KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            app.should_quit = true
        }
        KeyCode::Char('p') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            open_palette(app);
        }
        KeyCode::Char('/') if !key.modifiers.contains(KeyModifiers::CONTROL) => {
            app.search_open = true;
            app.search_query.clear();
            app.search_sel = 0;
        }
        KeyCode::Char(';') if !key.modifiers.contains(KeyModifiers::CONTROL) => {
            open_palette(app);
        }
        KeyCode::Char('i') if key.modifiers.is_empty() => {
            open_palette(app);
        }
        KeyCode::Char('S') => {
            if app.view == View::Stats {
                if !app.go_back() {
                    app.view = View::Player;
                }
            } else {
                app.goto(View::Stats);
            }
        }
        KeyCode::Enter if app.view == View::Discover => {
            if let Some(track) = crate::ui::discover::first_track(app) {
                crate::audio::play(app, track).await;
            }
        }
        KeyCode::Char('D') => {
            if app.view == View::Discover {
                if !app.go_back() {
                    app.view = View::Player;
                }
            } else {
                app.goto(View::Discover);
            }
        }
        KeyCode::Char('N') => {
            app.playlist_prompt = Some(crate::app::PlaylistPrompt::Name(
                "create".into(),
                String::new(),
            ));
        }
        KeyCode::Char('P') => {
            let selected = app
                .visible_tracks
                .get(app.selected_index)
                .cloned()
                .or_else(|| app.audio_status.borrow().now_playing.clone());
            match selected {
                Some(t) => {
                    app.search_query.clear();
                    app.palette_sel = 0;
                    app.playlist_prompt = Some(crate::app::PlaylistPrompt::Choose(t));
                }
                None => {
                    app.toast = Some((
                        "Pick a track first (or start playing one)".into(),
                        std::time::Instant::now(),
                    ))
                }
            }
        }
        KeyCode::Char('U') => {
            if let Some((name, tracks)) = app.last_deleted_playlist.take() {
                let mut pls = app.playlists.write();
                pls.restore(&name, tracks);
                let _ = pls.save();
                app.toast = Some((format!("Restored “{name}”"), std::time::Instant::now()));
            } else {
                app.toast = Some(("Nothing to undo yet".into(), std::time::Instant::now()));
            }
        }
        KeyCode::Char('o') => {
            app.goto(View::Settings);
        }
        KeyCode::Char('q') if key.modifiers.is_empty() => {
            // Text inputs take the letter first and return before this
            // arm. On sub-screens q steps back like Esc; only the splash
            // (and the player's idle root) end the session.
            match app.view {
                View::Splash => app.should_quit = true,
                View::Player => app.should_quit = true,
                _ => {
                    let _ = app.back();
                }
            }
        }
        KeyCode::Esc => {
            // Overlays closed earlier in this handler; Esc walks the
            // screen stack and never quits.
            app.back();
        }
        KeyCode::Char('?') => app.show_help = true,
        KeyCode::Char(' ') => crate::audio::toggle(app).await,
        KeyCode::Char('n') => crate::audio::skip(app).await,
        KeyCode::Char('p') => crate::audio::prev(app).await,
        // j: jump straight to any song — same instant search, one keystroke.
        KeyCode::Char('j') => {
            app.search_open = true;
            app.search_query.clear();
            app.search_sel = 0;
        }
        KeyCode::Char('s') => {
            let _ = app.audio_cmd.send(crate::audio::AudioCommand::SmartShuffle);
            let queued = app.audio_status.borrow().queue.len();
            app.toast = Some((
                if queued > 1 {
                    format!("smart shuffle — {queued} songs lined up, fresh first")
                } else {
                    "smart shuffle on — add more songs with A for the full mix".into()
                },
                std::time::Instant::now(),
            ));
        }
        KeyCode::Char('+') => adjust_volume(app, 0.1).await,
        KeyCode::Char('-') => adjust_volume(app, -0.1).await,
        KeyCode::Char('[') if app.view == View::Player => {
            app.selected_sidebar = match app.selected_sidebar {
                crate::app::SidebarSection::RecentlyPlayed => {
                    crate::app::SidebarSection::TopArtists
                }
                crate::app::SidebarSection::TopTracks => crate::app::SidebarSection::RecentlyPlayed,
                crate::app::SidebarSection::TopArtists => crate::app::SidebarSection::TopTracks,
            };
        }
        KeyCode::Char(']') if app.view == View::Player => {
            app.selected_sidebar = match app.selected_sidebar {
                crate::app::SidebarSection::RecentlyPlayed => crate::app::SidebarSection::TopTracks,
                crate::app::SidebarSection::TopTracks => crate::app::SidebarSection::TopArtists,
                crate::app::SidebarSection::TopArtists => {
                    crate::app::SidebarSection::RecentlyPlayed
                }
            };
        }
        KeyCode::Char('c') if key.modifiers.is_empty() => {
            app.visualizer = app.visualizer.next();
            app.show_visualizer = true;
            app.toast = Some((
                format!("Visual: {}", app.visualizer.label()),
                std::time::Instant::now(),
            ));
        }
        KeyCode::Char('e') if key.modifiers.is_empty() => {
            // Cycle repeat off -> one -> all.
            let status = app.audio_status.borrow().clone();
            let next = status.repeat.next();
            let _ = app
                .audio_cmd
                .send(crate::audio::AudioCommand::SetRepeat(next));
            app.repeat = next;
            app.toast = Some((
                format!("Repeat: {}", next.label()),
                std::time::Instant::now(),
            ));
        }
        KeyCode::Char('E') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            if let Some(track) = app
                .visible_tracks
                .get(app.selected_index)
                .cloned()
                .or_else(|| app.audio_status.borrow().now_playing.clone())
            {
                app.tag_edit = Some(crate::app::TagEdit {
                    title: track.title.clone(),
                    artist: track.artist.clone(),
                    original: (track.title.clone(), track.artist.clone()),
                    field: 0,
                    track,
                });
            } else {
                app.toast = Some((
                    "Pick a track to edit first".into(),
                    std::time::Instant::now(),
                ));
            }
        }
        KeyCode::Char('E') => {
            let cur = ting_core::eq_by_name(&app.settings.eq).unwrap_or(ting_core::EQ_PRESETS[0]);
            let next = cur.next();
            app.settings.eq = next.name.to_string();
            let _ = app.settings.save();
            let _ = app
                .audio_cmd
                .send(crate::audio::AudioCommand::SetEq(next.name.to_string()));
            app.toast = Some((
                format!("Sound shape: {}", next.name),
                std::time::Instant::now(),
            ));
        }
        KeyCode::Char('0') => {
            let status = app.audio_status.borrow().clone();
            app.muted = !status.muted;
            let _ = app.audio_cmd.send(crate::audio::AudioCommand::ToggleMute);
        }
        // > cycles sorting, G filters to the row's artist, B to its album,
        // ! clears them again — all live in the list header.
        KeyCode::Char('>') => {
            app.sort_mode = app.sort_mode.next();
            app.toast = Some((
                format!("sorted {}", app.sort_mode.label()),
                std::time::Instant::now(),
            ));
        }
        KeyCode::Char('G') => {
            let focused = app.visible_tracks.get(app.selected_index).cloned();
            if let Some(t) = focused
                .clone()
                .or_else(|| app.visible_tracks.first().cloned())
                .or_else(|| app.audio_status.borrow().now_playing.clone())
            {
                if app.filter_artist.as_deref() == Some(t.artist.as_str()) {
                    app.filter_artist = None;
                    app.toast = Some((
                        "showing every artist again".into(),
                        std::time::Instant::now(),
                    ));
                } else if !t.artist.is_empty() {
                    app.filter_artist = Some(t.artist.clone());
                    app.toast = Some((
                        format!("just {} — press ! to see everyone", t.artist),
                        std::time::Instant::now(),
                    ));
                }
                crate::ui::player::fill_visible_tracks(app);
                restore_focused_index(app, focused.as_ref());
            }
        }
        KeyCode::Char('B') => {
            let focused = app.visible_tracks.get(app.selected_index).cloned();
            if let Some(t) = focused
                .clone()
                .or_else(|| app.visible_tracks.first().cloned())
                .or_else(|| app.audio_status.borrow().now_playing.clone())
            {
                if !t.album.is_empty() && t.album != "Local files" {
                    app.filter_album = Some(t.album.clone());
                    app.filter_artist = None;
                    app.toast = Some((
                        "just one album — press ! to see everything".into(),
                        std::time::Instant::now(),
                    ));
                    crate::ui::player::fill_visible_tracks(app);
                    restore_focused_index(app, focused.as_ref());
                }
            }
        }
        KeyCode::Char('!') => {
            if app.filter_artist.is_some() || app.filter_album.is_some() {
                let focused = app.visible_tracks.get(app.selected_index).cloned();
                app.filter_artist = None;
                app.filter_album = None;
                app.list_cache.clear();
                app.list_cache_artist = None;
                app.list_cache_album = None;
                app.list_cache_key = (0, 0, 0);
                crate::ui::player::fill_visible_tracks(app);
                restore_focused_index(app, focused.as_ref());
                app.toast = Some(("back to the full library".into(), std::time::Instant::now()));
            }
        }
        KeyCode::Char('l') => {
            let t = app.audio_status.borrow().now_playing.clone();
            match t {
                Some(track) => {
                    app.lyrics_shared.write().remove(&track.id);
                    app.lyrics_pending.remove(&track.id);
                    app.tab = Tab::Lyrics;
                    app.goto(View::Player);
                    crate::ui::player::spawn_lyrics_fetch(
                        app,
                        &track.title,
                        &track.artist,
                        &track.id,
                    );
                    app.toast = Some((
                        "Looking for lyrics again — one moment".into(),
                        std::time::Instant::now(),
                    ));
                }
                None => {
                    app.toast = Some((
                        "Start a song first, then press l for lyrics".into(),
                        std::time::Instant::now(),
                    ))
                }
            }
        }
        KeyCode::Char('f') | KeyCode::Char('F') => {
            app.show_fetch_prompt = true;
            app.focused_list = FocusList::FetchPrompt;
        }
        KeyCode::Char('r') | KeyCode::Char('R') => rescan_library(app),
        KeyCode::Char('V') => {
            let styles = ["filled", "bars", "mirrored", "wave"];
            let cur = styles
                .iter()
                .position(|s| *s == app.settings.viz_style.as_str())
                .unwrap_or(0);
            app.settings.viz_style = styles[(cur + 1) % styles.len()].to_string();
            let _ = app.settings.save();
            app.toast = Some((
                format!("Visuals: {}", app.settings.viz_style),
                std::time::Instant::now(),
            ));
        }
        KeyCode::Char('v') => {
            // The full-screen tab is gone: v toggles the strip, and w
            // still opens the full-screen showcase from the player.
            app.show_visualizer = !app.show_visualizer;
            app.toast = Some((
                if app.show_visualizer {
                    "spectrum strip on".to_string()
                } else {
                    "spectrum strip off".to_string()
                },
                std::time::Instant::now(),
            ));
        }
        // w opens the full-screen Now Playing visualizer and toggles
        // back out of it — one showcase key, no modifier, no clash.
        KeyCode::Char('w') => {
            if app.view == View::NowPlayingViz {
                if !app.go_back() {
                    app.view = View::Player;
                }
            } else {
                app.goto(View::NowPlayingViz);
            }
        }
        KeyCode::Char('m') if key.modifiers.is_empty() => app.pill_mode = !app.pill_mode,
        KeyCode::Char('M') => {
            if app.desktop_pill_on {
                app.desktop_pill_on = false;
            } else {
                crate::ui::desktop_pill::spawn(app.desktop_pill.clone());
                app.desktop_pill_on = true;
            }
            app.toast = Some((
                if app.desktop_pill_on {
                    "Desktop pill on"
                } else {
                    "Desktop pill off"
                }
                .into(),
                std::time::Instant::now(),
            ));
        }
        // Queue panel: J/K move the selected row, x removes it, up/down walk.
        KeyCode::Char('J') => {
            let status = app.audio_status.borrow().clone();
            if app.tab == Tab::Queue && app.queue_sel < status.queue.len().saturating_sub(1) {
                let from = app.queue_sel;
                let to = app.queue_sel + 1;
                let _ = app
                    .audio_cmd
                    .send(crate::audio::AudioCommand::QueueMove { from, to });
                app.queue_sel = to;
            }
        }
        KeyCode::Char('K') => {
            if app.tab == Tab::Queue && app.queue_sel > 0 {
                let from = app.queue_sel;
                let to = app.queue_sel - 1;
                let _ = app
                    .audio_cmd
                    .send(crate::audio::AudioCommand::QueueMove { from, to });
                app.queue_sel = to;
            }
        }
        KeyCode::Char('x') => {
            let status = app.audio_status.borrow().clone();
            if app.tab == Tab::Queue && app.queue_sel < status.queue.len() {
                let _ = app
                    .audio_cmd
                    .send(crate::audio::AudioCommand::QueueRemove(app.queue_sel));
                app.queue_sel = app.queue_sel.min(status.queue.len().saturating_sub(1));
            }
        }
        KeyCode::Char('C') if app.tab == Tab::Queue => {
            let n = app.audio_status.borrow().queue.len();
            if n > 0 {
                let _ = app.audio_cmd.send(crate::audio::AudioCommand::QueueClear);
                app.queue_sel = 0;
                app.toast = Some((
                    format!("{n} songs set free — A fills the queue again"),
                    std::time::Instant::now(),
                ));
            }
        }
        KeyCode::Char('L') if app.tab == Tab::Queue => {
            let q = app.audio_status.borrow().queue.clone();
            if q.is_empty() {
                app.toast = Some((
                    "nothing to save yet — press A to build a queue first".into(),
                    std::time::Instant::now(),
                ));
            } else {
                app.playlist_prompt = Some(crate::app::PlaylistPrompt::Name(
                    format!(
                        "queue\t{}",
                        q.iter()
                            .map(|t| t.id.clone())
                            .collect::<Vec<_>>()
                            .join("\t")
                    ),
                    String::new(),
                ));
                app.toast = Some((
                    "name it and ENTER turns the queue into a playlist".into(),
                    std::time::Instant::now(),
                ));
            }
        }
        KeyCode::Char('T') => {
            // Static presets first in the cycle; album colors cap it.
            let cur = crate::ui::THEME.read();
            let cur_name = cur.name.to_string();
            drop(cur);
            if album_theme_on() {
                let back = disable_album_theme();
                apply_theme(back);
                app.settings.theme = back.to_string();
                let _ = app.settings.save();
                app.toast = Some((format!("theme: {back}"), std::time::Instant::now()));
            } else if cur_name == "tide" {
                // tide is the last preset: next stop is album mode.
                crate::ui::start_album_theme_fallback();
                app.settings.theme = "album".to_string();
                let _ = app.settings.save();
                app.toast = Some(("theme: album".into(), std::time::Instant::now()));
            } else {
                let next = crate::ui::THEME.read().next();
                crate::ui::apply_theme(next.name);
                app.settings.theme = next.name.to_string();
                let _ = app.settings.save();
                app.toast = Some((format!("theme: {}", next.name), std::time::Instant::now()));
            }
            crate::ui::gfx::forget_all();
        }
        KeyCode::Char('d') => {
            app.device_list = crate::audio::output_devices();
            app.device_sel = 0;
            app.device_chooser_open = true;
        }
        KeyCode::Char('z') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            if let Some(edit) = app.tag_undo.take() {
                if let Some(path) = edit.track.path.clone() {
                    match crate::tag_edit::write_tags(&path, &edit.title, &edit.artist) {
                        Ok(_) => {
                            app.toast =
                                Some(("Tag change undone".into(), std::time::Instant::now()))
                        }
                        Err(err) => app.toast = Some((err, std::time::Instant::now())),
                    }
                }
            } else {
                app.toast = Some(("Nothing to undo yet".into(), std::time::Instant::now()));
            }
        }
        KeyCode::Char('z') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            if let Some(edit) = app.tag_undo.take() {
                if let Some(path) = edit.track.path.clone() {
                    match crate::tag_edit::write_tags(&path, &edit.title, &edit.artist) {
                        Ok(_) => {
                            app.toast =
                                Some(("Tag change undone".into(), std::time::Instant::now()))
                        }
                        Err(err) => app.toast = Some((err, std::time::Instant::now())),
                    }
                }
            } else {
                app.toast = Some(("Nothing to undo yet".into(), std::time::Instant::now()));
            }
        }
        KeyCode::Char('z') => {
            let arm = !app.audio_status.borrow().sleep_at_end;
            let _ = app
                .audio_cmd
                .send(crate::audio::AudioCommand::SetSleepEnd(arm));
            app.sleep_deadline = None;
            app.toast = Some((
                if arm {
                    "Sleep at the end of this track".into()
                } else {
                    "Sleep at end: off".into()
                },
                std::time::Instant::now(),
            ));
        }
        KeyCode::Char('t') => {
            // Cycle sleep timer off -> 15 -> 30 -> 60 -> 90 minutes.
            let mins = app.sleep_deadline.map(|d| {
                let left = d
                    .saturating_duration_since(std::time::Instant::now())
                    .as_secs()
                    / 60;
                match left {
                    0..=15 => 30,
                    16..=30 => 60,
                    31..=60 => 90,
                    _ => 0,
                }
            });
            let mins = mins.unwrap_or(15);
            let (deadline, ms) = if mins == 0 {
                (None, 0)
            } else {
                (
                    Some(std::time::Instant::now() + std::time::Duration::from_secs(mins * 60)),
                    (std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_millis() as u64)
                        + mins * 60_000,
                )
            };
            app.sleep_deadline = deadline;
            let _ = app.audio_cmd.send(crate::audio::AudioCommand::SetSleep(ms));
            app.toast = Some((
                if mins == 0 {
                    "Sleep timer off".into()
                } else {
                    format!("Sleep in {mins} minutes")
                },
                std::time::Instant::now(),
            ));
        }

        KeyCode::Char('=') | KeyCode::Char(':') => {
            let steps = [0.5f32, 0.75, 1.0, 1.25, 1.5, 2.0];
            let cur = app.audio_status.borrow().speed;
            let cur = if cur <= 0.0 { 1.0 } else { cur };
            let idx = steps
                .iter()
                .position(|s| (*s - cur).abs() < 0.01)
                .unwrap_or(2);
            let up = key.code == KeyCode::Char('=');
            let next = if up {
                steps[(idx + 1).min(steps.len() - 1)]
            } else {
                steps[idx.saturating_sub(1)]
            };
            let _ = app
                .audio_cmd
                .send(crate::audio::AudioCommand::SetSpeed(next));
            app.toast = Some((format!("Speed {next}x"), std::time::Instant::now()));
        }
        KeyCode::Char('[') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            if app.tab == Tab::Lyrics {
                app.lyrics_offset -= 1;
                app.toast = Some((
                    format!("Lyrics {}s earlier", -app.lyrics_offset),
                    std::time::Instant::now(),
                ));
            }
        }
        KeyCode::Char(']') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            if app.tab == Tab::Lyrics {
                app.lyrics_offset += 1;
                app.toast = Some((
                    format!("Lyrics {}s later", app.lyrics_offset),
                    std::time::Instant::now(),
                ));
            }
        }
        KeyCode::Left if app.view == View::Splash => {
            app.pill_index = app.pill_index.saturating_sub(1);
        }
        KeyCode::Right if app.view == View::Splash => {
            app.pill_index = (app.pill_index + 1).min(1);
        }
        KeyCode::Up if app.tab == Tab::Queue && app.view == View::Player => {
            app.queue_sel = app.queue_sel.saturating_sub(1);
        }
        KeyCode::Down if app.tab == Tab::Queue && app.view == View::Player => {
            let len = app.audio_status.borrow().queue.len();
            if app.queue_sel + 1 < len {
                app.queue_sel += 1;
            }
        }
        KeyCode::Up => app.selected_index = app.selected_index.saturating_sub(1),
        KeyCode::Down => {
            let len = app.visible_tracks.len();
            if app.selected_index + 1 < len {
                app.selected_index += 1;
            }
        }
        KeyCode::Enter => {
            if app.view == View::Splash {
                app.goto(match app.pill_index {
                    1 => View::Settings,
                    _ => View::Player,
                });
            } else if app.selected_sidebar == crate::app::SidebarSection::TopArtists
                && app.view == View::Player
            {
                match app.visible_tracks.get(app.selected_index) {
                    Some(t) if !t.artist.is_empty() => {
                        app.detail_focus = Some(t.artist.clone());
                        app.detail_tracks.clear();
                        app.detail_sel = 0;
                        app.goto(View::ArtistDetail);
                    }
                    Some(_) => {
                        app.toast = Some((
                            "That row has no artist name".into(),
                            std::time::Instant::now(),
                        ));
                    }
                    None => {
                        app.toast = Some((
                            "Nothing picked yet — press F to fetch a link, or R to look again"
                                .into(),
                            std::time::Instant::now(),
                        ));
                    }
                }
            } else {
                let track = app.visible_tracks.get(app.selected_index).cloned();
                match track {
                    Some(t) => {
                        crate::audio::play(app, t).await;
                        app.goto(View::Player);
                    }
                    None => {
                        app.toast = Some((
                            "Nothing picked yet — press F to fetch a link, or R to look again"
                                .into(),
                            std::time::Instant::now(),
                        ));
                    }
                }
            }
        }
        KeyCode::Char('a') => {
            let track = app.visible_tracks.get(app.selected_index).cloned();
            if let Some(t) = track {
                crate::audio::queue_track(app, t).await;
                app.toast = Some((
                    "Queued — it will play in a bit".into(),
                    std::time::Instant::now(),
                ));
            }
        }
        KeyCode::Char('g') => {
            // Album page for the highlighted row's album.
            if let Some(t) = app.visible_tracks.get(app.selected_index) {
                let album = t.album.clone();
                if !album.is_empty() && album != "Local files" {
                    app.detail_focus = Some(album);
                    app.detail_tracks.clear();
                    app.detail_sel = 0;
                    app.goto(View::AlbumDetail);
                } else {
                    app.toast = Some((
                        "That track has no album name yet".into(),
                        std::time::Instant::now(),
                    ));
                }
            }
        }
        _ => {}
    }
}

fn restore_focused_index(app: &mut App, focused: Option<&ting_core::Track>) {
    if let Some(track) = focused {
        if let Some(pos) = app.visible_tracks.iter().position(|t| t.id == track.id) {
            app.selected_index = pos;
            return;
        }
    }
    app.selected_index = 0;
}

fn adjust_volume(app: &mut App, delta: f32) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
    Box::pin(async move {
        let status = app.audio_status.borrow().clone();
        let v = (status.volume + delta).clamp(0.0, 1.0);
        crate::audio::set_volume(app, v).await;
        app.toast = Some((
            format!("Volume {}%", (v * 100.0) as u32),
            std::time::Instant::now(),
        ));
    })
}

/// Cycle the pill to the next corner and persist the choice.
fn shift_pill_corner(app: &mut App) {
    let cur = crate::ui::desktop_pill::Corner::parse(&app.settings.pill.corner);
    let next = cur.next();
    app.settings.pill.corner = next.as_str().to_string();
    app.desktop_pill.write().corner = next;
    let _ = app.settings.save();
    app.toast = Some((
        format!("Pill parked {}", next.as_str()),
        std::time::Instant::now(),
    ));
}

/// Push fresh playback info into the desktop pill window state.
pub fn sync_desktop_pill(app: &App) {
    let status = app.audio_status.borrow().clone();
    let mut pill = app.desktop_pill.write();
    pill.title = status
        .now_playing
        .as_ref()
        .map(|t| t.title.clone())
        .unwrap_or_else(|| "Nothing playing".into());
    pill.artist = status
        .now_playing
        .as_ref()
        .map(|t| t.artist.clone())
        .unwrap_or_default();
    pill.playing = status.playing;
    pill.spectrum = status.spectrum;
    pill.audible = status.audible;
    // Carry the latest artwork so the window paints the cover beside the title.
    pill.art_rows = app.art_state.lines.read().clone();
}

/// Execute a palette action by its stable label.
async fn run_action(app: &mut App, action: &str) {
    match action {
        "Play / pause" => crate::audio::toggle(app).await,
        "Next track" => crate::audio::skip(app).await,
        "Previous track" => crate::audio::prev(app).await,
        "Shuffle queue" => {
            let _ = app.audio_cmd.send(crate::audio::AudioCommand::SmartShuffle);
            app.toast = Some((
                "smart shuffle — songs you haven't heard lately play first".into(),
                std::time::Instant::now(),
            ));
        }
        "Repeat: cycle off / one / all" => {
            let next = app.audio_status.borrow().repeat.next();
            let _ = app
                .audio_cmd
                .send(crate::audio::AudioCommand::SetRepeat(next));
            app.repeat = next;
        }
        "Mute / unmute" => {
            let _ = app.audio_cmd.send(crate::audio::AudioCommand::ToggleMute);
        }
        "Volume up" => adjust_volume(app, 0.1).await,
        "Volume down" => adjust_volume(app, -0.1).await,
        "Open player" => app.goto(View::Player),
        "Open visualizers" => app.goto(View::NowPlayingViz),
        "Open streaming" => {
            app.goto(View::Player);
            app.focused_list = FocusList::Live;
        }
        "Open settings" => app.goto(View::Settings),
        "Open discover" => app.goto(View::Discover),
        "Toggle spectrum strip" => app.show_visualizer = !app.show_visualizer,
        "Cycle visualizer" => app.visualizer = app.visualizer.next(),
        "Mini pill mode" => app.pill_mode = true,
        "Desktop pill window" => {
            if !app.desktop_pill_on {
                desktop_pill::spawn(app.desktop_pill.clone());
            }
            app.desktop_pill_on = !app.desktop_pill_on;
        }
        "Fetch a link" => {
            app.show_fetch_prompt = true;
            app.focused_list = FocusList::FetchPrompt;
        }
        "Rescan library" => rescan_library(app),
        "Queue panel" => {
            app.goto(View::Player);
            app.tab = Tab::Queue;
        }
        "Lyrics view" => {
            app.goto(View::Player);
            app.tab = Tab::Lyrics;
        }
        "Now playing" => {
            app.goto(View::Player);
            app.tab = Tab::NowPlaying;
        }
        "Crossfade: off" | "Crossfade: 2s" | "Crossfade: 4s" | "Crossfade: 8s" => {
            let secs = match action {
                "Crossfade: 2s" => 2,
                "Crossfade: 4s" => 4,
                "Crossfade: 8s" => 8,
                _ => 0,
            };
            let _ = app
                .audio_cmd
                .send(crate::audio::AudioCommand::SetCrossfade(secs));
            app.settings.crossfade_secs = secs;
            let _ = app.settings.save();
            app.toast = Some((
                if secs == 0 {
                    "Crossfade off".into()
                } else {
                    format!("Crossfade {secs}s")
                },
                std::time::Instant::now(),
            ));
        }
        "Quality: auto" | "Quality: hi" | "Quality: balanced" => {
            let q = action.strip_prefix("Quality: ").unwrap_or("auto");
            app.settings.quality = q.to_string();
            let _ = app.settings.save();
            app.toast = Some((format!("Fetch quality: {q}"), std::time::Instant::now()));
        }
        "Sleep: 15 minutes" => {
            let ms = (std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
                + 900_000) as u64;
            app.sleep_deadline =
                Some(std::time::Instant::now() + std::time::Duration::from_secs(900));
            let _ = app.audio_cmd.send(crate::audio::AudioCommand::SetSleep(ms));
            app.toast = Some(("Sleeping in 15 minutes".into(), std::time::Instant::now()));
        }
        "Sleep off" => {
            app.sleep_deadline = None;
            let _ = app.audio_cmd.send(crate::audio::AudioCommand::SetSleep(0));
            let _ = app
                .audio_cmd
                .send(crate::audio::AudioCommand::SetSleepEnd(false));
            app.toast = Some(("Sleep timer off".into(), std::time::Instant::now()));
        }
        "Speed up" | "Speed down" => {
            let steps = [0.5f32, 0.75, 1.0, 1.25, 1.5, 2.0];
            let cur = app.audio_status.borrow().speed;
            let cur = if cur <= 0.0 { 1.0 } else { cur };
            let idx = steps
                .iter()
                .position(|s| (*s - cur).abs() < 0.01)
                .unwrap_or(2);
            let next = if action == "Speed up" {
                steps[(idx + 1).min(steps.len() - 1)]
            } else {
                steps[idx.saturating_sub(1)]
            };
            let _ = app
                .audio_cmd
                .send(crate::audio::AudioCommand::SetSpeed(next));
            app.toast = Some((format!("Speed {next}x"), std::time::Instant::now()));
        }
        "Cycle theme" => {
            let next = THEME.read().next();
            apply_theme(next.name);
            app.settings.theme = next.name.to_string();
            let _ = app.settings.save();
            app.toast = Some((format!("Theme: {}", next.name), std::time::Instant::now()));
        }
        "Cycle equalizer" => {
            let cur = ting_core::eq_by_name(&app.settings.eq).unwrap_or(ting_core::EQ_PRESETS[0]);
            let next = cur.next();
            app.settings.eq = next.name.to_string();
            let _ = app.settings.save();
            let _ = app
                .audio_cmd
                .send(crate::audio::AudioCommand::SetEq(next.name.to_string()));
            app.toast = Some((
                format!("Sound shape: {}", next.name),
                std::time::Instant::now(),
            ));
        }
        "Look up lyrics again" => {
            let status = app.audio_status.borrow().clone();
            if let Some(t) = status.now_playing {
                app.lyrics_shared.write().remove(&t.id);
                app.lyrics_pending.remove(&t.id);
                player::spawn_lyrics_fetch(app, &t.title, &t.artist, &t.id);
                app.goto(View::Player);
                app.tab = Tab::Lyrics;
                app.toast = Some(("Looking for lyrics again".into(), std::time::Instant::now()));
            }
        }
        "New playlist" => {
            app.playlist_prompt = Some(crate::app::PlaylistPrompt::Name(
                "create".into(),
                String::new(),
            ));
        }
        "Help" => app.show_help = true,
        "Back to home" => {
            app.view_stack.clear();
            app.view = View::Splash;
        }
        "Quit" => app.should_quit = true,
        _ => {}
    }
}

pub fn rescan_library(app: &mut App) {
    let lib = app.library.clone();
    let dirs = app.settings.music_dirs.clone();
    app.toast = Some(("Rescanning library...".into(), std::time::Instant::now()));
    let note_tx = app.scan_note_tx.clone();
    tokio::task::spawn_blocking(move || {
        let (scanned, report) = crate::library::scan_with_report(&dirs);
        let mut guard = lib.write();
        let keep = std::mem::take(&mut *guard);
        *guard = scanned;
        guard
            .tracks
            .extend(keep.tracks.into_iter().filter(|t| !t.is_local()));
        guard.bump();
        crate::library::save_cache(&guard);
        let _ = note_tx.send(report);
    });
}

/// Input for the playlist overlay: name entry or chooser navigation.
async fn handle_playlist_key(app: &mut App, key: KeyEvent) {
    use crate::app::PlaylistPrompt;
    let Some(prompt) = app.playlist_prompt.take() else {
        return;
    };
    match (&prompt, key.code) {
        (PlaylistPrompt::Name(_, _), KeyCode::Esc) => {}
        (PlaylistPrompt::Name(action, text), KeyCode::Enter) => {
            let name = text.trim().to_string();
            if !name.is_empty() {
                let mut pls = app.playlists.write();
                if action.starts_with("queue\t") || action == "queue" {
                    // Saved from the queue tab: beyond the marker the action
                    // string carries tab-joined track ids to import.
                    for id in action.split('\t').skip(1).filter(|s| !s.is_empty()) {
                        pls.add(&name, id);
                    }
                } else if action == "create" {
                    pls.create(&name);
                } else {
                    pls.rename(action.trim_start_matches("rename:"), &name);
                }
                if let Err(e) = pls.save() {
                    app.toast = Some((
                        format!("Could not save playlists: {e}"),
                        std::time::Instant::now(),
                    ));
                } else {
                    app.toast = Some((format!("Saved “{name}”"), std::time::Instant::now()));
                }
            }
        }
        (PlaylistPrompt::Name(action, text), KeyCode::Backspace) => {
            let mut t = text.clone();
            t.pop();
            app.playlist_prompt = Some(PlaylistPrompt::Name(action.clone(), t));
        }
        (PlaylistPrompt::Name(action, text), KeyCode::Char(c))
            if !key.modifiers.contains(KeyModifiers::CONTROL) =>
        {
            let mut t = text.clone();
            t.push(c);
            app.playlist_prompt = Some(PlaylistPrompt::Name(action.clone(), t));
        }
        (PlaylistPrompt::Choose(_), KeyCode::Esc) => {}
        (PlaylistPrompt::Choose(track), KeyCode::Enter) => {
            let name = app.playlist_choose_target();
            if let Some(name) = name {
                let mut pls = app.playlists.write();
                pls.add(&name, &track.id);
                let _ = pls.save();
                app.toast = Some((format!("Added to “{name}”"), std::time::Instant::now()));
            }
        }
        (PlaylistPrompt::Choose(_), KeyCode::Up) => {
            app.palette_sel = app.palette_sel.saturating_sub(1);
            app.playlist_prompt = Some(prompt.clone());
        }
        (PlaylistPrompt::Choose(_), KeyCode::Down) => {
            app.palette_sel += 1;
            app.playlist_prompt = Some(prompt.clone());
        }
        (PlaylistPrompt::Choose(_), KeyCode::Char('n') | KeyCode::Char('N')) => {
            app.palette_sel = 0;
            app.playlist_prompt = Some(PlaylistPrompt::Name("create".into(), String::new()));
        }
        (PlaylistPrompt::Choose(_), KeyCode::Char('r') | KeyCode::Char('R')) => {
            if let Some(name) = app.playlist_choose_target() {
                app.playlist_prompt =
                    Some(PlaylistPrompt::Name(format!("rename:{name}"), name.clone()));
            }
        }
        (PlaylistPrompt::Choose(_), KeyCode::Char('d') | KeyCode::Char('D')) => {
            if let Some(name) = app.playlist_choose_target() {
                let mut pls = app.playlists.write();
                if let Some(tracks) = pls.delete_with_undo(&name) {
                    let _ = pls.save();
                    app.last_deleted_playlist = Some((name.clone(), tracks.clone()));
                    app.toast = Some((
                        format!(
                            "Deleted “{name}” ({} tracks) — press U to undo",
                            tracks.len()
                        ),
                        std::time::Instant::now(),
                    ));
                }
                app.playlist_prompt = None;
            }
        }
        (PlaylistPrompt::Choose(_), KeyCode::Char('x') | KeyCode::Char('X')) => {
            if let Some(name) = app.playlist_choose_target() {
                let pls = app.playlists.read();
                match pls.export_m3u(&name) {
                    Some(text) => {
                        let path = ting_core::ting_dir().join(format!("{name}.m3u"));
                        match std::fs::write(&path, &text) {
                            Ok(_) => {
                                app.toast = Some((
                                    format!("“{name}” exported as an m3u file in your ting folder"),
                                    std::time::Instant::now(),
                                ))
                            }
                            Err(_) => app.toast = Some((
                                "Could not write the m3u — check that your ting folder is writable"
                                    .into(),
                                std::time::Instant::now(),
                            )),
                        }
                    }
                    None => {
                        app.toast = Some(("No such playlist".into(), std::time::Instant::now()))
                    }
                }
                app.playlist_prompt = None;
            }
        }
        _ => {
            app.playlist_prompt = Some(prompt);
        }
    }
}

/// Settings screen input: navigation, in-place edits, and the path prompt.
async fn handle_settings_key(app: &mut App, key: KeyEvent) {
    use crate::ui::settings_ui::Row;
    // Prompt takes precedence when open.
    if let Some(text) = app.settings_prompt.clone() {
        match key.code {
            KeyCode::Esc => {
                app.settings_prompt = None;
            }
            KeyCode::Enter => {
                let row = crate::ui::settings_ui::ROWS
                    .get(app.settings_sel)
                    .copied()
                    .unwrap_or(crate::ui::settings_ui::Row::MusicDirs);
                match row {
                    crate::ui::settings_ui::Row::Presence => {
                        let url = text.trim().to_string();
                        if url.starts_with("http") {
                            app.settings.presence_url = Some(url);
                            let _ = app.settings.save();
                            app.toast =
                                Some(("Presence hook saved".into(), std::time::Instant::now()));
                        } else {
                            app.toast = Some((
                                "Presence URL must start with http".into(),
                                std::time::Instant::now(),
                            ));
                        }
                    }
                    crate::ui::settings_ui::Row::ArtCli => {
                        let path = std::path::PathBuf::from(text.trim());
                        if path.is_file() || text.trim().contains(".exe") {
                            app.settings.art_cli = Some(path);
                            let _ = app.settings.save();
                            app.toast = Some(("Saved".into(), std::time::Instant::now()));
                        } else {
                            app.toast = Some((
                                "That file does not exist yet".into(),
                                std::time::Instant::now(),
                            ));
                        }
                    }
                    _ => {
                        let path = std::path::PathBuf::from(text.trim());
                        if path.is_dir() {
                            app.settings.music_dirs.push(path);
                            let _ = app.settings.save();
                            app.toast = Some(("Saved".into(), std::time::Instant::now()));
                        } else {
                            app.toast = Some((
                                "That folder does not exist yet".into(),
                                std::time::Instant::now(),
                            ));
                        }
                    }
                }
                app.settings_prompt = None;
            }
            KeyCode::Backspace => {
                let mut t = text;
                t.pop();
                app.settings_prompt = Some(t);
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                app.settings_prompt = Some(text + &c.to_string());
            }
            _ => {}
        }
        return;
    }

    let row = crate::ui::settings_ui::ROWS
        .get(app.settings_sel)
        .copied()
        .unwrap_or(Row::Volume);
    match key.code {
        KeyCode::Esc => {
            if !app.go_back() {
                app.view = View::Splash;
            }
        }
        // Sub-screens step back on q as well as Esc; only q at the
        // splash ends the session.
        KeyCode::Char('q') => {
            if !app.go_back() {
                app.view = View::Splash;
            }
        }
        KeyCode::Up => app.settings_sel = app.settings_sel.saturating_sub(1),
        KeyCode::Down => {
            if app.settings_sel + 1 < crate::ui::settings_ui::ROWS.len() {
                app.settings_sel += 1;
            }
        }
        KeyCode::Char('A') => app.settings_prompt = Some(String::new()),
        KeyCode::Char('D') => {
            if row == Row::MusicDirs && app.settings.music_dirs.pop().is_some() {
                let _ = app.settings.save();
            }
        }
        KeyCode::Left | KeyCode::Right => {
            let forward = key.code == KeyCode::Right;
            match row {
                Row::Volume => {
                    let v =
                        (app.settings.volume + if forward { 0.1 } else { -0.1 }).clamp(0.0, 1.0);
                    app.settings.volume = v;
                    crate::audio::set_volume(app, v).await;
                }
                Row::Crossfade => {
                    let secs = match (app.settings.crossfade_secs, forward) {
                        (0, true) => 2,
                        (2, true) => 4,
                        (4, true) => 8,
                        (8, false) => 4,
                        (4, false) => 2,
                        (2, false) => 0,
                        (n, _) => n,
                    };
                    app.settings.crossfade_secs = secs;
                    let _ = app
                        .audio_cmd
                        .send(crate::audio::AudioCommand::SetCrossfade(secs));
                }
                Row::Quality => {
                    let q = match (app.settings.quality.as_str(), forward) {
                        ("auto", true) => "hi",
                        ("hi", true) => "balanced",
                        ("balanced", true) => "auto",
                        ("balanced", false) => "hi",
                        ("hi", false) => "auto",
                        (_, false) => "balanced",
                        (q, _) => q,
                    };
                    app.settings.quality = q.to_string();
                }
                Row::SourceQuality => {
                    let n = crate::fetch::SOURCES.len();
                    app.source_quality_sel = if forward {
                        (app.source_quality_sel + 1) % n
                    } else {
                        (app.source_quality_sel + n - 1) % n
                    };
                }
                Row::Eq => {
                    let cur =
                        ting_core::eq_by_name(&app.settings.eq).unwrap_or(ting_core::EQ_PRESETS[0]);
                    let next = if forward {
                        cur.next()
                    } else {
                        ting_core::EQ_PRESETS[0]
                    };
                    app.settings.eq = next.name.to_string();
                    let _ = app
                        .audio_cmd
                        .send(crate::audio::AudioCommand::SetEq(next.name.to_string()));
                }
                Row::Theme => {
                    // Same cycle as T: presets then album colors.
                    if album_theme_on() {
                        let back = disable_album_theme();
                        apply_theme(back);
                        app.settings.theme = back.to_string();
                    } else if (THEME.read().name == "tide" && forward)
                        || THEME.read().name == "album"
                    {
                        start_album_theme_fallback();
                        app.settings.theme = "album".into();
                    } else {
                        let next = if forward {
                            THEME.read().next().name
                        } else {
                            "midnight"
                        };
                        apply_theme(next);
                        app.settings.theme = next.to_string();
                    }
                }
                Row::Visualizer => {
                    let styles = ["spectrum", "waveform", "oscilloscope"];
                    let cur = styles
                        .iter()
                        .position(|s| *s == app.settings.visualizer.as_str())
                        .unwrap_or(0);
                    let idx = if forward {
                        (cur + 1) % styles.len()
                    } else {
                        (cur + styles.len() - 1) % styles.len()
                    };
                    app.settings.visualizer = styles[idx].to_string();
                    app.visualizer = match styles[idx] {
                        "waveform" => crate::ui::VisualizerKind::Waveform,
                        "oscilloscope" => crate::ui::VisualizerKind::Oscilloscope,
                        _ => crate::ui::VisualizerKind::Spectrum,
                    };
                }
                Row::VizStyle => {
                    let styles = ["filled", "bars", "mirrored", "wave"];
                    let cur = styles
                        .iter()
                        .position(|s| *s == app.settings.viz_style.as_str())
                        .unwrap_or(0);
                    let idx = if forward {
                        (cur + 1) % styles.len()
                    } else {
                        (cur + styles.len() - 1) % styles.len()
                    };
                    app.settings.viz_style = styles[idx].to_string();
                }
                Row::Contrast => {
                    if forward {
                        crate::ui::apply_theme("contrast");
                        app.settings.theme = "contrast".to_string();
                    } else {
                        crate::ui::apply_theme("midnight");
                        app.settings.theme = "midnight".to_string();
                    }
                }
                Row::ReducedMotion => app.settings.reduced_motion = !app.settings.reduced_motion,
                Row::AsciiArt => app.settings.ascii_art = !app.settings.ascii_art,
                Row::Gradient => app.settings.viz_gradient = !app.settings.viz_gradient,
                Row::CoverArt => app.settings.show_art = !app.settings.show_art,
                Row::Presence => {
                    // Toggle off with ←; A opens the prompt to set it.
                    if !forward {
                        app.settings.presence_url = None;
                    }
                }
                Row::PillCorner => {
                    let cur = crate::ui::desktop_pill::Corner::parse(&app.settings.pill.corner);
                    let next = if forward { cur.next() } else { cur.prev() };
                    app.settings.pill.corner = next.as_str().to_string();
                    app.desktop_pill.write().corner = next;
                }
                _ => {}
            }
            let _ = app.settings.save();
        }
        _ => {}
    }
}

/// Mouse support: click the dotted wave to seek, roll the wheel for volume.
/// Every path is fire-and-forget — nothing here can block or panic.
fn is_inside(rect: Option<ratatui::layout::Rect>, x: u16, y: u16) -> bool {
    rect.is_some_and(|r| x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height)
}

pub fn on_mouse(app: &mut App, me: crossterm::event::MouseEvent) {
    use crossterm::event::{MouseButton, MouseEventKind};
    match me.kind {
        MouseEventKind::ScrollUp => {
            if is_inside(app.list_rect, me.column, me.row) && app.view == View::Player {
                match app.tab {
                    Tab::NowPlaying => app.selected_index = app.selected_index.saturating_sub(1),
                    Tab::Queue => app.queue_sel = app.queue_sel.saturating_sub(1),
                    Tab::Lyrics | Tab::Visual => {}
                }
                return;
            }
            let v = (app.audio_status.borrow().volume + 0.05).clamp(0.0, 1.0);
            let _ = app.audio_cmd.send(crate::audio::AudioCommand::SetVolume(v));
            app.toast = Some((
                format!("Volume {}%", (v * 100.0) as u32),
                std::time::Instant::now(),
            ));
        }
        MouseEventKind::ScrollDown => {
            if is_inside(app.list_rect, me.column, me.row) && app.view == View::Player {
                match app.tab {
                    Tab::NowPlaying => {
                        if app.selected_index + 1 < app.visible_tracks.len() {
                            app.selected_index += 1;
                        }
                    }
                    Tab::Queue => {
                        let len = app.audio_status.borrow().queue.len();
                        if app.queue_sel + 1 < len {
                            app.queue_sel += 1;
                        }
                    }
                    Tab::Lyrics | Tab::Visual => {}
                }
                return;
            }
            let v = (app.audio_status.borrow().volume - 0.05).clamp(0.0, 1.0);
            let _ = app.audio_cmd.send(crate::audio::AudioCommand::SetVolume(v));
            app.toast = Some((
                format!("Volume {}%", (v * 100.0) as u32),
                std::time::Instant::now(),
            ));
        }
        MouseEventKind::Down(MouseButton::Left) => {
            if app.search_open {
                for (i, rect) in app.search_rects.iter().enumerate() {
                    if is_inside(Some(*rect), me.column, me.row) {
                        app.search_sel = i;
                        return;
                    }
                }
            }
            if app.pill_mode {
                // Remember where the drag began so Moved events can snap.
                app.pill_drag_dx = me.column as i16;
                app.pill_drag_dy = me.row as i16;
                return;
            }
            // Tabs: click to switch Now Playing / Lyrics / Queue.
            if app.view == View::Player {
                for (i, rect) in app.tab_rects.iter().enumerate() {
                    if is_inside(Some(*rect), me.column, me.row) {
                        app.tab = match i {
                            1 => Tab::Lyrics,
                            2 => Tab::Queue,
                            _ => Tab::NowPlaying,
                        };
                        app.focused_list = FocusList::Tabs;
                        return;
                    }
                }
                // A tap on the box puts the caret back in it — no key
                // knowledge needed to start searching.
                if is_inside(app.box_rect, me.column, me.row) {
                    app.tab = Tab::NowPlaying;
                    app.focused_list = FocusList::Live;
                    return;
                }
                // Clicks act on the list the user is actually looking at.
                if let Some(rect) = app.list_rect {
                    if is_inside(Some(rect), me.column, me.row) {
                        let idx = (me.row - rect.y) as usize;
                        match app.tab {
                            Tab::NowPlaying => {
                                if idx < app.visible_tracks.len() {
                                    app.selected_index = idx;
                                    if let Some(track) = app.visible_tracks.get(idx).cloned() {
                                        let _ = app
                                            .audio_cmd
                                            .send(crate::audio::AudioCommand::Play(track));
                                    }
                                }
                            }
                            Tab::Queue => {
                                let status = app.audio_status.borrow().clone();
                                if idx < status.queue.len() {
                                    app.queue_sel = idx;
                                    let _ = app.audio_cmd.send(crate::audio::AudioCommand::Play(
                                        status.queue[idx].clone(),
                                    ));
                                }
                            }
                            Tab::Lyrics | Tab::Visual => {}
                        }
                        return;
                    }
                }
            }
            // Clicking the right edge of the visualizer cycles its style.
            if let Some(rect) = app.viz_rect {
                if is_inside(Some(rect), me.column, me.row)
                    && me.column >= rect.right().saturating_sub(4)
                {
                    let styles = ["filled", "bars", "mirrored", "wave"];
                    let cur = styles
                        .iter()
                        .position(|s| *s == app.settings.viz_style.as_str())
                        .unwrap_or(0);
                    app.settings.viz_style = styles[(cur + 1) % styles.len()].to_string();
                    let _ = app.settings.save();
                    app.toast = Some((
                        format!("Visuals: {}", app.settings.viz_style),
                        std::time::Instant::now(),
                    ));
                    return;
                }
            }
            // Clicking the dotted progress line seeks to that point.
            if let Some(rect) = app.wave_rect {
                if me.row == rect.y && me.column >= rect.x && me.column < rect.x + rect.width {
                    let status = app.audio_status.borrow().clone();
                    if status.total_secs > 0.0 {
                        let inner = rect.width.saturating_sub(12) as f64;
                        let into = (me.column - rect.x).saturating_sub(6) as f64;
                        let pct = (into / inner.max(1.0)).clamp(0.0, 1.0);
                        let target = pct * status.total_secs;
                        let _ = app.audio_cmd.send(crate::audio::AudioCommand::Seek(target));
                        app.toast = Some((
                            format!("seeking to {}", ting_core::format_mmss(target)),
                            std::time::Instant::now(),
                        ));
                    }
                }
            }
        }
        MouseEventKind::Drag(MouseButton::Left) if app.pill_mode => {
            // Live drag: whichever screen half the cursor is on becomes
            // the pill's corner — dragging feels like physically parking.
            let _ = app.pill_drag_dx; // anchor retained for future free-move
            app.pill_drag_dx = me.column as i16;
            app.pill_drag_dy = me.row as i16;
            let (w, h) = crossterm::terminal::size().unwrap_or((80, 24));
            let left = me.column < w / 2;
            let top = me.row < h / 2;
            let corner = match (left, top) {
                (true, true) => "top-left",
                (false, true) => "top-right",
                (true, false) => "bottom-left",
                (false, false) => "bottom-right",
            };
            if app.settings.pill.corner != corner {
                app.settings.pill.corner = corner.to_string();
                app.desktop_pill.write().corner = crate::ui::desktop_pill::Corner::parse(corner);
                let _ = app.settings.save();
            }
        }
        MouseEventKind::Up(MouseButton::Left) if app.pill_mode => {
            // Reset the drag anchor on release.
            app.pill_drag_dx = 0;
            app.pill_drag_dy = 0;
        }
        _ => {}
    }
}

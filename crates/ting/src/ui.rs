//! Terminal UI: splash (A) + player (B) layouts, input, art integration.
#![allow(non_snake_case)]
pub mod art;
pub mod artimg;
pub mod desktop_pill;
mod detail;
mod discover;
pub mod fx;
pub mod scenery;
mod input;
pub mod look;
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
pub mod visual;
pub mod viznow;

use crate::app::{App, FocusList, Tab, View};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{Block, BorderType, Borders, Clear};
pub use input::{is_fetch_url, on_key, on_mouse, on_paste, rescan_library};
pub use look::*;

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
    } else if matches!(app.playlist_prompt, Some(crate::app::PlaylistPrompt::Name(..))) {
        "ENTER save · Esc cancel"
    } else if app.playlist_prompt.is_some() {
        "ENTER add · N new · Esc close"
    } else if app.device_chooser_open {
        "↑↓ choose · ENTER switch · Esc close"
    } else {
        match app.view {
            View::Settings => "↑↓ move · ←→ change · ? help · Esc back · q quit",
            View::Discover => "↑↓ choose · ←→ shelf · ENTER play · a queue · ? help · Esc back · q quit",
            View::Stats => "S switch view · ? help · Esc back · q quit",
            View::NowPlayingViz => "V style · c family · SPACE pause · Esc back · q quit",
            View::Splash => "←→ choose · ENTER open · ? help · q quit",
            View::AlbumDetail | View::ArtistDetail => "↑↓ choose · ENTER play · a queue · Esc back · q quit",
            View::Player => match app.tab {
                Tab::Queue => "J/K move · x remove · C clear · L save · Esc back · q quit",
                Tab::Visual => "c style · space pause · ←→ tabs · Esc back · q quit",
                Tab::Lyrics => "l refetch · , . sync · ←→ tabs · Esc back · q quit",
                Tab::NowPlaying if app.focused_list == FocusList::Live => {
                    if app.live.query.is_empty() {
                        "space play/pause · ↑↓ choose · Tab your list · Esc back · ? help"
                    } else {
                        "↑↓ choose · ENTER play · Tab your list · Esc clear"
                    }
                }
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
            Tab::Lyrics => Some("l refetch · , . sync · ←→ tabs · ? help"),
            Tab::NowPlaying if app.focused_list == FocusList::Live => {
                Some(if app.live.query.is_empty() {
                    "space play/pause · Tab your list · ? help"
                } else {
                    "ENTER play · Tab your list · Esc clear"
                })
            }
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

pub use art::ArtState;

/// Live theme; apply_theme swaps it and every screen follows.
pub static THEME: std::sync::LazyLock<parking_lot::RwLock<ting_core::Theme>> =
    std::sync::LazyLock::new(|| {
        parking_lot::RwLock::new(ting_core::theme_by_name(ting_core::DEFAULT_THEME).unwrap())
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
    ting_core::DEFAULT_THEME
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
    /// The family a settings file names; anything unknown is the spectrum.
    pub fn from_name(name: &str) -> Self {
        match name {
            "waveform" => VisualizerKind::Waveform,
            "oscilloscope" => VisualizerKind::Oscilloscope,
            _ => VisualizerKind::Spectrum,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            VisualizerKind::Spectrum => "spectrum",
            VisualizerKind::Waveform => "waveform",
            VisualizerKind::Oscilloscope => "oscilloscope",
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

/// How long a message stays up.
const TOAST_SECS: f32 = 4.0;

pub fn draw(f: &mut ratatui::Frame, app: &mut App) {
    app.fx.begin(app.view, app.tab, app.settings.reduced_motion);
    app.fx.screen = (f.area().width, f.area().height);
    // Graphics and click targets are recorded afresh every frame by
    // whichever view owns them, so leaving a view retires both.
    app.gfx = Default::default();
    app.tab_rects.clear();
    app.list_rect = None;
    app.box_rect = None;
    app.viz_rect = None;
    app.wave_rect = None;
    // A toast belongs to the screen that raised it: switching views
    // retires it so stale messages never leak across screens.
    if app.last_drawn_view.is_some() && app.last_drawn_view != Some(app.view) {
        app.toast = None;
    }
    app.last_drawn_view = Some(app.view);
    if app.toast.as_ref().is_some_and(|(_, at)| at.elapsed().as_secs_f32() >= TOAST_SECS) {
        app.toast = None;
    }
    let bg = Block::new().style(Style::new().bg(BG()));
    f.render_widget(bg, f.area());
    if app.pill_mode {
        pill::draw(f, app);
        draw_scene(f, app);
        draw_toast(f, app);
        return;
    }
    match app.view {
        View::Splash => splash::draw(f, app),
        View::Player => player::draw(f, app),
        View::NowPlayingViz => viznow::draw(f, app),
        View::Settings => settings_ui::draw(f, app),
        View::ArtistDetail | View::AlbumDetail => detail::draw(f, app),
        View::Stats => stats_ui::draw(f, app),
        View::Discover => discover::draw(f, app),
    }
    draw_scene(f, app);
    // A new screen comes up out of the page colour instead of snapping in.
    let t = app.fx.view_fade();
    let area = f.area();
    fx::fade_area(f.buffer_mut(), area, BG(), t);

    let boxed = app.palette_open
        || app.search_open
        || app.playlist_prompt.is_some()
        || app.device_chooser_open
        || app.settings_prompt.is_some()
        || app.show_help
        || app.show_fetch_prompt
        || app.tour_step.is_some()
        || app.tag_edit.is_some();
    if !boxed {
        draw_toast(f, app);
        return;
    }
    if app.settings_prompt.is_some() {
        settings_ui::draw_prompt(f, app);
    }
    if app.tour_step.is_some() {
        draw_tour(f, app);
    }
    if app.tag_edit.is_some() {
        draw_tag_edit(f, app);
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
    if app.show_fetch_prompt {
        draw_fetch_prompt(f, app);
    }
    if app.show_help {
        draw_help(f, app);
    }
}

/// What a living theme has moving behind the words. Painted last, so it can
/// keep clear of everything that is already there.
fn draw_scene(f: &mut ratatui::Frame, app: &mut App) {
    let theme = *THEME.read();
    let Some(look) = scenery::look(theme.name) else {
        return;
    };
    let moving = app.fx.live && !app.fx.reduced;
    let clock = moving.then_some(app.fx.time);
    let kept: Vec<Rect> = [app.gfx.art, app.gfx.disc, app.gfx.logo].into_iter().flatten().collect();
    let at = app.fx.clock();
    app.fx.world.draw(f.buffer_mut(), look.scene, BG(), &kept, at, clock);
    app.fx.moving |= moving;
}

/// Open a box over the screen: what is behind sinks back and stops taking
/// clicks. Returns the inside, one cell in from the border all round.
pub(crate) fn open_box(f: &mut ratatui::Frame, app: &mut App, area: Rect, title: &str) -> Rect {
    dim_backdrop(f);
    app.fx.cover(area);
    let p = Palette::now();
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(p.accent))
        .title(title.to_string())
        .style(Style::new().bg(p.surface));
    let inner = block.inner(area);
    f.render_widget(Clear, area);
    f.render_widget(block, area);
    inner
}

/// Text being typed, with its caret; when it outgrows the room the end
/// stays in view, because that is where the typing happens.
pub(crate) fn put_field(
    buf: &mut ratatui::buffer::Buffer,
    (x, y): (u16, u16),
    room: usize,
    text: &str,
    caret: bool,
    p: &Palette,
) {
    let mut shown = text;
    while cells(shown) + 1 > room && !shown.is_empty() {
        let first = shown.chars().next().map_or(1, char::len_utf8);
        shown = &shown[first..];
    }
    let x = put(buf, x, y, room, shown, p.plain().add_modifier(Modifier::BOLD));
    if caret {
        put(buf, x, y, 1, "▏", Style::new().fg(p.accent));
    }
}

/// Safe, small tag editor: two fields, plain instructions, no raw paths.
fn draw_tag_edit(f: &mut ratatui::Frame, app: &mut App) {
    let Some(edit) = app.tag_edit.clone() else {
        return;
    };
    let w = 64.min(f.area().width.saturating_sub(2));
    let area = center_rect(f.area(), w, 5);
    let inner = open_box(f, app, area, " Edit tags ");
    let p = Palette::now();
    let buf = f.buffer_mut();
    let room = inner.width.saturating_sub(10) as usize;
    for (n, label, value) in [(0, "title", &edit.title), (1, "artist", &edit.artist)] {
        let y = inner.y + n as u16;
        let on = edit.field == n;
        put(buf, inner.x + 1, y, 8, label, if on { p.strong() } else { p.quiet() });
        // Only the focused field carries the caret.
        put_field(buf, (inner.x + 9, y), room, value, on, &p);
    }
    let hint = "Tab · Ctrl-S save · Esc cancel";
    put(buf, inner.x + 1, inner.y + 2, room + 8, hint, p.quiet());
}

fn tour_content(step: u8) -> (&'static str, &'static [&'static str], &'static str) {
    match step {
        0 => (
            "Welcome to ting",
            &[
                "Pick a song on the left, then press Enter to play.",
                "Space pauses. n and p skip. That's enough to start.",
            ],
            "SPACE next · ENTER open ting · Esc skip",
        ),
        1 => (
            "Find anything, fast",
            &[
                "Press / and type a few letters — title, artist or album.",
                "Paste a link there and press Enter to fetch it.",
            ],
            "SPACE next · ENTER open ting · Esc skip",
        ),
        2 => (
            "Keep the good ones",
            &[
                "Press a to queue a track, P to add it to a playlist.",
                "← and → switch Now Playing, Lyrics, Queue and Visual.",
            ],
            "SPACE next · ENTER open ting · Esc skip",
        ),
        _ => (
            "Make it yours",
            &[
                "T changes colors, o opens settings, V changes the visuals.",
                "Press ? whenever you want the full key list.",
            ],
            "SPACE next · ENTER open ting · Esc skip",
        ),
    }
}

/// Wrapped tour lines for a given inner width. Exposed so render tests can
/// assert every line fits before checking the frame.
pub fn tour_lines(step: u8, inner_w: usize) -> Vec<String> {
    let (title, body, hint) = tour_content(step);
    let mut lines = vec![title.to_string()];
    for row in body {
        lines.extend(wrap(row, inner_w.max(8)));
    }
    lines.extend(wrap(hint, inner_w.max(8)));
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
    let rows = tour_lines(step, area.width.saturating_sub(4) as usize);
    let hint_rows = wrap(tour_content(step).2, area.width.saturating_sub(4) as usize).len();
    let p = Palette::now();
    // No backdrop here: the tour walks the home screen, so the wordmark
    // and the art stay alive behind it.
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(p.accent))
        .title(format!(" A quick tour · {}/4 ", step + 1))
        .style(Style::new().bg(p.surface));
    let inner = block.inner(area);
    f.render_widget(Clear, area);
    f.render_widget(block, area);
    app.fx.hit(area, fx::Hit::Panel);
    for (i, row) in rows.iter().enumerate().take(inner.height as usize) {
        let style = if i == 0 {
            p.strong()
        } else if i + hint_rows >= rows.len() {
            p.quiet()
        } else {
            p.plain()
        };
        let room = inner.width.saturating_sub(1) as usize;
        put(f.buffer_mut(), inner.x + 1, inner.y + i as u16, room, row, style);
    }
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
    let p = Palette::now();
    let light = THEME.read().light();
    let shade = |c: Color| -> Color {
        match c {
            // On light paper what is behind fades into the paper.
            c if light => mix(c, p.bg, 0.6),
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
    let x = frame.x + (frame.width.saturating_sub(w)) / 2;
    let above = |rows: u16| Rect::new(x, frame.bottom().saturating_sub(h + rows), w, h);
    match app.view {
        // The big visual paints right down to the bottom chrome, so the
        // message parks in the air at the top.
        View::NowPlayingViz => Rect::new(x, frame.y + 3, w, h),
        View::Player => {
            // Just above the dock: the progress line and the keys always
            // stay readable.
            let rows = player::player_rows(frame.height, false, false);
            above(frame.height - rows.dock)
        }
        View::Stats | View::AlbumDetail | View::ArtistDetail => above(3),
        View::Splash | View::Settings | View::Discover => above(2),
    }
}

/// Two lines broken where the sentence pauses, when a message is a little
/// too long for one: "…install it, / then press F to try again".
fn split_clause(msg: &str, w: usize) -> Option<Vec<String>> {
    if cells(msg) <= w {
        return None;
    }
    [". ", ", ", " — "].iter().find_map(|pause| {
        msg.match_indices(pause)
            .map(|(i, _)| msg.split_at(i + pause.len()))
            .filter(|(a, b)| cells(a.trim_end()) <= w && cells(b) <= w)
            .min_by_key(|(a, b)| cells(a).abs_diff(cells(b)))
            .map(|(a, b)| vec![a.trim_end().to_string(), b.to_string()])
    })
}

fn draw_toast(f: &mut ratatui::Frame, app: &mut App) {
    let Some((msg, at)) = app.toast.clone() else {
        return;
    };
    let screen = f.area();
    // Wrap to the narrowest width that still fits the message, so the box
    // hugs its text instead of spanning an arbitrary band.
    let inner = cells(&msg).clamp(20, (screen.width.saturating_sub(8) as usize).clamp(20, 72));
    let mut lines = split_clause(&msg, inner).unwrap_or_else(|| wrap(&msg, inner));
    let text_w = lines.iter().map(|l| cells(l)).max().unwrap_or(0);
    let area = if app.pill_mode {
        // Parked right beside the pill, one row of air between, so the
        // message and the pill read as one unit.
        let w = (text_w as u16 + 4).max(24).min(screen.width.saturating_sub(4));
        let h = (lines.len() as u16 + 2)
            .min(screen.height.saturating_sub(2))
            .max(3);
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
        toast_rect(screen, app, lines.len(), text_w)
    };
    let room = area.height.saturating_sub(2) as usize;
    if lines.len() > room {
        lines.truncate(room);
        if let Some(last) = lines.last_mut() {
            *last = fit(&format!("{last} …"), inner);
        }
    }
    // The border cells keep the screen colour, so no halo shows outside
    // the rounded corners; only the inside is filled.
    let p = Palette::now();
    let fill = mix(p.surface, p.accent, 0.16);
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(p.accent))
        .style(Style::new().bg(p.bg));
    let inside = block.inner(area);
    f.render_widget(Clear, area);
    f.render_widget(block, area);
    f.render_widget(Block::new().style(Style::new().bg(fill)), inside);
    for (i, line) in lines.iter().enumerate() {
        let x = inside.x + (inside.width.saturating_sub(cells(line) as u16)) / 2;
        let w = inside.width as usize;
        put(f.buffer_mut(), x, inside.y + i as u16, w, line, p.plain());
    }
    // In and out over a few frames; still while it is being read.
    if app.fx.live && !app.settings.reduced_motion {
        let age = at.elapsed().as_secs_f32();
        let t = (age / 0.14).min((TOAST_SECS - age) / 0.35);
        fx::fade_area(f.buffer_mut(), area, p.bg, fx::ease_out(t));
    }
}

fn draw_fetch_prompt(f: &mut ratatui::Frame, app: &mut App) {
    // Screens with a cover on the right get the box inside their left
    // column, clear of the frame around the art.
    let screen = f.area();
    let plays_right = matches!(
        app.view,
        View::Player | View::AlbumDetail | View::ArtistDetail | View::Stats | View::Discover
    );
    let area = if plays_right && !app.pill_mode {
        let left = player::player_columns(screen)[0];
        let w_box = left.width.saturating_sub(3).clamp(8, 60);
        let x = 2 + (left.width.saturating_sub(2).saturating_sub(w_box + 1)) / 2;
        let y = screen.y + (screen.height.saturating_sub(4)) / 3;
        Rect::new(x, y, w_box, 4)
    } else {
        center_rect(screen, 60.min(screen.width.saturating_sub(4)), 4)
    };
    let inner = open_box(f, app, area, " Fetch a link ");
    let p = Palette::now();
    let w = inner.width.saturating_sub(1) as usize;
    let buf = f.buffer_mut();
    let hint = "Paste URL · ENTER fetch · Esc cancels";
    put(buf, inner.x + 1, inner.y, w, hint, p.quiet());
    put(buf, inner.x + 1, inner.y + 1, w, "▸", Style::new().fg(p.accent));
    let at = (inner.x + 3, inner.y + 1);
    put_field(buf, at, w.saturating_sub(3), &app.fetch_prompt_text, true, &p);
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

fn draw_help(f: &mut ratatui::Frame, app: &mut App) {
    type Keys = &'static [(&'static str, &'static str)];
    let compact: Keys = &[
        ("SPACE n p", "play/pause/next/prev"),
        ("← →  Ctrl← →", "tabs · seek"),
        ("+ -  = : 0", "volume · speed · mute"),
        ("/ j ; i ^P", "search · jump · palette"),
        ("m M w", "pill · desktop pill · full screen"),
        ("s e t z", "shuffle · repeat · sleep"),
        ("V d F R", "style · device · fetch · rescan"),
        ("o S T E", "settings · stats · theme · EQ"),
        ("N P U Ctrl-E", "playlists · add · undo · tag edit"),
        ("D q", "discover · quit"),
    ];
    let full: Keys = &[
        ("SPACE n p", "play / pause / next / prev"),
        ("← →  Ctrl← →", "tabs · seek"),
        ("+ -  = : 0", "volume · speed · mute"),
        ("/", "search music, playlists, commands"),
        ("j  ; i ^P", "jump · command palette"),
        ("m M  w", "mini / desktop pill · full screen"),
        ("s  e", "smart shuffle · repeat"),
        ("t  z", "sleep · sleep-at-end"),
        ("V  c  v", "visual style · family · strip"),
        ("d  F  R", "device · fetch link · rescan"),
        ("1 2 3 4", "player · discover · stats · settings"),
        ("T  E", "theme · cycle sound shape"),
        ("N  P  U", "new playlist · add · undo"),
        ("Ctrl-E", "edit tags · Ctrl-Z undo"),
        ("q", "back / quit"),
    ];
    let (title, here): (&str, Keys) = match app.view {
        View::Splash => (
            "home",
            &[("← →", "choose pill"), ("ENTER", "open that view")],
        ),
        View::Player => match app.tab {
            Tab::NowPlaying => (
                "player · now playing",
                &[
                    ("TAB", "between the search box and your list"),
                    ("↑ ↓", "browse the sidebar · PgUp PgDn faster"),
                    ("ENTER", "play the selected track"),
                    ("a", "queue the selected track"),
                    ("[ ]", "switch Recent / Tracks / Artists"),
                    ("g", "open this track's album"),
                    (">", "change sort: name / artist / newest"),
                    ("G / B !", "filter to this artist / album · clear"),
                ],
            ),
            Tab::Lyrics => (
                "player · lyrics",
                &[
                    (",  .", "shift sync earlier / later"),
                    ("l", "look up these lyrics again"),
                    ("click", "jump to that line"),
                ],
            ),
            Tab::Visual => (
                "player · visual",
                &[
                    ("c", "spectrum / waveform / oscilloscope"),
                    ("V", "cycle spectrum style"),
                    ("w", "fill the whole screen"),
                ],
            ),
            Tab::Queue => (
                "player · queue",
                &[
                    ("↑ ↓", "choose a queue row"),
                    ("ENTER", "play it now"),
                    ("J / K", "move the chosen row"),
                    ("x", "remove the chosen row"),
                    ("C", "clear the queue"),
                    ("L", "save the queue as a playlist"),
                    ("e", "repeat off / one / all"),
                ],
            ),
        },
        View::ArtistDetail | View::AlbumDetail => (
            "detail",
            &[
                ("↑ ↓", "choose a track"),
                ("ENTER", "play the chosen track"),
                ("a", "queue the chosen track"),
                ("A", "queue all of them"),
                ("Esc", "back to the player"),
            ],
        ),
        View::Discover => (
            "discover",
            &[
                ("↑ ↓", "choose a track"),
                ("← →", "one shelf over"),
                ("ENTER", "play it"),
                ("a", "queue it"),
                ("Esc", "back"),
            ],
        ),
        View::NowPlayingViz => (
            "full-screen player",
            &[
                ("← → ↑ ↓", "seek · volume"),
                ("V", "cycle the visual style"),
                ("c", "cycle the visual family"),
                ("Esc", "back"),
            ],
        ),
        View::Stats => ("stats", &[("S Esc", "back to where you were")]),
        View::Settings => (
            "settings",
            &[
                ("↑ ↓", "choose a row"),
                ("← →", "change the value"),
                ("A", "add a folder or art CLI path"),
                ("D", "remove the last music folder"),
                ("Esc", "back"),
            ],
        ),
    };
    let global = if f.area().height < 36 { compact } else { full };
    // This screen's own keys first: they are what the question is about.
    let lines: Vec<Option<(&str, &str)>> = std::iter::once(None)
        .chain(here.iter().copied().map(Some))
        .chain(std::iter::once(None))
        .chain(global.iter().copied().map(Some))
        .collect();
    let area = help_rect(f.area(), lines.len());
    let inner = open_box(f, app, area, " Keys — any key closes ");
    let p = Palette::now();
    let buf = f.buffer_mut();
    let w = inner.width as usize;
    let mut heading = [title, "everywhere"].into_iter();
    for (i, line) in lines.iter().enumerate().take(inner.height as usize) {
        let y = inner.y + i as u16;
        match line {
            None => {
                let name = heading.next().unwrap_or_default();
                let x = put(buf, inner.x + 1, y, w - 1, "▛▀ ", Style::new().fg(p.accent));
                put(buf, x, y, w.saturating_sub(5), name, p.strong());
            }
            Some((key, what)) => {
                let bold = Style::new().fg(p.accent).add_modifier(Modifier::BOLD);
                put(buf, inner.x + 1, y, 14, key, bold);
                let room = w.saturating_sub(18);
                put(buf, inner.x + 17, y, room, &fit(what, room), Style::new().fg(p.soft));
            }
        }
    }
}

pub(crate) fn center_rect(r: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(r.width);
    let h = h.min(r.height);
    let x = r.x + (r.width - w) / 2;
    let y = r.y + (r.height.saturating_sub(h)) / 3;
    Rect::new(x, y, w, h)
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

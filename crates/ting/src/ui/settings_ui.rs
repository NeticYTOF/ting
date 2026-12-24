//! Settings screen: keyboard-driven rows for the few things users change.
//! Every change saves immediately; Esc goes back.
use crate::app::App;
use crate::ui::fx::Hit;
use crate::ui::look::{cells, fit, glow, put, scrollbar, Palette};
use crate::ui::{center_rect, motif, open_box, put_field};
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::Frame;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Row {
    MusicDirs,
    AddMusicDir,
    ArtCli,
    Volume,
    Crossfade,
    Quality,
    SourceQuality,
    Eq,
    Theme,
    Visualizer,
    VizStyle,
    CoverArt,
    Contrast,
    ReducedMotion,
    AsciiArt,
    Gradient,
    PillCorner,
    Presence,
}

pub const ROWS: &[Row] = &[
    Row::MusicDirs,
    Row::AddMusicDir,
    Row::ArtCli,
    Row::Volume,
    Row::Crossfade,
    Row::Quality,
    Row::SourceQuality,
    Row::Eq,
    Row::Theme,
    Row::Contrast,
    Row::Visualizer,
    Row::VizStyle,
    Row::CoverArt,
    Row::AsciiArt,
    Row::Gradient,
    Row::ReducedMotion,
    Row::PillCorner,
    Row::Presence,
];

impl Row {
    pub fn label(self) -> &'static str {
        match self {
            Row::MusicDirs => "Music folders",
            Row::AddMusicDir => "Add music folder",
            Row::ArtCli => "Art CLI",
            Row::Volume => "Volume",
            Row::Crossfade => "Crossfade",
            Row::Quality => "Fetch quality",
            Row::SourceQuality => "Quality by source",
            Row::Eq => "Equalizer",
            Row::Theme => "Theme",
            Row::Visualizer => "Visualizer family",
            Row::VizStyle => "Full-screen style",
            Row::CoverArt => "Cover art",
            Row::Contrast => "Contrast theme",
            Row::ReducedMotion => "Reduced motion",
            Row::AsciiArt => "ASCII-only art",
            Row::Gradient => "Spectrum gradient",
            Row::PillCorner => "Pill corner",
            Row::Presence => "Presence URL",
        }
    }

    pub fn value(self, app: &App) -> String {
        match self {
            Row::MusicDirs => {
                let dirs = &app.settings.music_dirs;
                let name = |p: &std::path::PathBuf| {
                    p.file_name().map_or_else(
                        || p.to_string_lossy().to_string(),
                        |n| n.to_string_lossy().to_string(),
                    )
                };
                match dirs.as_slice() {
                    [] => "none".into(),
                    all => all.iter().map(name).collect::<Vec<_>>().join(", "),
                }
            }
            Row::AddMusicDir => "press A".into(),
            Row::ArtCli => app
                .settings
                .art_cli
                .as_ref()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "default".into()),
            Row::Volume => format!("{:.0}%", app.settings.volume * 100.0),
            Row::Crossfade => {
                if app.settings.crossfade_secs == 0 {
                    "off".into()
                } else {
                    format!("{}s", app.settings.crossfade_secs)
                }
            }
            Row::Quality => app.settings.quality.clone(),
            Row::SourceQuality => {
                let source = crate::fetch::SOURCES
                    .get(app.source_quality_sel)
                    .copied()
                    .unwrap_or("audio");
                let q = app.settings.source_qualities.get(source);
                format!("{source} · {}", q.map_or("auto", |q| q.as_str()))
            }
            Row::Eq => app.settings.eq.clone(),
            Row::Theme => app.settings.theme.clone(),
            Row::Visualizer => app.settings.visualizer.clone(),
            Row::VizStyle => app.settings.viz_style.clone(),
            Row::CoverArt => bool_text(app.settings.show_art),
            Row::Contrast => bool_text(crate::ui::THEME.read().name == "contrast"),
            Row::ReducedMotion => bool_text(app.settings.reduced_motion),
            Row::AsciiArt => bool_text(app.settings.ascii_art),
            Row::Gradient => bool_text(app.settings.viz_gradient),
            Row::PillCorner => app.settings.pill.corner.clone(),
            Row::Presence => app
                .settings
                .presence_url
                .clone()
                .unwrap_or_else(|| "off".into()),
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Row::MusicDirs => "A adds another folder, D removes the last one.",
            Row::AddMusicDir => "Press A to add another folder.",
            Row::ArtCli => "Enter sets the path to the art tool.",
            Row::Volume => "Left and right change the volume.",
            Row::Crossfade => "Left and right change the fade time.",
            Row::Quality => "Left and right change the quality.",
            Row::SourceQuality => "Left and right pick the source, Enter its quality.",
            Row::Eq => "Left and right change the sound balance.",
            Row::Theme => "Left and right change the palette.",
            Row::Visualizer => "Left and right change the visualizer family.",
            Row::VizStyle => "Left and right change the visual style.",
            Row::CoverArt => "Left and right turn cover art on or off.",
            Row::Contrast => "Left and right turn the high-contrast theme on or off.",
            Row::ReducedMotion => "Left and right turn animation on or off.",
            Row::AsciiArt => "Left and right switch the art rendering.",
            Row::Gradient => "Left and right turn the gradient on or off.",
            Row::PillCorner => "Left and right move the pill corner.",
            Row::Presence => "Press A to set the URL.",
        }
    }
}

fn bool_text(on: bool) -> String {
    if on {
        "on".into()
    } else {
        "off".into()
    }
}

const GROUPS: &[(&str, &[Row])] = &[
    ("LIBRARY", &[Row::MusicDirs, Row::AddMusicDir, Row::ArtCli]),
    (
        "SOUND",
        &[
            Row::Volume,
            Row::Crossfade,
            Row::Quality,
            Row::SourceQuality,
            Row::Eq,
        ],
    ),
    (
        "LOOK",
        &[
            Row::Theme,
            Row::Contrast,
            Row::Visualizer,
            Row::VizStyle,
            Row::CoverArt,
            Row::AsciiArt,
            Row::Gradient,
            Row::ReducedMotion,
        ],
    ),
    ("BEHAVIOUR", &[Row::PillCorner]),
    ("ADVANCED", &[Row::Presence]),
];

/// One printed line of the list.
#[derive(Clone, Copy, PartialEq)]
enum Item {
    Head(&'static str),
    Air,
    Row(usize),
}

pub fn draw(f: &mut Frame, app: &mut App) {
    let full = f.area();
    let area = Rect::new(full.x + 1, full.y, full.width.saturating_sub(2), full.height);
    if area.height < 10 || area.width < 24 {
        return;
    }
    let p = Palette::now();
    motif::header(f, app, "SETTINGS");

    let mut items: Vec<Item> = Vec::new();
    let mut idx = 0;
    for (name, rows) in GROUPS {
        if !items.is_empty() {
            items.push(Item::Air);
        }
        items.push(Item::Head(name));
        items.extend((idx..idx + rows.len()).map(Item::Row));
        idx += rows.len();
    }

    // The list on its panel, air, what the row does, air, keys.
    let foot = area.y + crate::ui::look::foot(area.height);
    let h = foot - area.y - 5;
    let drop = u16::from(h as usize > items.len());
    let top = area.y + 1 + drop;
    let side = if full.width >= 110 && h >= 22 { area.width * 9 / 20 } else { 0 };
    let card = Rect::new(area.x, top, area.width - side, h + 1 - drop);
    glow(f.buffer_mut(), card, (0.0, 0.0), 0.12, &p);
    if side > 0 {
        let right = Rect::new(card.right() + 2, top, side - 2, card.height);
        draw_preview(f, app, right, &p);
    }
    let list = Rect::new(area.x + 3, top + 1, card.width.saturating_sub(5), h - drop);
    let room = list.height as usize;
    let sel = items
        .iter()
        .position(|i| *i == Item::Row(app.settings_sel))
        .unwrap_or(0);
    let mut start = if items.len() <= room {
        0
    } else {
        // Keep a row of context below while there is one.
        (sel + 2).saturating_sub(room).min(items.len() - room)
    };
    // The window never opens on a blank line.
    while start > 0 && items.get(start) == Some(&Item::Air) {
        start += 1;
    }
    let mut end = (start + room).min(items.len());
    while end > sel + 1 && !matches!(items[end - 1], Item::Row(_)) {
        end -= 1;
    }
    // Scrolled past a group's title: it rides the top row instead.
    let pinned = match items.get(start) {
        Some(Item::Row(_)) if start > 0 => items[..start]
            .iter()
            .rev()
            .find(|i| matches!(i, Item::Head(_)))
            .copied(),
        _ => None,
    };
    for (n, item) in items[start..end].iter().enumerate() {
        let y = list.y + n as u16;
        let item = if n == 0 { pinned.unwrap_or(*item) } else { *item };
        match item {
            Item::Air => {}
            Item::Head(name) => {
                put(f.buffer_mut(), list.x, y, list.width as usize, name, p.strong());
            }
            Item::Row(i) => draw_row(f, app, i, Rect::new(list.x, y, list.width, 1), &p),
        }
    }
    scrollbar(f.buffer_mut(), list, start, items.len(), &p);

    // Count hidden settings only — never titles or blanks.
    let hidden = |part: &[Item]| part.iter().filter(|i| matches!(i, Item::Row(_))).count();
    let above = hidden(&items[..start + usize::from(pinned.is_some())]);
    let below = hidden(&items[end..]);
    let row = ROWS.get(app.settings_sel).copied().unwrap_or(Row::Volume);
    let mut hint = row.hint().to_string();
    if above > 0 {
        hint.push_str(&format!("   ↑ {above} above"));
    }
    if below > 0 {
        hint.push_str(&format!("   ↓ {below} more"));
    }
    let w = area.width.saturating_sub(5) as usize;
    let buf = f.buffer_mut();
    put(buf, list.x, foot - 2, w, &fit(&hint, w), Style::new().fg(p.soft));
    let keys = Rect::new(list.x, foot, w as u16, 1);
    let mut text = crate::ui::footer_hint(app);
    if cells(text) > w {
        text = crate::ui::compact_footer_hint(app).unwrap_or(text);
    }
    motif::hint_line(buf, keys, text, &p);
}

/// What the choices on the left look like: every theme in its own colours,
/// and the visualizer as it is set right now.
fn draw_preview(f: &mut Frame, app: &mut App, area: Rect, p: &Palette) {
    glow(f.buffer_mut(), area, (1.0, 0.0), 0.2, p);
    let inner = Rect::new(area.x + 2, area.y + 1, area.width.saturating_sub(4), area.height - 2);
    let w = inner.width as usize;
    let buf = f.buffer_mut();
    put(buf, inner.x, inner.y, w, "THEMES", p.strong());
    let album = crate::ui::album_theme_on();
    for (i, t) in ting_core::THEMES.iter().enumerate() {
        let y = inner.y + 2 + i as u16;
        if y >= inner.bottom() {
            return;
        }
        let rgb = |(r, g, b): (u8, u8, u8)| ratatui::style::Color::Rgb(r, g, b);
        let on = !album && app.settings.theme == t.name;
        let x = put(buf, inner.x, y, 2, if on { "▶ " } else { "  " }, p.strong());
        let x = put(buf, x, y, 6, "  Aa  ", Style::new().fg(rgb(t.accent)).bg(rgb(t.bg)));
        let x = put(buf, x, y, 4, "████", Style::new().fg(rgb(t.accent)));
        let x = put(buf, x, y, 2, "██", Style::new().fg(rgb(t.dim)));
        put(buf, x + 2, y, 20, t.name, if on { p.strong() } else { p.calm() });
    }
    let y = inner.y + 2 + ting_core::THEMES.len() as u16;
    let mark = if album { "▶ " } else { "  " };
    let x = put(buf, inner.x, y, 2, mark, p.strong());
    let style = if album { p.strong() } else { p.calm() };
    put(buf, x, y, w - 2, "album        colours from the cover", style);

    let y = y + 2;
    let left = inner.bottom().saturating_sub(y);
    if left >= 6 {
        let status = app.audio_status.borrow().clone();
        let r = Rect::new(inner.x, y, inner.width, 1);
        let label = format!("{} · {}", app.visualizer.label(), app.settings.viz_style);
        put(f.buffer_mut(), r.x, r.y, w, &label, p.strong());
        let pane = Rect::new(inner.x, y + 2, inner.width, left - 2);
        crate::ui::visual::draw_pane(f, app, &status, pane);
    }
}

/// ` ▶ Volume ......... [▪▪▪▪⋅⋅⋅⋅⋅⋅] 40%`
fn draw_row(f: &mut Frame, app: &mut App, i: usize, area: Rect, p: &Palette) {
    let Some(row) = ROWS.get(i).copied() else {
        return;
    };
    let on = i == app.settings_sel;
    let w = area.width as usize;
    let value_col = 25.min(w / 2);
    let mut value = row.value(app);
    if row == Row::Volume && w >= 50 {
        let lit = (app.settings.volume * 10.0).round() as usize;
        let lit = lit.min(10);
        value = format!("{value:<5} {}{}", "▪".repeat(lit), "⋅".repeat(10 - lit));
    }
    let value = fit(&value, w.saturating_sub(value_col + 3));
    // The band closes two cells after the value: sized to the row, not to
    // the window.
    let band_w = (value_col + 1 + cells(&value) + 2).min(w) as u16;
    let (ink, quiet, val) = if on {
        let band = p.band(true);
        f.buffer_mut().set_style(Rect::new(area.x, area.y, band_w, 1), band);
        (band, band, band)
    } else {
        (p.plain(), Style::new().fg(p.faint), Style::new().fg(p.accent))
    };
    let buf = f.buffer_mut();
    put(buf, area.x + 1, area.y, 1, if on { "▶" } else { " " }, ink);
    let x = put(buf, area.x + 3, area.y, value_col, row.label(), ink) + 1;
    let dots = (area.x as usize + value_col).saturating_sub(x as usize).max(2);
    let x = put(buf, x, area.y, dots, &".".repeat(dots), quiet) + 1;
    put(buf, x, area.y, w.saturating_sub((x - area.x) as usize), &value, val);
    app.fx.hits.push((area, Hit::SettingRow(i)));
}

pub(crate) fn draw_prompt(f: &mut Frame, app: &mut App) {
    let Some(text) = app.settings_prompt.clone() else {
        return;
    };
    let (title, ask) = match ROWS.get(app.settings_sel) {
        Some(Row::Presence) => (" Presence ", "The URL to tell what is playing:"),
        Some(Row::ArtCli) => (" Art tool ", "Path to the art CLI executable:"),
        _ => (" Add a music folder ", "Path to a folder with music in it:"),
    };
    let w = 64.min(f.area().width.saturating_sub(2));
    let area = center_rect(f.area(), w, 5);
    let inner = open_box(f, app, area, title);
    let p = Palette::now();
    let room = inner.width.saturating_sub(2) as usize;
    let buf = f.buffer_mut();
    put(buf, inner.x + 1, inner.y, room, ask, p.quiet());
    put(buf, inner.x + 1, inner.y + 1, 1, "▸", Style::new().fg(p.accent));
    put_field(buf, (inner.x + 3, inner.y + 1), room.saturating_sub(2), &text, true, &p);
    let keys = Rect::new(inner.x + 1, inner.y + 2, room as u16, 1);
    motif::hint_line(buf, keys, "ENTER saves · Esc cancels", &p);
}

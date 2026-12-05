//! Settings screen: keyboard-driven rows for the few things users change.
//! Every change saves immediately; Esc goes back.
use crate::ui::{ACCENT, DIM};

use crate::app::App;
use crate::ui::motif;
use ratatui::layout::{Constraint, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph};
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
            Row::MusicDirs => app
                .settings
                .music_dirs
                .last()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| "none".into()),
            Row::AddMusicDir => "press A".into(),
            Row::ArtCli => app
                .settings
                .art_cli
                .as_ref()
                .map(|p| p.to_string_lossy().to_string())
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
                app.settings
                    .source_qualities
                    .get(source)
                    .cloned()
                    .unwrap_or_else(|| "auto".into())
            }
            Row::Eq => app.settings.eq.clone(),
            Row::Theme => app.settings.theme.clone(),
            Row::Visualizer => app.settings.visualizer.clone(),
            Row::VizStyle => app.settings.viz_style.clone(),
            Row::CoverArt => bool_text(app.settings.show_art),
            Row::Contrast => crate::ui::THEME.read().name.to_string(),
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
            Row::MusicDirs => "A adds another folder.",
            Row::AddMusicDir => "Press A to add another folder.",
            Row::ArtCli => "Enter sets the path to the art tool.",
            Row::Volume => "Left and right change the volume.",
            Row::Crossfade => "Left and right change the fade time.",
            Row::Quality => "Left and right change the quality.",
            Row::SourceQuality => "Left and right pick the source kind.",
            Row::Eq => "Left and right change the sound balance.",
            Row::Theme => "Left and right change the palette.",
            Row::Visualizer => "Left and right change the visualizer family.",
            Row::VizStyle => "Left and right change the visual style.",
            Row::CoverArt => "Left and right turn cover art on or off.",
            Row::Contrast => "Left and right cycle the contrast themes.",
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

pub fn draw(f: &mut Frame, app: &mut App) {
    let full = f.area();
    // One-cell screen margin on both sides.
    let area = ratatui::layout::Rect::new(
        full.x + 1,
        full.y,
        full.width.saturating_sub(2),
        full.height,
    );
    //The content starts higher (pass 58, item 4): the rule hugs the
    //header — no gap row rides between them.
    let rows = Layout::vertical([
        Constraint::Length(1), // header
        Constraint::Length(1), // dotted rule
        Constraint::Min(8),    // settings list
        Constraint::Length(1), // gap
        Constraint::Length(1), // selected-row hint
        Constraint::Length(1), // gap
        Constraint::Length(1), // footer hint
    ])
    .split(area);

    motif::header(f, rows[0], 3, "SETTINGS");
    // One title only: the breadcrumb already names the screen, so the
    // rule below it carries no second label.
    f.render_widget(
        motif::dotted_rule(rows[1].width as usize, ""),
        rows[1],
    );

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

    let selected = ROWS.get(app.settings_sel).copied().unwrap_or(Row::Volume);
    // Value column: every leader ends on the same column, every value
    // starts on the same column, and the selection band fills the row.
    let row_w = rows[2].width as usize;
    let value_col = 28.min(row_w / 2);
    let mut flat: Vec<(Option<usize>, Line)> = Vec::new();
    let mut idx = 0;
    for (group_name, group_rows) in GROUPS {
        flat.push((
            None,
            Line::from(Span::styled(
                format!("   {group_name}"),
                Style::new()
                    .fg(ACCENT())
                    .add_modifier(Modifier::BOLD)
                    .bg(crate::ui::BG()),
            )),
        ));
        for row in group_rows.iter() {
            let sel = idx == app.settings_sel;
            let label = row.label();
            let value = row.value(app);
            let label_w = label.chars().count();
            let value_budget = row_w.saturating_sub(value_col + 2);
            let value = if value.chars().count() > value_budget && value_budget > 1 {
                let t: String = value
                    .chars()
                    .take(value_budget - 1)
                    .collect::<String>()
                    .trim_end()
                    .to_string();
                format!("{t}…")
            } else {
                value
            };
            let dot_n = value_col.saturating_sub(3 + label_w).max(2);
            // The band hugs its content (I2): it closes two cells
            // after the value instead of stretching to the panel edge,
            // so the highlight reads as sized to the row, not the
            // window.
            let pad = 2;
            let style = if sel {
                Style::new()
                    .fg(Color::Black)
                    .bg(ACCENT())
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::new().fg(Color::White).bg(crate::ui::BG())
            };
            flat.push((
                Some(idx),
                Line::from(vec![
                    Span::styled("   ", Style::new().bg(crate::ui::BG())),
                    Span::styled(
                        if sel { " ▶ " } else { "   " },
                        Style::new()
                            .fg(if sel { Color::Black } else { DIM() })
                            .bg(if sel { ACCENT() } else { crate::ui::BG() }),
                    ),
                    Span::styled(
                        format!("{label} "),
                        Style::new()
                            .fg(if sel { Color::Black } else { Color::White })
                            .bg(if sel { ACCENT() } else { crate::ui::BG() }),
                    ),
                    Span::styled(
                        ".".repeat(dot_n),
                        Style::new()
                            .fg(if sel { Color::Black } else { DIM() })
                            .bg(if sel { ACCENT() } else { crate::ui::BG() }),
                    ),
                    Span::styled(format!(" {value}{}", " ".repeat(pad)), style),
                ]),
            ));
            idx += 1;
        }
        flat.push((
            None,
            Line::from(Span::styled("", Style::new().bg(crate::ui::BG()))),
        ));
    }

    let visible = rows[2].height as usize;
    let sel_pos = flat
        .iter()
        .position(|(i, _)| *i == Some(app.settings_sel))
        .unwrap_or(0);
    // Group headers live at these flat indices; blanks separate groups
    // and every non-header, non-row entry between them is separator air.
    let is_header = |k: usize| k < flat.len() && flat[k].0.is_none() && !flat[k].1.spans.is_empty();
    let group_header_of = |mut k: usize| -> Option<usize> {
        while k > 0 {
            if is_header(k) {
                return Some(k);
            }
            k -= 1;
        }
        if is_header(0) {
            Some(0)
        } else {
            None
        }
    };
    // Slide only as much as the selection demands (pass 44, fix 2):
    // when the whole list fits the window it never scrolls, and mid
    // lists keep their head until the selection would leave it.
    let mut start = if flat.len() <= visible {
        0
    } else {
        sel_pos
            .saturating_sub(visible.saturating_sub(2))
            .min(flat.len().saturating_sub(visible))
    };
    // A blank separator never opens the window (pass 44, fix 3): the
    // rule meets a header or a row, one consistent top edge.
    while start > 0
        && start < flat.len()
        && flat[start].0.is_none()
        && flat[start].1.spans.is_empty()
    {
        start += 1;
    }
    let mut end = (start + visible).min(flat.len());
    // A group header must never be the window's last line.
    while end - 1 > sel_pos
        && end > start + 1
        && flat.get(end - 1).is_some_and(|(i, _)| i.is_none())
    {
        end -= 1;
    }
    // Pin the LIVE section's header (pass 44, fix 1): whenever the
    // window's first row is not its section's first row, that section's
    // header rides the top row instead.
    let first = start;
    let pin_header = (first > 0 && flat[first].0.is_some())
        .then(|| group_header_of(first))
        .flatten()
        .filter(|&h| h < first);
    let lines: Vec<Line> = if let Some(h) = pin_header {
        let mut v = vec![flat[h].1.clone()];
        let take = end.saturating_sub(start + 1);
        v.extend(
            flat.iter()
                .skip(start + 1)
                .take(take)
                .map(|(_, line)| line.clone()),
        );
        v
    } else {
        flat.iter()
            .skip(start)
            .take(end.saturating_sub(start))
            .map(|(_, line)| line.clone())
            .collect()
    };
    let block = Block::new().style(Style::new().bg(crate::ui::BG()));
    f.render_widget(Paragraph::new(lines).block(block), rows[2]);

    // The hint counts HIDDEN ROWS only — never section headers or
    // blanks — and stays quiet when nothing hides (pass 42).
    let rows_below = flat[end.min(flat.len())..]
        .iter()
        .filter(|(i, _)| i.is_some())
        .count();
    // Count hidden rows above the first VISIBLE row (pass 46): when a
    // pinned header replaces the window's first flat row, that row is
    // itself hidden and must count too.
    let first_shown = start + usize::from(pin_header.is_some());
    let rows_above = flat[..first_shown.min(flat.len())]
        .iter()
        .filter(|(i, _)| i.is_some())
        .count();
    let mut hint_text = format!("   {}", selected.hint());
    if rows_above > 0 {
        hint_text.push_str(&format!("   ↑ {rows_above} above"));
    }
    if rows_below > 0 {
        hint_text.push_str(&format!("   ↓ {rows_below} more"));
    }
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(hint_text, Style::new().fg(DIM()))))
            .style(Style::new().bg(crate::ui::BG())),
        rows[4],
    );
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!("   {}", crate::ui::footer_hint(app)),
            Style::new().fg(DIM()),
        )))
        .style(Style::new().bg(crate::ui::BG())),
        rows[6],
    );
    if app.settings_prompt.is_some() {
        draw_prompt(f, app);
    }
    let _ = Clear;
}

fn draw_prompt(f: &mut Frame, app: &App) {
    let Some(text) = &app.settings_prompt else {
        return;
    };
    let area = centered(f.area(), 56.min(f.area().width), 7);
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(ACCENT()))
        .title(" Type a path or command ")
        .style(Style::new().bg(Color::Rgb(24, 26, 38)));
    let lines = vec![
        Line::from(Span::styled(
            "Path to a music folder, or art CLI executable:",
            Style::new().fg(DIM()),
        )),
        Line::from(vec![
            Span::styled(" > ", Style::new().fg(ACCENT())),
            Span::styled(
                text.clone(),
                Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
            ),
            Span::styled("▏", Style::new().fg(ACCENT())),
        ]),
        Line::from(Span::styled(
            " ENTER saves · Esc cancels",
            Style::new().fg(DIM()),
        )),
    ];
    crate::ui::dim_backdrop(f);
    f.render_widget(Clear, area);
    f.render_widget(Paragraph::new(lines).block(block), area);
}

fn centered(r: ratatui::layout::Rect, w: u16, h: u16) -> ratatui::layout::Rect {
    let w = w.min(r.width);
    let h = h.min(r.height);
    let x = r.x + (r.width - w) / 2;
    let y = r.y + (r.height.saturating_sub(h)) / 3;
    ratatui::layout::Rect::new(x, y, w, h)
}

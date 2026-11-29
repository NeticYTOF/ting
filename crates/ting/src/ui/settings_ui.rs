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
    Row::Visualizer,
    Row::VizStyle,
    Row::CoverArt,
    Row::Contrast,
    Row::ReducedMotion,
    Row::AsciiArt,
    Row::Gradient,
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
            Row::Contrast => "Theme: contrast",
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
            Row::MusicDirs => "The folder where your music lives. A adds another one.",
            Row::AddMusicDir => "Press A to add another folder.",
            Row::ArtCli => "The tool that fetches cover art and palettes.",
            Row::Volume => "Left and right lower or raise the volume.",
            Row::Crossfade => "How songs blend into each other.",
            Row::Quality => "Enter runs the fetch tool for this setting.",
            Row::SourceQuality => "Left and right move between source kinds.",
            Row::Eq => "Change the sound balance.",
            Row::Theme => "The color palette for the app.",
            Row::Visualizer => "The visualizer family.",
            Row::VizStyle => "The full-screen visualizer style.",
            Row::CoverArt => "Show album art when available.",
            Row::Contrast => "Move to a vivid palette from cover art.",
            Row::ReducedMotion => "Turn off animation if motion bothers you.",
            Row::AsciiArt => "Use plain characters instead of art.",
            Row::Gradient => "Blend the visualizer from sky to violet.",
            Row::PillCorner => "The corner the compact little player parks in.",
            Row::Presence => "Set a URL that tracks listening activity.",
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
    let area = f.area();
    let rows = Layout::vertical([
        Constraint::Length(1), // header
        Constraint::Length(2), // selected hint under list
        Constraint::Length(1), // dotted rule
        Constraint::Min(8),    // settings
        Constraint::Length(1), // bottom spacing
    ])
    .split(area);

    motif::header(f, rows[0], 3, "SETTINGS");
    motif::header_right(f, rows[0], "↑↓ move · ←→ change · ? help · Esc back");
    f.render_widget(
        motif::dotted_rule(rows[2].width as usize, "SETTINGS"),
        rows[2],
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
            ],
        ),
        ("BEHAVIOUR", &[Row::ReducedMotion, Row::PillCorner]),
        ("ADVANCED", &[Row::Presence]),
    ];

    let selected = ROWS.get(app.settings_sel).copied().unwrap_or(Row::Volume);
    let mut flat: Vec<(Option<usize>, Line)> = Vec::new();
    let mut idx = 0;
    for (group_name, group_rows) in GROUPS {
        flat.push((
            None,
            Line::from(Span::styled(
                format!("  {group_name}"),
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
            let dot_n = 24usize.saturating_sub(label_w).max(3);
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
                    Span::styled(
                        if sel { "▶ " } else { "  " },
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
                    Span::styled(format!(" {value}"), style),
                ]),
            ));
            idx += 1;
        }
        flat.push((
            None,
            Line::from(Span::styled("", Style::new().bg(crate::ui::BG()))),
        ));
    }

    let visible = rows[3].height as usize;
    let sel_pos = flat
        .iter()
        .position(|(i, _)| *i == Some(app.settings_sel))
        .unwrap_or(0);
    let start = sel_pos.saturating_add(1).saturating_sub(visible);
    let end = (start + visible).min(flat.len());
    let lines: Vec<Line> = flat
        .iter()
        .take(end)
        .skip(start)
        .map(|(_, line)| line.clone())
        .collect();
    let mut block = Block::new();
    block = block.style(Style::new().bg(crate::ui::BG()));
    f.render_widget(Paragraph::new(lines).block(block), rows[3]);

    let hint = selected.hint();
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!(" {hint}"),
            Style::new().fg(DIM()),
        )))
        .style(Style::new().bg(crate::ui::BG())),
        rows[1],
    );
    let _ = rows[4];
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
            "ENTER saves · Esc cancels",
            Style::new().fg(DIM()),
        )),
    ];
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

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
}

pub fn draw(f: &mut Frame, app: &mut App) {
    let area = f.area();
    let rows = Layout::vertical([
        Constraint::Length(2),
        Constraint::Length(2),
        Constraint::Length(2),
        Constraint::Min(8),
        Constraint::Length(2),
    ])
    .split(area);

    motif::header(f, rows[0], 3, "SETTINGS");
    motif::header_right(
        f,
        rows[0],
        "↑↓ choose · ←→ change · A add · D remove · source row: ←→ pick ↑↓ quality · Esc back",
    );
    let mut pills = motif::pills(3);
    pills.spans.insert(0, Span::raw(" "));
    f.render_widget(pills, rows[1]);
    f.render_widget(
        motif::dotted_rule(rows[2].width as usize, "SETTINGS"),
        rows[2],
    );

    let mut lines = Vec::new();
    // Scroll the two-line rows so the highlighted setting is always on
    // screen, even on short terminals.
    let visible = (rows[3].height as usize / 2).max(1);
    let start = app.settings_sel.saturating_sub(visible.saturating_sub(1));
    for (i, row) in ROWS.iter().enumerate().skip(start).take(visible) {
        let selected = i == app.settings_sel;
        let marker = if selected { "▶ " } else { "  " };
        let head_style = if selected {
            Style::new()
                .fg(Color::Black)
                .bg(ACCENT())
                .add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(Color::White)
        };
        lines.push(Line::from(vec![
            Span::styled(
                marker,
                Style::new().fg(if selected { Color::Black } else { DIM() }),
            ),
            Span::styled(format!("{} ", row.label()), head_style),
        ]));
        match row {
            Row::MusicDirs => {
                if app.settings.music_dirs.is_empty() {
                    lines.push(Line::from(Span::styled(
                        "    none yet — press A and type a folder path",
                        Style::new().fg(DIM()),
                    )));
                }
                for dir in &app.settings.music_dirs {
                    lines.push(Line::from(vec![
                        Span::styled("      ", Style::new()),
                        Span::styled(
                            dir.to_string_lossy().to_string(),
                            Style::new().fg(Color::Gray),
                        ),
                        Span::styled("  (D removes the last one)", Style::new().fg(DIM())),
                    ]));
                }
            }
            Row::AddMusicDir => lines.push(Line::from(Span::styled(
                "    press A, then type the folder path",
                Style::new().fg(Color::Gray),
            ))),
            Row::ArtCli => lines.push(Line::from(Span::styled(
                format!(
                    "    {}",
                    app.settings
                        .art_cli
                        .as_ref()
                        .map(|p| p.to_string_lossy().to_string())
                        .unwrap_or_else(|| "ting-art (default)".into())
                ),
                Style::new().fg(Color::Gray),
            ))),
            Row::Volume => lines.push(meter_line(app.settings.volume)),
            Row::Crossfade => lines.push(Line::from(Span::styled(
                format!(
                    "    {}",
                    if app.settings.crossfade_secs == 0 {
                        "off  (← → sets 2 / 4 / 8 / off)"
                    } else {
                        "on  (← → cycles)"
                    }
                ),
                Style::new().fg(Color::Gray),
            ))),
            Row::Quality => lines.push(Line::from(Span::styled(
                format!(
                    "    {}  (← → cycles auto / hi / balanced)",
                    app.settings.quality
                ),
                Style::new().fg(Color::Gray),
            ))),
            Row::SourceQuality => {
                let source = crate::fetch::SOURCES
                    .get(app.source_quality_sel)
                    .copied()
                    .unwrap_or("audio");
                let quality = app
                    .settings
                    .source_qualities
                    .get(source)
                    .map(String::as_str)
                    .unwrap_or("auto");
                lines.push(Line::from(Span::styled(
                    format!("    {source}: {quality}  (← → source · ↑↓ quality)"),
                    Style::new().fg(Color::Gray),
                )));
            }
            Row::Eq => lines.push(Line::from(Span::styled(
                format!("    {}  (← → cycles)", app.settings.eq),
                Style::new().fg(Color::Gray),
            ))),
            Row::Theme => lines.push(Line::from(Span::styled(
                format!(
                    "    {}  (← → cycles presets, then album colors)",
                    app.settings.theme
                ),
                Style::new().fg(Color::Gray),
            ))),
            Row::Visualizer => lines.push(Line::from(Span::styled(
                format!("    {}  (← → cycles)", app.settings.visualizer),
                Style::new().fg(Color::Gray),
            ))),
            Row::VizStyle => lines.push(Line::from(Span::styled(
                format!(
                    "    {}  (← → cycles: filled / bars / mirrored / wave)",
                    app.settings.viz_style
                ),
                Style::new().fg(Color::Gray),
            ))),
            Row::CoverArt => lines.push(Line::from(Span::styled(
                format!(
                    "    {}  (← → toggles)",
                    if app.settings.show_art { "on" } else { "off" }
                ),
                Style::new().fg(Color::Gray),
            ))),
            Row::Contrast => lines.push(Line::from(Span::styled(
                format!(
                    "    {}  (← → applies the high-contrast palette)",
                    crate::ui::THEME.read().name
                ),
                Style::new().fg(Color::Gray),
            ))),
            Row::ReducedMotion => lines.push(Line::from(Span::styled(
                format!(
                    "    {}  (← → toggles animation)",
                    if app.settings.reduced_motion {
                        "on"
                    } else {
                        "off"
                    }
                ),
                Style::new().fg(Color::Gray),
            ))),
            Row::AsciiArt => lines.push(Line::from(Span::styled(
                format!(
                    "    {}  (← → toggles plain-character art)",
                    if app.settings.ascii_art { "on" } else { "off" }
                ),
                Style::new().fg(Color::Gray),
            ))),
            Row::Gradient => lines.push(Line::from(Span::styled(
                format!(
                    "    {}  (← → blends the spectrum from dark to light)",
                    if app.settings.viz_gradient {
                        "on"
                    } else {
                        "off"
                    }
                ),
                Style::new().fg(Color::Gray),
            ))),
            Row::Presence => lines.push(Line::from(Span::styled(
                format!(
                    "    {}",
                    app.settings
                        .presence_url
                        .as_deref()
                        .unwrap_or("off  (A sets the URL)")
                ),
                Style::new().fg(Color::Gray),
            ))),
            Row::PillCorner => lines.push(Line::from(Span::styled(
                format!("    {}  (← → cycles)", app.settings.pill.corner),
                Style::new().fg(Color::Gray),
            ))),
        }
    }
    let block = Block::new()
        .borders(Borders::NONE)
        .style(Style::new().bg(crate::ui::BG()));
    f.render_widget(Paragraph::new(lines).block(block), rows[3]);
    let more = if start + visible < ROWS.len() {
        "  · more below"
    } else {
        ""
    };
    let note = if rows[4].width >= 60 {
        format!(
            "Every change saves instantly.  {}/{} settings{more}",
            app.settings_sel + 1,
            ROWS.len()
        )
    } else {
        format!("{}/{} settings", app.settings_sel + 1, ROWS.len())
    };
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(note, Style::new().fg(DIM())))),
        rows[4],
    );
    if app.settings_prompt.is_some() {
        draw_prompt(f, app);
    }
    let _ = Clear;
}

fn meter_line(volume: f32) -> Line<'static> {
    let segs = ((volume * 12.0).ceil() as usize).min(12);
    let mut m = String::from("    [");
    for i in 0..12 {
        m.push(if i < segs { '▪' } else { '⋅' });
    }
    m.push(']');
    Line::from(vec![
        Span::styled(m, Style::new().fg(ACCENT())),
        Span::styled(
            format!("  {:>3}%", (volume * 100.0) as u32),
            Style::new().fg(DIM()),
        ),
    ])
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

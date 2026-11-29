//! Splash / home screen (layout A): branding right, info left,
//! menu pills bottom-left, braille waveform progress across the bottom.
use crate::ui::{ACCENT, BG, DIM};

use crate::app::App;
use crate::ui::motif;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

pub fn draw(f: &mut ratatui::Frame, app: &mut App) {
    let area = f.area();
    let rows = Layout::vertical([
        Constraint::Length(4), // top info
        Constraint::Min(8),    // branding
        Constraint::Length(6), // menu + progress
    ])
    .split(area);

    draw_info(f, app, rows[0]);
    draw_branding(f, rows[1]);
    draw_menu_and_progress(f, app, rows[2]);
}

fn draw_info(f: &mut ratatui::Frame, app: &App, area: Rect) {
    let status = app.audio_status.borrow().clone();
    let lib = app.library.read();
    let lines = match &status.now_playing {
        Some(t) => vec![
            Line::from(vec![
                Span::styled("now playing  ", Style::new().fg(DIM())),
                Span::styled(
                    &t.title,
                    Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
                ),
            ]),
            Line::from(vec![
                Span::styled("artist       ", Style::new().fg(DIM())),
                Span::raw(&t.artist),
            ]),
            Line::from(vec![
                Span::styled("type         ", Style::new().fg(DIM())),
                Span::raw("local track"),
            ]),
        ],
        None if !lib.tracks.is_empty() => vec![
            Line::from(""),
            Line::from(Span::styled(
                format!(
                    "{} tracks ready — press ENTER or P to open the player",
                    lib.tracks.len()
                ),
                Style::new().fg(DIM()),
            )),
        ],
        None => vec![
            Line::from(""),
            Line::from(Span::styled(
                "welcome to ting",
                Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                "1. press F and paste a music link, or",
                Style::new().fg(Color::Gray),
            )),
            Line::from(Span::styled(
                "2. press o to point ting at your music folders",
                Style::new().fg(Color::Gray),
            )),
            Line::from(Span::styled(
                "everything else works from there — press ? any time",
                Style::new().fg(DIM()),
            )),
        ],
    };
    drop(lib);
    let lines = if app.scan_warnings.is_empty() {
        lines
    } else {
        let mut l = lines;
        l.push(Line::from(""));
        for w in &app.scan_warnings {
            l.push(Line::from(Span::styled(
                format!(" {w} "),
                Style::new().fg(ACCENT()),
            )));
        }
        l.push(Line::from(Span::styled(
            " · these are gentle nudges, not errors — music that's there still plays",
            Style::new().fg(DIM()),
        )));
        l
    };
    f.render_widget(Paragraph::new(lines).style(Style::new().bg(BG())), area);
}

const DISC: &[&str] = &[
    "        .:/+oosssoo+/:.        ",
    "     :+syyhhhhhhhhhhhhhhys+:     ",
    "   .oyhhhhhhhhhhhhhhhhhhhhyo.   ",
    "  :yhhhho/:.        .:/ohhhhy:  ",
    " syhhh/    .://////:.    /hhhy s",
    "oyhhh:   :syyyyyyyys:   :hhhhyo",
    "yhhh:   .oyhhhhhhhhho.   :hhhh y",
    "hhhh    :hhhhs++shhhh:    hhhh h",
    "yhhh:   .oyhhhhhhhhho.   :hhhh y",
    "oyhhh:   :syyyyyyyys:   :hhhhyo",
    " syhhh/    .://////:.    /hhhy s",
    "  :yhhhho/:.        .:/ohhhhy:  ",
    "   .oyhhhhhhhhhhhhhhhhhhhhyo.   ",
    "     :+syyhhhhhhhhhhhhhhys+:     ",
    "        .:/+oosssoo+/:.        ",
];

/// Clean five-row block font. Each glyph is exactly five cells wide so the
/// joined rows read unambiguously as "ting" at any normal terminal size.
const TITLE: &[&str] = &[
    " ███   ██   ███    ████",
    "  █     █   ████  ██   ",
    "  █     █   ██ ██  ██ ██",
    "  █     █   ██ ██  ██ ██",
    "  █    ███   ██ ██   ████",
];

pub fn wordmark_rows() -> &'static [&'static str] {
    TITLE
}

fn draw_branding(f: &mut ratatui::Frame, area: Rect) {
    let half =
        Layout::horizontal([Constraint::Percentage(45), Constraint::Percentage(55)]).split(area);
    let right = half[1];
    if right.height < 4 || right.width < 8 {
        return;
    }

    // Small terminals drop the disc art entirely so the wordmark stays legible.
    let roomy = right.width >= 40 && right.height >= 12;
    let disc_rows = if roomy {
        (right.height.saturating_sub(TITLE.len() as u16 + 2)).min(DISC.len() as u16)
    } else {
        0
    };
    if disc_rows > 0 {
        let disc_block = Rect {
            x: right.x,
            y: right.y,
            width: right.width.min(60),
            height: disc_rows,
        };
        // When the terminal is short, sample the full disc evenly instead
        // of showing only its top half.
        let disc_text = (0..disc_rows)
            .map(|row| {
                let idx =
                    (row as usize * DISC.len() / disc_rows.max(1) as usize).min(DISC.len() - 1);
                Line::from(Span::styled(DISC[idx], Style::new().fg(DIM())))
            })
            .collect::<Vec<_>>();
        f.render_widget(
            Paragraph::new(disc_text)
                .alignment(ratatui::layout::Alignment::Center)
                .style(Style::new().bg(BG())),
            disc_block,
        );
    }

    // One blank row always separates the disc from the block letters.
    let title_y = right.y + disc_rows + if disc_rows > 0 { 1 } else { 0 };
    let title_rows = TITLE.len() as u16;
    if title_y + title_rows > right.bottom() {
        // Very short screens: keep at least the plain word.
        let plain = Rect {
            x: right.x,
            y: right.y,
            width: right.width,
            height: 1,
        };
        f.render_widget(
            Paragraph::new("ting")
                .style(Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD))
                .alignment(ratatui::layout::Alignment::Center),
            plain,
        );
        return;
    }
    let title_area = Rect {
        x: right.x,
        y: title_y,
        width: right.width,
        height: title_rows,
    };
    let title: Vec<Line> = TITLE
        .iter()
        .map(|l| Line::from(Span::styled(*l, Style::new().fg(ACCENT()))))
        .collect();
    f.render_widget(
        Paragraph::new(title)
            .alignment(ratatui::layout::Alignment::Center)
            .style(Style::new().bg(BG())),
        title_area,
    );

    let catch_y = title_y + title_rows;
    if catch_y < right.bottom() {
        let catch_area = Rect {
            x: right.x,
            y: catch_y,
            width: right.width,
            height: 1,
        };
        f.render_widget(
            Paragraph::new("Some \"ting\" to listen to music.".to_string())
                .style(Style::new().fg(DIM()).add_modifier(Modifier::ITALIC))
                .alignment(ratatui::layout::Alignment::Center),
            catch_area,
        );
    }
}

fn draw_menu_and_progress(f: &mut ratatui::Frame, app: &mut App, area: Rect) {
    let split = Layout::vertical([Constraint::Length(2), Constraint::Length(4)])
        .flex(ratatui::layout::Flex::Start)
        .split(area);
    f.render_widget(crate::ui::motif::pills(app.pill_index), split[0]);
    draw_progress(f, app, split[1]);
}

fn draw_progress(f: &mut ratatui::Frame, app: &App, area: Rect) {
    let status = app.audio_status.borrow().clone();
    let width = area.width as usize;
    if width < 10 {
        return;
    }
    let pct = if status.total_secs > 0.0 {
        (status.elapsed_secs / status.total_secs).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let line = crate::ui::motif::wave(
        pct,
        status.playing,
        width,
        status.total_secs,
        status.elapsed_secs,
    );
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(line, Style::new().fg(ACCENT())))),
        area,
    );
}

pub fn draw_visualizers(f: &mut ratatui::Frame, app: &mut App) {
    let area = f.area();
    let rows = Layout::vertical([
        Constraint::Length(2),
        Constraint::Length(2),
        Constraint::Min(10),
        Constraint::Length(4),
        Constraint::Length(4),
    ])
    .split(area);

    motif::header(f, rows[0], app.pill_index, "VISUALIZERS");
    motif::header_right(f, rows[0], "SPACE play/pause · q back");
    f.render_widget(motif::pills(app.pill_index), rows[1]);

    let status = app.audio_status.borrow().clone();
    let bar_chars = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let mut lines = Vec::new();
    for band in 0..8usize {
        let mut glyphs = String::new();
        for b in status.spectrum.iter().skip(band).step_by(8) {
            let lvl = (*b * 7.0).round() as usize;
            glyphs.push(bar_chars[lvl.min(7)]);
            glyphs.push(' ');
        }
        lines.push(Line::from(vec![
            Span::styled(format!(" {:>2} ", band + 1), Style::new().fg(DIM())),
            Span::styled(glyphs, Style::new().fg(ACCENT())),
        ]));
    }
    let rule = motif::dotted_rule(rows[2].width as usize, "SPECTRUM");
    lines.insert(0, rule);
    f.render_widget(Paragraph::new(lines), rows[2]);

    let pct = if status.total_secs > 0.0 {
        (status.elapsed_secs / status.total_secs).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let wave = motif::wave(
        pct,
        status.playing,
        rows[3].width as usize,
        status.total_secs,
        status.elapsed_secs,
    );
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(wave, Style::new().fg(ACCENT())))),
        rows[3],
    );
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "Press F to fetch a link, or open PLAYER to browse your library.",
            Style::new().fg(DIM()),
        ))),
        rows[4],
    );
}

/// Generic source tabs shown in the Streaming view.
pub const STREAM_SOURCES: &[&str] = &[
    "Video",
    "Audio",
    "Shared links",
    "Cloud tracks",
    "Artist pages",
    "Mixes",
    "Podcasts",
    "Direct files",
    "Any link",
];

pub fn draw_streaming(f: &mut ratatui::Frame, app: &mut App) {
    let area = f.area();
    let rows = Layout::vertical([
        Constraint::Length(2), // header
        Constraint::Length(2), // pill row
        Constraint::Length(2), // source chips
        Constraint::Length(4), // fetch callout
        Constraint::Min(8),    // log
        Constraint::Length(4), // wave
        Constraint::Length(4), // hints
    ])
    .split(area);

    motif::header(f, rows[0], app.pill_index, "STREAMING");
    motif::header_right(f, rows[0], "←→ source · F new link · ENTER fetch · q back");
    f.render_widget(motif::pills(app.pill_index), rows[1]);

    // Source chips: generic descriptions of what the fetch engine accepts.
    let sources = crate::ui::splash::STREAM_SOURCES;
    let mut chips = vec![Span::styled("  sources: ", Style::new().fg(DIM()))];
    app.stream_source = app.stream_source.min(sources.len() - 1);
    for (i, s) in sources.iter().enumerate() {
        if i > 0 {
            chips.push(Span::styled(" · ", Style::new().fg(DIM())));
        }
        let style = if i == app.stream_source {
            Style::new()
                .fg(Color::Black)
                .bg(ACCENT())
                .add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(ACCENT())
        };
        chips.push(Span::styled(*s, style));
    }
    f.render_widget(Paragraph::new(Line::from(chips)), rows[2]);

    let lines = vec![
        Line::from(Span::styled(
            "Fetch music from a link",
            Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            "Press F, paste a URL, then press ENTER. Music arrives in your library and plays.",
            Style::new().fg(DIM()),
        )),
    ];
    f.render_widget(Paragraph::new(lines), rows[3]);
    f.render_widget(
        motif::dotted_rule(rows[4].width as usize, "RECENT FETCHES"),
        rows[4],
    );

    let mut log_lines = Vec::new();
    for ev in app
        .fetch_log
        .iter()
        .rev()
        .take(rows[4].height.saturating_sub(2) as usize)
    {
        let label = match ev {
            crate::fetch::FetchEvent::Started { url } => format!("… {url}"),
            crate::fetch::FetchEvent::Progress { pct } => format!("↓ {pct:.0}%"),
            crate::fetch::FetchEvent::Done { title, .. } => format!("✓ {title}"),
            crate::fetch::FetchEvent::Failed { url, .. } => format!("! {url} (failed)"),
        };
        log_lines.push(Line::from(Span::styled(label, Style::new().fg(DIM()))));
    }
    if log_lines.is_empty() {
        log_lines.push(Line::from(Span::styled(
            "  Nothing fetched yet. Your download history will appear here.",
            Style::new().fg(DIM()),
        )));
    }
    f.render_widget(Paragraph::new(log_lines), rows[4]);

    let status = app.audio_status.borrow().clone();
    let pct = if status.total_secs > 0.0 {
        (status.elapsed_secs / status.total_secs).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let wave = motif::wave(
        pct,
        status.playing,
        rows[5].width as usize,
        status.total_secs,
        status.elapsed_secs,
    );
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(wave, Style::new().fg(ACCENT())))),
        rows[5],
    );
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "F fetch a link  ·  v visualizers  ·  q quit",
            Style::new().fg(DIM()),
        ))),
        rows[6],
    );
}

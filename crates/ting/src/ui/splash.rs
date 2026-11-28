//! Splash / home screen (layout A): branding right, info left,
//! menu pills bottom-left, braille waveform progress across the bottom.

use crate::app::App;
use crate::ui::{ACCENT, BG, DIM};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ting_core::format_mmss;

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
                Span::styled("now playing  ", Style::new().fg(DIM)),
                Span::styled(
                    &t.title,
                    Style::new().fg(ACCENT).add_modifier(Modifier::BOLD),
                ),
            ]),
            Line::from(vec![
                Span::styled("artist       ", Style::new().fg(DIM)),
                Span::raw(&t.artist),
            ]),
            Line::from(vec![
                Span::styled("type         ", Style::new().fg(DIM)),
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
                Style::new().fg(DIM),
            )),
        ],
        None => vec![
            Line::from(""),
            Line::from(Span::styled(
                "No music yet — press F to fetch a link, or drop files into your Music folder",
                Style::new().fg(DIM),
            )),
        ],
    };
    drop(lib);
    f.render_widget(Paragraph::new(lines).style(Style::new().bg(BG)), area);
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

const TITLE: &[&str] = &[
    "▄▄▄  ▄    ▄  ▄▄▄▄  ▄▄▄▄▄▄",
    "█   █▄  ▄█ █▄▄▄  █ ▄▄▄█",
    "███  █ ▄ █ █   ▀  █▄▄▄▀",
    "█   █   ▄█ █      █ ▄▄▄",
    "█   █  ▄ █ █  ▄   █ ▄▄█",
];

fn draw_branding(f: &mut ratatui::Frame, area: Rect) {
    // Right half: disc + block title + catchline.
    let half =
        Layout::horizontal([Constraint::Percentage(45), Constraint::Percentage(55)]).split(area);
    let disc_block = Rect {
        x: half[1].x,
        y: half[1].y,
        width: half[1].width.min(60),
        height: DISC.len() as u16,
    };
    let disc_text = DISC
        .iter()
        .map(|l| Line::from(Span::styled(*l, Style::new().fg(ACCENT))))
        .collect::<Vec<_>>();
    f.render_widget(Paragraph::new(disc_text), disc_block);

    // Block letters centered over remaining right width.
    let title_y = disc_block.y + disc_block.height + 1;
    let title_area = Rect {
        x: half[1].x,
        y: title_y,
        width: half[1].width,
        height: TITLE.len() as u16 + 1,
    };
    let title: Vec<Line> = TITLE.iter().map(|l| Line::from(*l)).collect();
    let title_par = Paragraph::new(title).alignment(ratatui::layout::Alignment::Center);
    f.render_widget(title_par, title_area);

    let catch_y = (title_y + TITLE.len() as u16 + 1).min(area.bottom().saturating_sub(2));
    let catch_area = Rect {
        x: half[1].x,
        y: catch_y,
        width: half[1].width,
        height: 1,
    };
    f.render_widget(
        Paragraph::new(format!("Some \"ting\" to listen to music."))
            .style(Style::new().fg(DIM).add_modifier(Modifier::ITALIC))
            .alignment(ratatui::layout::Alignment::Center),
        catch_area,
    );
}

fn draw_menu_and_progress(f: &mut ratatui::Frame, app: &App, area: Rect) {
    let split = Layout::vertical([Constraint::Length(2), Constraint::Length(4)])
        .flex(ratatui::layout::Flex::Start)
        .split(area);
    let pills_line = build_pills(app);
    f.render_widget(Paragraph::new(pills_line), split[0]);
    draw_progress(f, app, split[1]);
}

fn build_pills(app: &App) -> Line<'static> {
    let focus_on = Style::new()
        .fg(ratatui::style::Color::Black)
        .bg(ACCENT)
        .add_modifier(Modifier::BOLD);
    let focus_off = Style::new().fg(ACCENT);
    let mut spans = vec![Span::styled(" [PLAYER] ", focus_on), Span::raw("  ")];
    spans.push(Span::styled("[VISUALIZERS] ", focus_off));
    spans.push(Span::raw(" "));
    spans.push(Span::styled("[STREAMING] ", focus_off));
    Line::from(spans)
}

const BRAILLE: &[char] = &[
    '⣿', '⣾', '⣷', '⣶', '⣴', '⣦', '⣤', '⠿', '⠾', '⠷', '⠶', '⠴', '⠲', '⠰', '⠠', '⠐', '⠄', '⠂', '⠁',
    ' ',
];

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
    let filled = ((width as f64) * pct).floor() as usize;
    let mut dots = String::with_capacity(width * 4);
    for i in 0..width {
        if i < filled {
            dots.push(if status.playing { '⣿' } else { '⠶' });
        } else if pct > 0.0 && i == filled {
            dots.push('⠿');
        } else {
            dots.push('⠄');
        }
    }
    let elapsed = format_mmss(status.elapsed_secs);
    let total = format_mmss(status.total_secs);
    let label = if status.now_playing.is_some() {
        format!(" {elapsed} {dots} {total} ")
    } else {
        format!(" --:-- {dots} --:-- ")
    };
    let line = Line::from(vec![Span::styled(label, Style::new().fg(ACCENT))]);
    f.render_widget(Paragraph::new(line), area);
    let _ = BRAILLE;
}

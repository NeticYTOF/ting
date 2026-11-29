//! The full-screen Now Playing visualizer: wordmark top-left, tabs top-right,
//! a dim sidebar of grouped lists on the left, and (centered in the rest)
//! cover art, title/artist/album, a big filled spectrum filling the lower
//! half, a small volume wedge with its percent, then progress and hints.
//! Sidebar hides under ~90 columns; everything scales to the terminal.

use crate::app::App;
use crate::ui::art;
use crate::ui::{ACCENT, BG, DIM};
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ting_core::{format_mmss, Track};

pub fn draw(f: &mut ratatui::Frame, app: &mut App) {
    let area = f.area();
    let show_sidebar = area.width >= 90;
    // Row 0 is chrome (wordmark + tabs); content lives below it.
    let content = Rect::new(
        area.x,
        area.y + 1,
        area.width,
        area.height.saturating_sub(1),
    );
    let cols = Layout::horizontal(if show_sidebar {
        [Constraint::Percentage(30), Constraint::Percentage(70)]
    } else {
        [Constraint::Percentage(0), Constraint::Percentage(100)]
    })
    .split(content);

    draw_top_row(f, app, area);
    if show_sidebar {
        draw_sidebar(f, app, cols[0]);
    }
    let right = if show_sidebar { cols[1] } else { content };
    draw_center_column(f, app, right);
    draw_footer(f, app, area);
}

fn draw_top_row(f: &mut ratatui::Frame, app: &App, area: Rect) {
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "t i n g",
            Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
        )))
        .style(Style::new().bg(BG())),
        Rect::new(area.x, area.y, 12.min(area.width), 1),
    );
    let (np, ly, qu) = ("Now Playing", "Lyrics", "Queue");
    let hi = Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD);
    let lo = Style::new().fg(DIM());
    let tabs_text = match app.visualizer_tab {
        0 => Line::from(vec![
            Span::styled(np, hi),
            Span::styled(" · ", lo),
            Span::styled(ly, lo),
            Span::styled(" · ", lo),
            Span::styled(qu, lo),
        ]),
        1 => Line::from(vec![
            Span::styled(np, lo),
            Span::styled(" · ", lo),
            Span::styled(ly, hi),
            Span::styled(" · ", lo),
            Span::styled(qu, lo),
        ]),
        _ => Line::from(vec![
            Span::styled(np, lo),
            Span::styled(" · ", lo),
            Span::styled(ly, lo),
            Span::styled(" · ", lo),
            Span::styled(qu, hi),
        ]),
    };
    let tab_w = (tabs_text.width() as u16 + 1).min(area.width.saturating_sub(12));
    f.render_widget(
        Paragraph::new(tabs_text)
            .alignment(Alignment::Right)
            .style(Style::new().bg(BG())),
        Rect::new(area.right().saturating_sub(tab_w), area.y, tab_w, 1),
    );
}

fn draw_sidebar(f: &mut ratatui::Frame, app: &mut App, area: Rect) {
    let block = Block::new()
        .borders(Borders::ALL)
        .border_style(Style::new().fg(Color::Rgb(40, 44, 60)));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let w = inner.width as usize;
    let title_w = ((w.saturating_sub(4)) * 3 / 5).clamp(8, 30);
    let sub_w = w.saturating_sub(title_w + 2).clamp(4, 30);

    let groups: [(&str, Vec<Track>); 3] = [
        ("Recently Played", app.recent.clone()),
        ("Your Top Tracks", app.recent.clone()),
        ("Your Top Artists", app.recent.clone()),
    ];
    let mut artists_seen: Vec<String> = Vec::new();
    let mut lines: Vec<Line> = Vec::new();
    lines.push(Line::from(Span::styled(
        "Library ‹ playlist › radio",
        Style::new().fg(DIM()),
    )));
    lines.push(Line::from(""));
    for (gi, (label, tracks)) in groups.iter().enumerate() {
        lines.push(Line::from(Span::styled(
            format!("  {label}"),
            Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
        )));
        let mut shown = 0;
        for t in tracks.iter() {
            if gi == 2 {
                let a = t.artist.trim();
                if a.is_empty() || artists_seen.iter().any(|x| x == a) {
                    continue;
                }
                artists_seen.push(a.to_string());
            }
            let is_sel = app.viz_sidebar_sel == lines.len() as i16;
            let style = if is_sel {
                Style::new()
                    .fg(Color::Black)
                    .bg(ACCENT())
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::new().fg(Color::White)
            };
            let bar = if is_sel { "▎" } else { " " };
            lines.push(Line::from(vec![
                Span::styled(format!("{bar} "), Style::new().fg(ACCENT())),
                Span::styled(clip(&t.title, title_w), style),
                Span::styled(
                    format!(" {}", clip(&t.artist, sub_w)),
                    Style::new().fg(DIM()),
                ),
            ]));
            shown += 1;
            if shown >= 6 {
                break;
            }
        }
        if gi < 2 {
            lines.push(Line::from(""));
        }
    }
    f.render_widget(Paragraph::new(lines).style(Style::new().bg(BG())), inner);
}

fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let t: String = s.chars().take(max.saturating_sub(1)).collect();
    format!("{t}…")
}

fn draw_center_column(f: &mut ratatui::Frame, app: &mut App, area: Rect) {
    let head_h = (area.height * 2 / 5).max(6);
    let spec_h = area.height.saturating_sub(head_h).saturating_sub(4).max(3);
    let rows = Layout::vertical([
        Constraint::Length(head_h),
        Constraint::Length(spec_h),
        Constraint::Length(4),
    ])
    .split(area);
    draw_art_and_labels(f, app, rows[0]);
    draw_big_spectrum(f, app, rows[1]);
    draw_volume_wedge(f, app, rows[2]);
}

fn draw_art_and_labels(f: &mut ratatui::Frame, app: &mut App, area: Rect) {
    let art_cols = 12u16;
    let art_rows = 6u16;
    let labels_h = 3;
    let total_h = art_rows + 1 + labels_h;
    let top = area.height.saturating_sub(total_h) / 2;

    let status = app.audio_status.borrow().clone();
    let lines = app.art_state.lines.read().clone();
    let x = area.x + (area.width.saturating_sub(art_cols)) / 2;
    let art_rect = Rect::new(x, area.y + top, art_cols, art_rows);
    if !lines.is_empty() {
        let art: Vec<Line> = lines
            .iter()
            .take(art_rows as usize)
            .map(|l| art::ansi_line(l))
            .collect();
        f.render_widget(Paragraph::new(art).style(Style::new().bg(BG())), art_rect);
    } else {
        let glyph: Vec<Line> = (0..art_rows)
            .map(|i| {
                Line::from(Span::styled(
                    if i == 0 || i == art_rows - 1 {
                        "▓▓▓▓▓▓▓▓▓▓▓▓"
                    } else {
                        "▓░░░░░░░░░░▓"
                    },
                    Style::new().fg(DIM()),
                ))
            })
            .collect();
        f.render_widget(Paragraph::new(glyph).style(Style::new().bg(BG())), art_rect);
    }

    let label_y = area.y + top + art_rows + 1;
    let label_area = Rect::new(area.x, label_y, area.width, labels_h);
    if let Some(t) = &status.now_playing {
        let l = vec![
            Line::from(Span::styled(
                clip(&t.title, area.width as usize),
                Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                clip(&t.artist, area.width as usize),
                Style::new().fg(ACCENT()),
            )),
            Line::from(Span::styled(
                clip(&t.album, area.width as usize),
                Style::new().fg(DIM()),
            )),
        ];
        f.render_widget(
            Paragraph::new(l)
                .alignment(Alignment::Center)
                .style(Style::new().bg(BG())),
            label_area,
        );
    } else {
        // Warm first-run note instead of a silent empty panel.
        let l = vec![
            Line::from(Span::styled(
                "nothing playing yet — that's okay",
                Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                "pick a track with Enter, or press / to find one",
                Style::new().fg(DIM()),
            )),
        ];
        f.render_widget(
            Paragraph::new(l)
                .alignment(Alignment::Center)
                .style(Style::new().bg(BG())),
            label_area,
        );
    }
}

fn draw_big_spectrum(f: &mut ratatui::Frame, app: &mut App, area: Rect) {
    app.viz_rect = Some(area);
    let status = app.audio_status.borrow().clone();
    let n_bars = area.width as usize;
    let rows_out = area.height as usize;
    // Shape: tall bass on the far left, quick falloff to a low plateau.
    let shaped = |b: usize| -> f32 {
        let x = b as f32 / n_bars.max(1) as f32;
        if x < 0.08 {
            0.6
        } else if x < 0.2 {
            0.6 - (x - 0.08) / 0.12 * 0.45
        } else {
            0.15 + x * 0.05
        }
    };
    let living = status.now_playing.is_some() && status.playing;
    if app.viz_rows.len() != rows_out {
        app.viz_rows = (0..rows_out)
            .map(|_| String::with_capacity(n_bars))
            .collect();
    }
    for row in &mut app.viz_rows {
        row.clear();
    }
    let style = app.settings.viz_style.as_str();
    if style == "filled" {
        draw_fret_bars(f, area, app, &status);
        return;
    }
    let fresh = app.viz_levels.len() != n_bars;
    if fresh {
        app.viz_levels.resize(n_bars, 0.0);
        app.viz_peaks.resize(n_bars, 0.0);
    }
    for b in 0..n_bars {
        let target = shaped(b);
        let live_lvl = if living { status.spectrum[b % 32] } else { 0.0 };
        let wanted = (target * 0.7 + live_lvl * 0.7).clamp(0.0, 1.0);
        // Fast rise, slow fall: a hit jumps up, then gravity eases it down.
        let prev = app.viz_levels[b];
        let lvl = if fresh || app.settings.reduced_motion {
            wanted
        } else if wanted > prev {
            prev + (wanted - prev) * 0.55
        } else {
            prev + (wanted - prev) * 0.12
        };
        app.viz_levels[b] = lvl;
        let peak_prev = app.viz_peaks[b];
        let peak = if lvl >= peak_prev || app.settings.reduced_motion {
            lvl
        } else {
            (peak_prev - 0.035).max(lvl)
        };
        app.viz_peaks[b] = peak;
        let col_h = (lvl * rows_out as f32).round() as usize;
        let peak_h = (peak * rows_out as f32).round() as usize;
        for (row_idx, row_line) in app.viz_rows.iter_mut().enumerate() {
            let from_top = rows_out - 1 - row_idx;
            let ch = match style {
                "bars" => {
                    let blocks = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
                    if row_idx == rows_out - 1 {
                        blocks[(lvl * 8.0).round() as usize % blocks.len()]
                    } else {
                        ' '
                    }
                }
                "mirrored" => {
                    let mid = rows_out / 2;
                    let half = (col_h / 2).min(mid);
                    if row_idx >= mid.saturating_sub(half) && row_idx < mid + half {
                        if row_idx == mid.saturating_sub(half) || row_idx == mid + half - 1 {
                            '▀'
                        } else {
                            '█'
                        }
                    } else {
                        ' '
                    }
                }
                "wave" => {
                    let center = rows_out / 2;
                    let phase = b as f32 * 0.22
                        + if app.settings.reduced_motion {
                            0.0
                        } else {
                            std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map(|d| d.as_secs_f32() * 1.4)
                                .unwrap_or(0.0)
                        };
                    let y = (center as f32 + phase.sin() * (lvl * center as f32)) as usize;
                    if row_idx == y.min(rows_out.saturating_sub(1)) {
                        '▀'
                    } else {
                        ' '
                    }
                }
                _ => {
                    let cap = peak_h > col_h && from_top == peak_h.saturating_sub(1);
                    if cap {
                        '▔'
                    } else if from_top < col_h {
                        if from_top == col_h.saturating_sub(1) && col_h > 0 {
                            '▀'
                        } else {
                            '█'
                        }
                    } else {
                        ' '
                    }
                }
            };
            row_line.push(ch);
        }
    }
    let lines: Vec<Line> = app
        .viz_rows
        .iter()
        .enumerate()
        .map(|(row_i, s)| {
            let color = |bright: bool| {
                if false {
                    if bright {
                        crate::ui::ACCENT_BRIGHT()
                    } else {
                        crate::ui::ACCENT_DEEP()
                    }
                } else {
                    let frac = row_i as f32 / rows_out.max(1) as f32;
                    if bright {
                        mix_rgb(
                            ratatui::style::Color::Rgb(138, 212, 255),
                            ratatui::style::Color::Rgb(183, 156, 255),
                            frac,
                        )
                    } else {
                        mix_rgb(
                            ratatui::style::Color::Rgb(138, 212, 255),
                            ratatui::style::Color::Rgb(152, 156, 255),
                            frac,
                        )
                    }
                }
            };
            let mut spans = Vec::new();
            let mut run = String::new();
            let mut run_bright = matches!(s.chars().next(), Some('▀' | '▔'));
            for ch in s.chars() {
                let bright = matches!(ch, '▀' | '▔');
                if bright != run_bright && !run.is_empty() {
                    spans.push(Span::styled(
                        std::mem::take(&mut run),
                        Style::new().fg(color(run_bright)),
                    ));
                    run_bright = bright;
                }
                run.push(ch);
            }
            if !run.is_empty() {
                spans.push(Span::styled(run, Style::new().fg(color(run_bright))));
            }
            Line::from(spans)
        })
        .collect();
    f.render_widget(Paragraph::new(lines).style(Style::new().bg(BG())), area);
}

/// Two-cell "fret" bars: a solid shaft with a lighter right edge, a
/// 1-column gutter, smooth eighth-block tops, and slow-falling peaks.
fn draw_fret_bars(
    f: &mut ratatui::Frame,
    area: Rect,
    app: &mut App,
    status: &crate::audio::AudioStatus,
) {
    const SHAFT: usize = 2;
    const GUTTER: usize = 1;
    let rows = area.height as usize;
    let cols = area.width as usize;
    let stride = SHAFT + GUTTER;
    let n_bars = cols / stride;
    if n_bars == 0 || rows < 2 {
        return;
    }
    if app.viz_levels.len() != n_bars {
        app.viz_levels.clear();
        app.viz_levels.resize(n_bars, 0.0);
        app.viz_peaks.clear();
        app.viz_peaks.resize(n_bars, 0.0);
    }
    let t = if status.playing {
        status.elapsed_secs as f32
    } else {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f32())
            .unwrap_or(0.0)
    };
    let living = status.now_playing.is_some();
    for b in 0..n_bars {
        let want = if living {
            let idx = b * 32 / n_bars.max(1);
            let raw = status.spectrum[idx.min(31)] * 0.5;
            let x = b as f32 / n_bars as f32;
            let shaped = if x < 0.08 {
                0.72
            } else if x < 0.24 {
                0.72 - (x - 0.08) / 0.16 * 0.34
            } else {
                0.30 + 0.12 * (1.0 - x)
            };
            let sway = if app.settings.reduced_motion {
                0.0
            } else {
                0.10 * (t * 0.9 + b as f32 * 0.31).sin() + 0.04 * (t * 0.42 + b as f32 * 0.11).cos()
            };
            (shaped * 0.65 + raw + sway + 0.04).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let prev = app.viz_levels[b];
        let lvl = if app.settings.reduced_motion {
            want
        } else if want > prev {
            prev + (want - prev) * 0.45
        } else {
            prev - (prev - want) * 0.18
        };
        app.viz_levels[b] = if living { lvl.max(0.06) } else { lvl };
        let lvl = app.viz_levels[b];
        let peak_prev = app.viz_peaks[b];
        let peak_target = (lvl + 0.05).min(1.0);
        app.viz_peaks[b] = if peak_target >= peak_prev {
            peak_target
        } else {
            (peak_prev - 0.012).max(peak_target)
        };
    }
    let blocks = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let mut lines: Vec<Line> = Vec::with_capacity(rows);
    for r in 0..rows {
        let from_top = rows - 1 - r;
        let row_t = if rows > 1 {
            r as f32 / (rows - 1) as f32
        } else {
            0.0
        };
        let shaft_color = if app.settings.viz_gradient {
            mix_rgb(
                ratatui::style::Color::Rgb(86, 196, 255),
                ratatui::style::Color::Rgb(198, 104, 255),
                row_t,
            )
        } else {
            ACCENT()
        };
        let edge_color = if app.settings.viz_gradient {
            mix_rgb(
                ratatui::style::Color::Rgb(190, 240, 255),
                ratatui::style::Color::Rgb(236, 174, 255),
                row_t,
            )
        } else {
            shaft_color
        };
        let peak_color = ratatui::style::Color::Rgb(235, 248, 255);
        let mut spans: Vec<Span> = Vec::with_capacity(n_bars * 2);
        for b in 0..n_bars {
            let lvl = app.viz_levels[b];
            let peak = app.viz_peaks[b];
            let scale = (rows - 1) as f32;
            let col_h = lvl * scale;
            let peak_h = peak * scale;
            let full = (from_top as f32) + 1.0 <= col_h;
            let partial = (col_h - (from_top as f32)).clamp(0.0, 1.0);
            let is_top = (from_top as f32) < col_h && !full;
            let peak_row = peak_h > col_h + 0.4 && from_top == (peak_h.ceil() as usize);
            let glyph = if full {
                '█'
            } else if is_top {
                let idx = (partial * 8.0).round() as usize;
                blocks[idx.min(8)]
            } else if peak_row {
                '▔'
            } else {
                ' '
            };
            let shaft_fg = if peak_row { peak_color } else { shaft_color };
            let edge_fg = if peak_row { peak_color } else { edge_color };
            spans.push(Span::styled(
                glyph.to_string(),
                Style::new().fg(shaft_fg).bg(BG()),
            ));
            spans.push(Span::styled(
                glyph.to_string(),
                Style::new().fg(edge_fg).bg(BG()),
            ));
            spans.push(Span::styled(
                " ".to_string(),
                Style::new().fg(edge_color).bg(BG()),
            ));
        }
        lines.push(Line::from(spans));
    }
    f.render_widget(Paragraph::new(lines).style(Style::new().bg(BG())), area);
}

fn mix_rgb(a: ratatui::style::Color, b: ratatui::style::Color, t: f32) -> ratatui::style::Color {
    let t = t.clamp(0.0, 1.0);
    if let (ratatui::style::Color::Rgb(r1, g1, b1), ratatui::style::Color::Rgb(r2, g2, b2)) = (a, b)
    {
        let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
        ratatui::style::Color::Rgb(mix(r1, r2), mix(g1, g2), mix(b1, b2))
    } else {
        a
    }
}

fn draw_volume_wedge(f: &mut ratatui::Frame, app: &App, area: Rect) {
    let status = app.audio_status.borrow().clone();
    let v = status.volume;
    let pct = (v * 100.0).round() as u16;
    let blocks = (v * 6.0).round() as usize;
    let wedge: String = (0..6)
        .map(|i| if (6 - 1 - i) < blocks { "▮" } else { "▯" })
        .collect();
    let x = area.right().saturating_sub(14);
    let lines = vec![
        Line::from(Span::styled(
            format!("  {wedge}"),
            Style::new().fg(ACCENT()),
        )),
        Line::from(Span::styled(format!("  {pct}%"), Style::new().fg(DIM()))),
    ];
    f.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Right)
            .style(Style::new().bg(BG())),
        Rect::new(x, area.y, 14.min(area.width), 2),
    );
}

fn draw_footer(f: &mut ratatui::Frame, app: &App, area: Rect) {
    let status = app.audio_status.borrow().clone();
    let progress_y = area.y + area.height.saturating_sub(2);
    bar(f, &status, progress_y);
    let hints = [
        ("space", "play"),
        ("n/b", "skip"),
        ("←→", "seek"),
        ("/", "search"),
        ("?", "help"),
        ("q", "quit"),
        ("s", "shuffle"),
        ("+/-", "vol"),
        ("tab", "view"),
    ];
    let mut spans = Vec::new();
    let mut used = 0usize;
    for (i, (k, l)) in hints.iter().enumerate() {
        let span_len = if i > 0 { 3 } else { 0 } + k.chars().count() + 1 + l.chars().count();
        if used + span_len > area.width as usize {
            break;
        }
        used += span_len;
        if i > 0 {
            spans.push(Span::raw("   "));
        }
        spans.push(Span::styled(
            *k,
            Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(format!(" {l}"), Style::new().fg(DIM())));
    }
    f.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::new().bg(BG())),
        Rect::new(
            area.x,
            area.y + area.height.saturating_sub(1),
            area.width,
            1,
        ),
    );
}

fn bar(f: &mut ratatui::Frame, status: &crate::audio::AudioStatus, y: u16) {
    let wide = f.area();
    let w = wide.width as usize;
    let pct = if status.total_secs > 0.0 {
        (status.elapsed_secs / status.total_secs).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let dots_n = w.saturating_sub(22).max(4);
    let filled = (pct * dots_n as f64).round() as usize;
    let mut dots = String::new();
    for i in 0..dots_n {
        if i < filled {
            dots.push('━');
        } else if i == filled && pct > 0.0 {
            dots.push('╸');
        } else {
            dots.push('─');
        }
    }
    let e = format_mmss(status.elapsed_secs);
    let (t, remaining) = if status.total_secs > 0.0 {
        (
            format_mmss(status.total_secs),
            format!("-{}", format_mmss(status.total_secs - status.elapsed_secs)),
        )
    } else {
        ("--:--".to_string(), String::new())
    };
    let line = Line::from(vec![
        Span::styled(format!(" {e} "), Style::new().fg(DIM())),
        Span::styled(dots, Style::new().fg(ACCENT())),
        Span::styled(format!(" {remaining} "), Style::new().fg(DIM())),
        Span::styled(format!(" {t} "), Style::new().fg(DIM())),
    ]);
    f.render_widget(
        Paragraph::new(line).style(Style::new().bg(BG())),
        Rect::new(wide.x, y, wide.width, 1),
    );
}

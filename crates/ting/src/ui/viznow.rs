//! The full-screen Now Playing visualizer: wordmark top-left, tabs top-right,
//! centered cover art with title/artist/album hunkering just above a big
//! filled spectrum, a small volume wedge with its percent, then progress
//! and hints — one margin on every edge, the whole frame its canvas.

use crate::app::App;
use crate::ui::art;
use crate::ui::{ACCENT, BG, DIM};
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

pub fn draw(f: &mut ratatui::Frame, app: &mut App) {
    let area = f.area();
    // True full screen (defect 2): no library sidebar at any width —
    // the showcase owns the whole frame.
    let content = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(1),
    );

    draw_top_row(f, app, area);
    draw_center_column(f, app, content);
    draw_footer(f, app, area);
}

fn draw_top_row(f: &mut ratatui::Frame, app: &App, area: Rect) {
    // One margin for the whole screen (defect 4): the margin is two —
    // logo, seek row and hint row all open there, and the pills close
    // two columns before the frame's edge (defect 5).
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "t i n g",
            Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
        )))
        .style(Style::new().bg(BG())),
        Rect::new(area.x + 2, area.y, 12.min(area.width.saturating_sub(4)), 1),
    );
    // Bracketed pills, same idiom as the player body and splash menu:
    // only the colours change between tabs, never the row's width.
    let titles = ["Now Playing", "Lyrics", "Queue"];
    let mut tabs = Vec::new();
    for (i, title) in titles.iter().enumerate() {
        if i > 0 {
            tabs.push(Span::raw("  "));
        }
        if i == app.visualizer_tab {
            tabs.push(Span::styled(
                format!("[{title}]"),
                Style::new()
                    .fg(ratatui::style::Color::Black)
                    .bg(ACCENT())
                    .add_modifier(Modifier::BOLD),
            ));
        } else {
            // Scaffolding ink for the brackets (F3): same width and
            // shape as the active chip, half the presence.
            let faint = Style::new().fg(crate::ui::DIM_FAINT());
            tabs.push(Span::styled("[", faint));
            tabs.push(Span::styled(*title, Style::new().fg(DIM())));
            tabs.push(Span::styled("]", faint));
        }
    }
    let tabs_text = Line::from(tabs);
    let tab_w = (tabs_text.width() as u16 + 3).min(area.width.saturating_sub(14));
    f.render_widget(
        Paragraph::new(tabs_text)
            .alignment(Alignment::Right)
            .style(Style::new().bg(BG())),
        Rect::new(area.right().saturating_sub(tab_w + 2), area.y, tab_w, 1),
    );
}

fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let t: String = s
        .chars()
        .take(max.saturating_sub(1))
        .collect::<String>()
        .trim_end()
        .to_string();
    format!("{t}…")
}

fn draw_center_column(f: &mut ratatui::Frame, app: &mut App, area: Rect) {
    // Title and visual centre as ONE group (pass 43, fix 2): the block
    // (art, labels) and its visual band size up as a unit, then the
    // pair rides the middle of the content with balanced air above and
    // below — the title is never pinned to absolute rows with a hole
    // under it, whatever the style paints.
    let block_h = 11u16; // art(6) + air(1) + labels(3)
    let gap_h = 2u16; // fixed 1-2 rows between title and visual
    let wedge_h = 4u16;
    let band_h = area
        .height
        .saturating_sub(block_h + gap_h + wedge_h)
        .clamp(3, 14);
    let group_h = block_h + gap_h + band_h + wedge_h;
    let slack = area.height.saturating_sub(group_h);
    let top_air = slack / 2;
    let start_y = area.y + top_air;
    let head = Rect::new(area.x, start_y, area.width, block_h);
    let band = Rect::new(area.x, start_y + block_h + gap_h, area.width, band_h);
    // The wedge ends one row above the seek row (pass 45, fix 2): its
    // last row is the seat for the volume line, so the readout rides
    // directly above the seek bar — no floating air gap, at any size.
    let wedge_bottom = area.bottom().saturating_sub(2).max(band.bottom());
    let wedge_h_actual = wedge_h
        .min(wedge_bottom.saturating_sub(band.bottom()))
        .max(1);
    let wedge = Rect::new(
        area.x,
        wedge_bottom.saturating_sub(wedge_h_actual),
        area.width,
        wedge_h_actual,
    );
    // draw_art_and_labels seats the block to end one row above its
    // rect bottom (the gap row), so hand it the block plus the gap.
    draw_art_and_labels(f, app, head);
    // Bars fill the content width between its own margins (pass 39,
    // fix 1): the content rect already insets two columns a side.
    draw_big_spectrum(f, app, band);
    draw_volume_wedge(f, app, wedge);
}

fn draw_art_and_labels(f: &mut ratatui::Frame, app: &mut App, area: Rect) {
    let art_cols = 12u16;
    let art_rows = 6u16;
    let labels_h = 3;
    let total_h = art_rows + 1 + labels_h;
    // The caller seats this rect directly over the visual with a fixed
    // one-row gap (pass 41, fix 2): the block fills it so its last
    // label rides the gap row above the band.
    let top = area.height.saturating_sub(total_h);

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
                    let blocks = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
                    if row_idx == rows_out - 1 {
                        // Every column paints at least its baseline (pass
                        // 41, fix 1): the row rides the full width with
                        // no right-hand slack.
                        let idx = (lvl.max(0.10) * 7.99).round() as usize % blocks.len();
                        blocks[idx.min(7)]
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
                // Fret bars ride the live accent: bright edge lifted from
                // the theme, shaft at the deeper accent, so album palettes
                // carry through here too.
                let frac = row_i as f32 / rows_out.max(1) as f32;
                let bright_c = crate::ui::ACCENT_BRIGHT();
                let deep_c = crate::ui::ACCENT_DEEP();
                if bright {
                    mix_rgb(bright_c, deep_c, frac * 0.6)
                } else {
                    mix_rgb(deep_c, bright_c, frac * 0.25)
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
    // Fill every column (pass 39, fix 1): the bar field spans the whole
    // band, with the last bar clipped to whatever cells remain — no
    // dead strip on the right between 2 and 9 columns wide.
    let n_bars = cols.div_ceil(stride);
    let spanned = n_bars * stride;
    if n_bars == 0 || rows < 2 {
        return;
    }
    let _ = spanned;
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
            // AGC (pass 39, fix 3): heights normalise to the band's
            // own tallest bar, so the field's top row always carries
            // ink and the block never floats over a low field.
            let max_lvl = app.viz_levels.iter().copied().fold(0.06f32, f32::max);
            let norm = |v: f32| v / max_lvl;
            let lvl = norm(app.viz_levels[b]);
            let peak = norm(app.viz_peaks[b]);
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
            let x = b * stride;
            let left = cols.saturating_sub(x);
            // The final bar swallows its gutter and any trailing
            // stub so the field ends flush at the right margin.
            let shaft_w = if b + 1 == n_bars && left >= 1 {
                left
            } else {
                SHAFT
            };
            if left < 1 {
                break;
            }
            // Cells alternate the two tint tones so every bar keeps
            // its gradient pair, wherever the shaft widens.
            for c in 0..shaft_w {
                let fg = if c % 2 == 0 { shaft_fg } else { edge_fg };
                spans.push(Span::styled(
                    glyph.to_string(),
                    Style::new().fg(fg).bg(BG()),
                ));
            }
            if b + 1 < n_bars {
                spans.push(Span::styled(
                    " ".to_string(),
                    Style::new().fg(shaft_color).bg(BG()),
                ));
            }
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
    // One line, two columns clear of the frame's right edge (defect 5):
    // the percent rides beside its wedge, never wrapped under it.
    let text = format!("{pct}% {wedge}");
    let rect_w = text.chars().count() as u16 + 2;
    let x = area.right().saturating_sub(rect_w).max(area.x);
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(text, Style::new().fg(ACCENT()))))
            .alignment(Alignment::Right)
            .style(Style::new().bg(BG())),
        Rect::new(
            x,
            // Ride the wedge's bottom row (pass 45, fix 2): the volume
            // line always hunkers directly above the seek row — no
            // floating air gap in the sparse styles.
            area.bottom().saturating_sub(1),
            rect_w.min(area.width),
            1,
        ),
    );
}

fn draw_footer(f: &mut ratatui::Frame, app: &App, area: Rect) {
    let status = app.audio_status.borrow().clone();
    // The screen's one margin (defect 4): the seek row and the hint
    // row both open at col 2 and stop two short of the edge.
    let progress_y = area.y + area.height.saturating_sub(2);
    crate::ui::player::paint_seekbar(
        f,
        &status,
        Rect::new(area.x + 2, progress_y, area.width.saturating_sub(4), 1),
        app.muted,
    );
    let hints = [
        ("space", "play"),
        ("n/b", "skip"),
        ("←→", "seek"),
        ("V", "style"),
        ("/", "search"),
        ("?", "help"),
        ("Esc", "back"),
        ("s", "shuffle"),
        ("+/-", "vol"),
    ];
    let mut spans = Vec::new();
    let mut used = 0usize;
    let inner_w = area.width.saturating_sub(4) as usize;
    for (i, (k, l)) in hints.iter().enumerate() {
        let span_len = if i > 0 { 3 } else { 0 } + k.chars().count() + 1 + l.chars().count();
        if used + span_len > inner_w {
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
            area.x + 2,
            area.y + area.height.saturating_sub(1),
            area.width.saturating_sub(4),
            1,
        ),
    );
}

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
        Constraint::Length(
            if app
                .scan_warnings
                .iter()
                .any(|w| w.contains("couldn't open"))
            {
                5
            } else {
                4
            },
        ), // top info
        Constraint::Min(8),    // branding
        Constraint::Length(6), // menu + progress
    ])
    .split(area);

    draw_info(f, app, rows[0]);
    let block_bottom = draw_branding(f, app, rows[1]);
    // The nav pills ride one air row under the block itself (G1): no
    // dead band between the tagline and the chips at any size, and the
    // air row keeps the tagline off the tab strip at small sizes.
    let menu_y = (block_bottom + 2).min(area.bottom().saturating_sub(6));
    let menu_area = Rect::new(rows[2].x, menu_y, rows[2].width, 6);
    draw_menu_and_progress(f, app, menu_area);
}

fn draw_info(f: &mut ratatui::Frame, app: &App, area: Rect) {
    let status = app.audio_status.borrow().clone();
    let lib = app.library.read();
    let missing = app
        .settings
        .music_dirs
        .iter()
        .find(|p| !p.as_os_str().is_empty() && !p.is_dir());
    let lines = if let Some(path) = missing {
        let shown = path.to_string_lossy();
        let max = area.width.saturating_sub(2) as usize;
        let clipped: String = if shown.chars().count() <= max {
            shown.to_string()
        } else {
            shown
                .chars()
                .take(max.saturating_sub(1))
                .collect::<String>()
                .trim_end()
                .to_string()
                + "…"
        };
        vec![
            Line::from(Span::styled(
                "folder not found",
                Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(clipped, Style::new().fg(Color::Gray))),
            Line::from(Span::styled(
                "press o to add or change the music folder",
                Style::new().fg(DIM()),
            )),
        ]
    } else {
        match &status.now_playing {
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
            None if !lib.tracks.is_empty() => vec![Line::from("")],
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
                    "everything else works from there · press ? any time",
                    Style::new().fg(DIM()),
                )),
            ],
        }
    };
    drop(lib);
    let area = Rect::new(
        area.x + 1,
        area.y,
        area.width.saturating_sub(1),
        area.height,
    );
    if missing.is_some() {
        f.render_widget(Paragraph::new(lines).style(Style::new().bg(BG())), area);
        return;
    }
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
            " · these are gentle nudges, not errors · music that's there still plays",
            Style::new().fg(DIM()),
        )));
        l
    };
    f.render_widget(Paragraph::new(lines).style(Style::new().bg(BG())), area);
}

const DISC: &[&str] = &[
    "        .:/+oosssoo+/:.",
    "     :+syyhhhhhhhhhhhhhhys+:",
    "   .oyhhhhhhhhhhhhhhhhhhhhyo.",
    "  :yhhhho/:.        .:/ohhhhy:",
    " syhhh/    .://////:.    /hhhy s",
    "oyhhh:   :syyyyyyyys:   :hhhhyo",
    "yhhh:   .oyhhhhhhhhho.   :hhhh y",
    "hhhh    :hhhhs++shhhh:    hhhh h",
    "yhhh:   .oyhhhhhhhhho.   :hhhh y",
    "oyhhh:   :syyyyyyyys:   :hhhhyo",
    " syhhh/    .://////:.    /hhhy s",
    "  :yhhhho/:.        .:/ohhhhy:",
    "   .oyhhhhhhhhhhhhhhhhhhhhyo.",
    "     :+syyhhhhhhhhhhhhhhys+:",
    "        .:/+oosssoo+/:.",
];

/// Compact disc: same face, fewer sampled rows for a short terminal.
const DISC_SMALL: &[&str] = &[
    "      .:/+oosssoo+/:.",
    "   :+syyhhhhhhhhhhhhhhys+:",
    " .oyhhhhhhhhhhhhhhhhhhhhyo.",
    ":yhhhho/:.        .:/ohhhhy:",
    "yhhh:   .oyhhhhhhhhho.   :hhhy",
    "hhhh    :hhhhs++shhhh:    hhhh",
    "yhhh:   .oyhhhhhhhhho.   :hhhy",
    ":yhhhho/:.        .:/ohhhhy:",
    " .oyhhhhhhhhhhhhhhhhhhhhyo.",
    "   :+syyhhhhhhhhhhhhhhys+:",
    "      .:/+oosssoo+/:.",
];

/// Wide disc: extra top and bottom bands for a tall terminal.
const DISC_LARGE: &[&str] = &[
    "          .:/+oosssoo+/:.",
    "       :+syyhhhhhhhhhhhhhhys+:",
    "     .oyhhhhhhhhhhhhhhhhhhhhyo.",
    "    :yhhhho/:.        .:/ohhhhy:",
    "   syhhh/    .://////:.    /hhhy s",
    "  oyhhh:   :syyyyyyyys:   :hhhhyo",
    " yhhh:   .oyhhhhhhhhho.   :hhhh y",
    "hhhh    :hhhhs++shhhh:    hhhh h",
    "  yhhh:  .oyhhhhhhhhho.  :hhhh y",
    "  oyhhh:   :syyyyyyyys:   :hhhhyo",
    "   syhhh/    .://////:.    /hhhy s",
    "    :yhhhho/:.        .:/ohhhhy:",
    "     .oyhhhhhhhhhhhhhhhhhhhhyo.",
    "       :+syyhhhhhhhhhhhhhhys+:",
    "          .:/+oosssoo+/:.",
];

const TITLE: &[&str] = &[
    "█████  █████  ██  █  █████",
    "  █      █    ███ █  ██   ",
    "  █      █    ██ ██  ██ ██",
    "  █      █    ██  █  ██ ██",
    "  █    █████  ██  █   ████",
];

/// Compact wordmark: same block letters, narrower strokes.
const TITLE_SMALL: &[&str] = &[
    "███  ███  █   █  ███",
    " █    █   ██  █  ██ ",
    " █    █   █ █ █  █ █",
    " █    █   █  ██  █ █",
    " █    ███ █   █  ███",
];

/// Roomy wordmark: same block letters, heavier strokes.
const TITLE_LARGE: &[&str] = &[
    "██████  ██████  ██  ██  ██████",
    "   ██      ██    ███ ██  ██    ",
    "   ██      ██    ██ ███  ██ ██ ",
    "   ██      ██    ██  ██  ██ ██ ",
    "   ██    ██████  ██  ██   █████",
];

/// Width of the centred branding group (disc, wordmark and tagline).
pub const GROUP_W: u16 = 36;

/// Group width follows the terminal: small screens keep a tight 30-column
/// group, the 140-column reference keeps 36, wide screens get 44.
pub fn branding_width(area: Rect) -> u16 {
    if area.width >= 160 && area.height >= 40 {
        44
    } else if area.width < 110 {
        30
    } else {
        GROUP_W
    }
}

/// The group rectangle centred on the actual frame area, not a fixed
/// terminal width or a half-screen split.
pub fn branding_rect(area: Rect) -> Rect {
    let w = area.width.min(branding_width(area));
    Rect::new(
        area.x + (area.width.saturating_sub(w)) / 2,
        area.y,
        w,
        area.height,
    )
}

/// Wordmark variant for a whole terminal size. Small screens get narrower
/// strokes; roomy screens get heavier strokes. The 140x40 reference keeps
/// the original block wordmark.
pub fn wordmark_rows_for_frame(width: u16, height: u16) -> &'static [&'static str] {
    if width >= 160 && height >= 44 {
        TITLE_LARGE
    } else if width < 110 && height < 32 {
        TITLE_SMALL
    } else {
        TITLE
    }
}

pub fn wordmark_rows() -> &'static [&'static str] {
    TITLE
}

pub fn wordmark_gradient() -> [ratatui::style::Color; 5] {
    let sky = (138u8, 212, 255);
    let lavender = (183u8, 156, 255);
    let mix_row = |index: usize| -> (u8, u8, u8) {
        let f = index as f32 / 4.0;
        let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * f).round() as u8;
        (
            mix(sky.0, lavender.0),
            mix(sky.1, lavender.1),
            mix(sky.2, lavender.2),
        )
    };
    [
        ratatui::style::Color::Rgb(mix_row(0).0, mix_row(0).1, mix_row(0).2),
        ratatui::style::Color::Rgb(mix_row(1).0, mix_row(1).1, mix_row(1).2),
        ratatui::style::Color::Rgb(mix_row(2).0, mix_row(2).1, mix_row(2).2),
        ratatui::style::Color::Rgb(mix_row(3).0, mix_row(3).1, mix_row(3).2),
        ratatui::style::Color::Rgb(mix_row(4).0, mix_row(4).1, mix_row(4).2),
    ]
}

fn draw_branding(f: &mut ratatui::Frame, app: &App, area: Rect) -> u16 {
    let right = branding_rect(area);
    if right.height < 4 || right.width < 8 {
        return area.y;
    }
    let (frame_w, frame_h) = (f.area().width, f.area().height);
    let disc: &[&str] = if frame_w >= 160 && frame_h >= 44 {
        DISC_LARGE
    } else if frame_w < 110 && frame_h < 32 {
        DISC_SMALL
    } else {
        DISC
    };
    let title_rows_source: &[&str] = wordmark_rows_for_frame(frame_w, frame_h);
    let title_rows = title_rows_source.len() as u16;
    if area.width < 30 || right.height < 8 {
        let plain = Rect {
            x: right.x,
            y: right.y + right.height / 2,
            width: right.width,
            height: 1,
        };
        f.render_widget(
            Paragraph::new("ting")
                .style(Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD))
                .alignment(ratatui::layout::Alignment::Center),
            plain,
        );
        return plain.y + 1;
    }

    // Small terminals drop the disc; roomy ones show a centred, sampled
    // disc. With the tour open on a short screen the box owns the top,
    // so the disc steps aside instead of fighting it for rows.
    let roomy = area.width >= 40
        && right.height >= 12
        && !(app.tour_step.is_some() && f.area().height < 36);
    let gap = if roomy { 1 } else { 0 };
    // At 100x30 the caption used to touch both the wordmark and the tab
    // strip. Reserve one row on each side when vertical space is tight.
    // The wordmark keeps one blank row below it at every size: the
    // tagline is air-separated, never glued or double-spaced.
    let short_small = f.area().width >= 100 && f.area().width < 110 && f.area().height < 32;
    // Two air rows below the wordmark on tall frames balance the two
    // above it (the disc's own gap plus centring); tight small screens
    // keep their reserved pair.
    let caption_gap: u16 = if short_small || f.area().height >= 40 {
        2
    } else {
        1
    };
    let caption_h = 1 + caption_gap;
    let bottom_gap = 1u16;
    let ready_gap = 1u16;
    let ready =
        app.audio_status.borrow().now_playing.is_none() && !app.library.read().tracks.is_empty();
    let ready_h = if ready { 1u16 + ready_gap } else { 0 };
    let tour_gap = app
        .tour_step
        .map(|step| crate::ui::tour_rect(f.area(), step).bottom() + 1)
        .unwrap_or(right.y);
    let art_top = right.y.max(tour_gap);
    let art_h = right.bottom().saturating_sub(art_top);
    let disc_cap = disc.len() as u16;
    let disc_rows = if roomy {
        art_h
            .saturating_sub(title_rows + gap + caption_h + ready_h + bottom_gap)
            .min(disc_cap)
    } else {
        0
    };
    let total_h = disc_rows + gap + title_rows + caption_h + ready_h + bottom_gap;
    let start_y = art_top + art_h.saturating_sub(total_h) / 2;
    if disc_rows > 0 {
        let disc_block = Rect {
            x: right.x,
            y: start_y,
            width: right.width,
            height: disc_rows,
        };
        let disc_text = (0..disc_rows)
            .map(|row| {
                let idx =
                    (row as usize * disc.len() / disc_rows.max(1) as usize).min(disc.len() - 1);
                Line::from(Span::styled(disc[idx], Style::new().fg(DIM())))
            })
            .collect::<Vec<_>>();
        f.render_widget(
            Paragraph::new(disc_text)
                .alignment(ratatui::layout::Alignment::Center)
                .style(Style::new().bg(BG())),
            disc_block,
        );
    }

    // The counts line belongs beside the wordmark, not stranded in the
    // top info strip. It occupies the row just above the block letters.
    let title_y = start_y + disc_rows + gap;
    if ready {
        let count = app.library.read().tracks.len();
        // One string at every size: the wording never shifts between
        // terminal widths.
        let text = format!("{count} tracks ready · ENTER or P");
        let ready_area = Rect {
            x: right.x,
            y: title_y,
            width: right.width,
            height: 1,
        };
        f.render_widget(
            Paragraph::new(text)
                .style(Style::new().fg(DIM()))
                .alignment(ratatui::layout::Alignment::Center),
            ready_area,
        );
    }

    let title_y = title_y + ready_h;
    let title_area = Rect {
        x: right.x,
        y: title_y,
        width: right.width,
        height: title_rows,
    };
    // Horizontal sky → lavender wash, same ramp on every row: a per-row
    // gradient shows as five discrete bands instead of one smooth wash.
    let (sky, lavender) = ((138u8, 212u8, 255u8), (183u8, 156u8, 255u8));
    let ramp = |frac: f32| {
        let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * frac).round() as u8;
        Color::Rgb(
            mix(sky.0, lavender.0),
            mix(sky.1, lavender.1),
            mix(sky.2, lavender.2),
        )
    };
    let title: Vec<Line> = title_rows_source
        .iter()
        .map(|l| {
            let n = l.chars().count().saturating_sub(1).max(1) as f32;
            Line::from(
                l.chars()
                    .enumerate()
                    .map(|(i, ch)| {
                        Span::styled(ch.to_string(), Style::new().fg(ramp(i as f32 / n)))
                    })
                    .collect::<Vec<_>>(),
            )
        })
        .collect();
    f.render_widget(
        Paragraph::new(title)
            .alignment(ratatui::layout::Alignment::Center)
            .style(Style::new().bg(BG())),
        title_area,
    );

    let catch_y = title_y + title_rows + caption_gap;
    if catch_y < right.bottom() {
        // The tagline renders on the full branding width: the tight
        // small-screen group (30 cells) would clip its final glyph and
        // the visible string would differ by size. Same axis, same
        // string, every size.
        let text = "Some \"ting\" to listen to music.";
        let w_needed = text.chars().count() as u16;
        let x = right
            .x
            .saturating_sub((w_needed.saturating_sub(right.width)) / 2);
        let catch_area = Rect {
            x,
            y: catch_y,
            width: w_needed.max(right.width),
            height: 1,
        };
        f.render_widget(
            Paragraph::new(text.to_string())
                .style(Style::new().fg(DIM()).add_modifier(Modifier::ITALIC))
                .alignment(ratatui::layout::Alignment::Center),
            catch_area,
        );
    }
    // The block's bottom (tagline row) so the caller can glue the nav
    // pills right under the block at every size.
    catch_y.min(right.bottom())
}

fn draw_menu_and_progress(f: &mut ratatui::Frame, app: &mut App, area: Rect) {
    let split = Layout::vertical([Constraint::Length(2), Constraint::Length(4)])
        .flex(ratatui::layout::Flex::Start)
        .split(area);
    // Centre the pills under the wordmark: left-parked pills read as a
    // stray edge while everything above them is centred.
    let pills = crate::ui::motif::pills(app.pill_index);
    let tabs_w = pills.width() as u16;
    let tabs = Rect {
        x: split[0].x + (split[0].width.saturating_sub(tabs_w)) / 2,
        width: tabs_w.min(split[0].width),
        ..split[0]
    };
    f.render_widget(pills, tabs);
    if app.audio_status.borrow().now_playing.is_some() {
        draw_progress(f, app, split[1]);
    }
}

fn draw_progress(f: &mut ratatui::Frame, app: &App, area: Rect) {
    let status = app.audio_status.borrow().clone();
    if area.width < 10 {
        return;
    }
    crate::ui::player::paint_seekbar(f, &status, area, app.muted);
}

pub fn draw_visualizers(f: &mut ratatui::Frame, app: &mut App) {
    let area = f.area();
    // The rule, bands, seek bar and hint form one centred block: the free
    // rows above it equal the free rows below it, never a top-packed
    // cluster riding over a dead band.
    // The bands breathe with the frame (K2): a taller screen draws
    // more band rows instead of stranding eight in the middle of a
    // tall dead band — the block fills two-thirds of the body and the
    // remaining slack splits evenly above and below.
    let body_top = 4;
    let body_h = area.height.saturating_sub(body_top);
    // Bands breathe with the frame (K2): a taller screen draws more
    // band rows instead of stranding eight in the middle of a tall
    // dead band. When the slack is odd the spare row joins the bands,
    // so the free rows split into equal air above the rule and below
    // the hint — dead centre at every height.
    let free = body_h.saturating_sub(6);
    let mut band_rows = (free - free / 4).max(8);
    if (body_h - (band_rows + 6)) % 2 != 0 {
        band_rows += 1;
    }
    band_rows = band_rows.min(20);
    let block_h = band_rows + 6;
    let gap = body_h.saturating_sub(block_h);
    let top_gap = gap / 2;
    let rows = Layout::vertical([
        Constraint::Length(2),             // header
        Constraint::Length(2),             // pills
        Constraint::Length(top_gap),       // centred top gap
        Constraint::Length(1),             // SPECTRUM rule
        Constraint::Length(1),             // gap
        Constraint::Length(band_rows),     // bands
        Constraint::Length(1),             // gap
        Constraint::Length(1),             // progress bar
        Constraint::Length(1),             // gap
        Constraint::Length(1),             // hint
        Constraint::Length(gap - top_gap), // bottom gap
    ])
    .split(area);

    motif::header(f, rows[0], 1, "VISUALIZERS");
    motif::header_right(f, rows[0], "SPACE play/pause ");
    // Pills centre on the screen, matching the splash's centred menu.
    let pills = motif::pills(1);
    let pills_w = pills.width() as u16;
    let tabs = Rect {
        x: rows[1].x + rows[1].width.saturating_sub(pills_w) / 2,
        width: pills_w.min(rows[1].width),
        ..rows[1]
    };
    f.render_widget(pills, tabs);

    let status = app.audio_status.borrow().clone();
    let bar_chars = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    // One centred content column: rule, eight band rows, wave and hint all
    // share the same left and right edges, with the band bars filling the
    // full width instead of stopping two-thirds across.
    let cw = area.width.saturating_sub(6);
    let x0 = area.x + (area.width.saturating_sub(cw)) / 2;
    let content = |row: Rect| Rect::new(x0, row.y, cw, row.height);

    // N1: the band rows run the full column, so the rule above them
    // does too — the dotted_rule contract insets four cells for panel
    // edges, and the extend here cancels it so rule and bands share
    // one right edge.
    f.render_widget(
        motif::dotted_rule(cw as usize + 2, "SPECTRUM"),
        content(rows[3]),
    );

    let mut lines = Vec::with_capacity(band_rows as usize);
    let glyphs_w = cw.saturating_sub(8) as usize;
    let band_n = band_rows as usize;
    // Q6: each band group names itself once — on its first row — and
    // every other row carries a dim continuation dot in the gutter so
    // the left edge never reads blank mid-chart.
    let group_of = |band: usize| -> char {
        let frac = if band_n <= 1 {
            0.0
        } else {
            band as f32 / (band_n - 1) as f32
        };
        if frac < 0.25 {
            'l'
        } else if (0.45..0.80).contains(&frac) {
            'm'
        } else if frac >= 0.8 {
            'h'
        } else {
            '.'
        }
    };
    let mut last_group: Option<char> = None;
    for band in 0..band_n {
        let group = group_of(band);
        let first_of_group = last_group.is_none() || last_group != Some(group);
        last_group = Some(group);
        // The unnamed reach between groups carries its dot on every
        // row — first or not — so no gutter slot reads blank.
        let label: &str = if group == '.' {
            " ·  "
        } else if first_of_group {
            match group {
                'l' => "low ",
                'm' => "mid ",
                _ => "high",
            }
        } else {
            " ·  "
        };
        let glyphs: String = (0..glyphs_w)
            .map(|i| {
                let idx = (band * 32 / band_n.max(1) + i * 32 / glyphs_w.max(1)) % 32;
                let level = (status.spectrum[idx] * 7.0).round() as usize;
                bar_chars[level.min(7)]
            })
            .collect();
        lines.push(Line::from(vec![
            Span::styled(format!(" {} ", label), Style::new().fg(DIM())),
            Span::styled(glyphs, Style::new().fg(ACCENT())),
        ]));
    }
    f.render_widget(Paragraph::new(lines), content(rows[5]));

    crate::ui::player::paint_seekbar(f, &status, content(rows[7]), app.muted);

    // Context-true hint: while a track plays, say what the keys do here.
    let hint = if status.now_playing.is_some() {
        crate::ui::footer_hint(app)
    } else {
        "Press F to fetch a link, or open PLAYER to browse your library."
    };
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!(" {hint}"),
            Style::new().fg(DIM()),
        ))),
        content(rows[9]),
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
        Constraint::Length(2), // source chips (wraps when narrow)
        Constraint::Length(4), // fetch callout
        Constraint::Min(8),    // log
        Constraint::Length(4), // wave
        Constraint::Length(4), // hints
    ])
    .split(area);

    motif::header(f, rows[0], 2, "STREAMING");
    motif::header_right(
        f,
        rows[0],
        "←→ source · F new link · ENTER fetch · Esc back ",
    );
    // One left edge for the whole page (H6): the pills, chips, callout
    // and log all open on the header's own text column.
    let tabs = Rect {
        x: rows[1].x + 2,
        width: rows[1].width.saturating_sub(4),
        ..rows[1]
    };
    f.render_widget(motif::pills(app.pill_index), tabs);

    // Source chips: generic descriptions of what the fetch engine
    // accepts. The row never clips a chip in half: when the width runs
    // out, the next chip opens a new line indented to the page's own
    // left edge (H6), so every source stays whole and readable.
    let sources = crate::ui::splash::STREAM_SOURCES;
    app.stream_source = app.stream_source.min(sources.len() - 1);
    let mut chip_lines: Vec<Vec<Span>> = vec![vec![Span::styled("  ", Style::new().fg(DIM()))]];
    let mut width_used = 2usize;
    for (i, s) in sources.iter().enumerate() {
        let want = if width_used > 2 {
            3 + s.len()
        } else {
            9 + s.len()
        };
        if width_used + want >= rows[2].width as usize {
            chip_lines.push(vec![Span::styled("  ", Style::new().fg(DIM()))]);
            width_used = 2;
        }
        let first_line = chip_lines.len() == 1;
        let line = chip_lines.last_mut().unwrap();
        if width_used > 2 {
            line.push(Span::styled(" · ", Style::new().fg(DIM())));
            width_used += 3;
        } else if first_line {
            line.push(Span::styled("sources: ", Style::new().fg(DIM())));
            width_used += 9;
        } else {
            // Continuation rows carry chips alone at the page's left
            // edge — 'sources:' is announced once, never reprised.
        }
        let style = if i == app.stream_source {
            Style::new()
                .fg(Color::Black)
                .bg(ACCENT())
                .add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(DIM())
        };
        line.push(Span::styled(*s, style));
        width_used += s.len();
    }
    let chip_text: Vec<Line> = chip_lines.into_iter().map(Line::from).collect();
    f.render_widget(Paragraph::new(chip_text), rows[2]);

    let lines = vec![
        // One air row above: the wrapped chips never sit on the
        // heading (P4).
        Line::from(""),
        Line::from(Span::styled(
            "  Fetch music from a link",
            Style::new().fg(ACCENT()).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            "  Press F, paste a URL, then press ENTER. Music arrives in your library and plays.",
            Style::new().fg(DIM()),
        )),
    ];
    f.render_widget(Paragraph::new(lines), rows[3]);
    let log_area = Rect {
        x: rows[4].x + 1,
        width: rows[4].width.saturating_sub(2),
        ..rows[4]
    };
    let mut log_lines = vec![motif::dotted_rule(
        log_area.width as usize,
        "RECENT FETCHES",
    )];
    for ev in app
        .fetch_log
        .iter()
        .rev()
        .take(rows[4].height.saturating_sub(2) as usize)
    {
        // In-flight rows wear a spinner (I4): the head ticks each
        // half-second, so a fetch in progress visibly breathes instead
        // of sitting frozen on its URL.
        let spinner_tick =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() / 500).unwrap_or(0) as usize;
        let spinner = "⠁⠃⠇⠦⠴⠸".chars().nth(spinner_tick % 6).unwrap_or('…');
        let label = match ev {
            crate::fetch::FetchEvent::Installing { pct } => {
                format!(" {spinner} setting up the download tool · {pct:.0}%")
            }
            crate::fetch::FetchEvent::Installed => {
                " ✓ download tool ready".to_string()
            }
            crate::fetch::FetchEvent::Started { url } => format!(" {spinner} {url}"),
            crate::fetch::FetchEvent::Progress { pct } => format!(" ↓ {pct:.0}%"),
            crate::fetch::FetchEvent::Done { title, .. } => format!(" ✓ {title}"),
            crate::fetch::FetchEvent::Failed { url, .. } => format!(" ! {url} (failed)"),
        };
        log_lines.push(Line::from(Span::styled(label, Style::new().fg(DIM()))));
    }
    if log_lines.len() == 1 {
        log_lines.push(Line::from(Span::styled(
            " Nothing fetched yet. Your download history will appear here.",
            Style::new().fg(DIM()),
        )));
    }
    f.render_widget(Paragraph::new(log_lines), log_area);

    let status = app.audio_status.borrow().clone();
    let wave_area = Rect {
        x: rows[5].x + 1,
        width: rows[5].width.saturating_sub(2),
        ..rows[5]
    };
    crate::ui::player::paint_seekbar(f, &status, wave_area, app.muted);
    // The header carries this screen's keys once (P4): the row under
    // the wave stays quiet — no hint told twice on one screen.
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            " ".to_string(),
            Style::new().fg(DIM()),
        ))),
        rows[6],
    );
}

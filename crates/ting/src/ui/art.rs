//! Album-art panel: ting calls the configured art CLI (default: ting-art)
//! and caches its output lines, refreshing whenever the track changes.
//! Empty and loading states are centered — vertically and horizontally over
//! the panel's inside — and wrapped to its width so they stay pleasant at
//! any terminal size from 80 up.
use crate::ui::{ACCENT, BG, DIM};

use crate::app::App;
use parking_lot::RwLock;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
use std::sync::Arc;

/// Last rendered art lines shared with the spawned refresh task.
pub struct ArtState {
    pub lines: RwLock<Vec<String>>,
    pub for_track: RwLock<Option<String>>,
}

impl ArtState {
    pub fn shared() -> Arc<Self> {
        Arc::new(Self {
            lines: RwLock::new(Vec::new()),
            for_track: RwLock::new(None),
        })
    }
}

/// Center a block of text vertically inside `h` rows by padding above
/// (and one row of slack below so it feels optically centered).
pub fn centered_in(text: Vec<Line<'static>>, h: u16) -> Vec<Line<'static>> {
    if h <= text.len() as u16 {
        return text;
    }
    let top = (h.saturating_sub(text.len() as u16)) / 2;
    let mut out = Vec::with_capacity(h as usize);
    for _ in 0..top {
        out.push(Line::from(""));
    }
    out.extend(text);
    out
}

pub fn draw_art(f: &mut ratatui::Frame, app: &mut App, area: Rect) {
    let block = Block::new()
        .borders(Borders::ALL)
        .border_style(Style::new().fg(DIM()))
        .title(Span::styled(" ALBUM ART ", Style::new().fg(ACCENT())));
    let inner = block.inner(area);
    f.render_widget(block, area);

    if !app.settings.show_art {
        let note = vec![
            Line::from(Span::styled("cover art is off", Style::new().fg(DIM()))),
            Line::from(Span::styled(
                "press o → Cover art → on to bring it back",
                Style::new().fg(DIM()),
            )),
        ];
        f.render_widget(
            Paragraph::new(note)
                .alignment(Alignment::Center)
                .style(Style::new().bg(crate::ui::BG())),
            inner,
        );
        return;
    }
    let status = app.audio_status.borrow().clone();
    let Some(track) = status.now_playing else {
        // No art in flight: clear the height memo so a later view
        // does not hug a stale count.
        app.art_rows = 0;
        let body = vec![
            Line::from(Span::styled("▛▀▀▜", Style::new().fg(ACCENT()))),
            Line::from(Span::styled("▌  ▐  cover art", Style::new().fg(DIM()))),
            Line::from(Span::styled("▙▄▄▟  lives here", Style::new().fg(DIM()))),
            Line::from(""),
            Line::from(Span::styled(
                "play a track and its artwork takes this space",
                Style::new().fg(DIM()),
            )),
        ];
        f.render_widget(
            Paragraph::new(centered_in(body, inner.height))
                .alignment(Alignment::Center)
                .wrap(Wrap { trim: true })
                .style(Style::new().bg(crate::ui::BG())),
            inner,
        );
        return;
    };

    let want_cols = inner.width.saturating_sub(2).min(60);
    let want_rows = inner.height.min(28);
    // Kick a refresh when the track or the panel size changed.
    let needs_refresh = app.art_track_id.as_deref() != Some(track.id.as_str())
        || app.art_cols != want_cols
        || app.art_rows != want_rows;
    if needs_refresh {
        app.art_track_id = Some(track.id.clone());
        app.art_cols = want_cols;
        app.art_rows = want_rows;
        spawn_refresh(app, &track, want_cols, want_rows);
    }
    // The palette answer must not wait on an art redraw: switching to the
    // album theme mid-song has to pick up the cover already on screen.
    spawn_album_palette(app, &track);

    // Real pixels when the terminal speaks them: the largest square that
    // fits the panel, centred, cover-cropped never — the whole frame is
    // area-averaged into the square, and the post-frame pass places it.
    if crate::ui::gfx::graphics_active() {
        let (cw, ch) = crate::ui::gfx::cell_px();
        let side_px = (inner.width as usize * cw as usize)
            .min(inner.height as usize * ch as usize);
        if side_px >= 48 {
            let cols = (side_px / cw as usize).max(1) as u16;
            let rows = (side_px / ch as usize).max(1) as u16;
            let rect = Rect {
                x: inner.x + inner.width.saturating_sub(cols) / 2,
                y: inner.y + inner.height.saturating_sub(rows) / 2,
                width: cols,
                height: rows,
            };
            let px = (cols as usize * cw as usize, rows as usize * ch as usize);
            crate::ui::artimg::ensure(&track, rect, px);
            f.render_widget(Block::new().style(Style::new().bg(BG())), rect);
            app.gfx.art = Some(rect);
            app.art_track_id = Some(track.id.clone());
            return;
        }
    }

    let lines = app.art_state.lines.read().clone();
    // While the first render for this track is in flight, show a hint.
    if lines.is_empty() {
        let body = vec![
            Line::from(Span::styled(" · · · ", Style::new().fg(ACCENT()))),
            Line::from(Span::styled("drawing artwork", Style::new().fg(DIM()))),
        ];
        f.render_widget(
            Paragraph::new(centered_in(body, inner.height))
                .alignment(Alignment::Center)
                .wrap(Wrap { trim: true })
                .style(Style::new().bg(crate::ui::BG())),
            inner,
        );
        return;
    }
    if app.settings.ascii_art {
        // Limited terminals: plain characters only, no escapes or block art.
        let art: Vec<Line> = (0..inner.height.min(6))
            .map(|_| Line::from(Span::styled("+-------+", Style::new().fg(DIM()))))
            .collect();
        f.render_widget(
            Paragraph::new(art).style(Style::new().bg(crate::ui::BG())),
            inner,
        );
        return;
    }
    // Never crop the cover (pixel rule): if the cached render predates
    // this frame size — too many rows or any line wider than the box —
    // showing it would cut an edge. Park the warm placeholder instead
    // and let the size-keyed refresh (already in flight) repaint a
    // fitted cover for this box.
    let fits = lines.len() <= inner.height as usize
        && lines.iter().all(|l| visible_cols(l) as u16 <= inner.width);
    if !fits {
        app.art_rows = 0;
        let body = vec![
            Line::from(Span::styled("▛▀▀▜", Style::new().fg(ACCENT()))),
            Line::from(Span::styled("▌  ▐  cover art", Style::new().fg(DIM()))),
            Line::from(Span::styled("▙▄▄▟  is refitting", Style::new().fg(DIM()))),
            Line::from(""),
            Line::from(Span::styled(
                "the whole cover shows in a moment",
                Style::new().fg(DIM()),
            )),
        ];
        f.render_widget(
            Paragraph::new(centered_in(body, inner.height))
                .alignment(Alignment::Center)
                .wrap(Wrap { trim: true })
                .style(Style::new().bg(crate::ui::BG())),
            inner,
        );
        return;
    }
    let art: Vec<Line> = crop_to_content(
        lines.iter().map(|l| ansi_line(l)).collect(),
    );
    // The box never outlives the art's last row (P3): the caller sizes
    // Feed the caller the art's own height so the box can hug it
    // (P3): a tall frame standing around a short render reads as
    // shells, not structure.
    app.art_rows = art.len() as u16;
    let pad_rows = inner.height.saturating_sub(art.len() as u16) / 2;
    let show_rows = art.len() as u16;
    let art_area = Rect::new(
        inner.x,
        inner.y + pad_rows,
        inner.width,
        show_rows.min(inner.height.saturating_sub(pad_rows)),
    );
    f.render_widget(Block::new().style(Style::new().bg(crate::ui::BG())), inner);
    let para = Paragraph::new(art)
        .alignment(Alignment::Center)
        .style(Style::new().bg(crate::ui::BG()));
    f.render_widget(para, art_area);
}

/// Crop every line to the art's shared content box: unpainted lead-in
/// cells (background never set) carry no image, but they do count toward
/// each line's width, so centring shifts the cover half their width to
/// the right. Trailing blanks are already stripped by ansi_line; here we
/// drop the common lead-in and pad short rows back to one uniform width,
/// which keeps every row aligned and puts the cover in the true middle.
/// Visible cell count of one raw art line: SGR escape sequences carry
/// no width, so strip them and count the real glyphs.
fn visible_cols(raw: &str) -> usize {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            for c2 in chars.by_ref() {
                if c2 == 'm' {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out.chars().count()
}

pub(crate) fn crop_to_content(lines: Vec<Line<'static>>) -> Vec<Line<'static>> {
    fn transparent(sp: &Span) -> bool {
        sp.style.bg.is_none() && sp.content.chars().all(|c| c == ' ')
    }
    let mut left = usize::MAX;
    let mut width_max = 0usize;
    for line in &lines {
        let w: usize = line.spans.iter().map(|sp| sp.content.chars().count()).sum();
        let mut lead = 0usize;
        for sp in &line.spans {
            if transparent(sp) {
                lead += sp.content.chars().count();
            } else {
                break;
            }
        }
        if w == 0 || lead == w {
            continue; // fully blank row: transparent in both directions
        }
        left = left.min(lead);
        width_max = width_max.max(w);
    }
    if left == usize::MAX || (left == 0 && width_max == 0) {
        return lines;
    }
    let left = left.min(width_max);
    let target = width_max - left;
    lines
        .into_iter()
        .map(|line| {
            let mut skip = left;
            let mut spans: Vec<Span<'static>> = Vec::new();
            for sp in line.spans {
                let n = sp.content.chars().count();
                if skip >= n {
                    skip -= n;
                    continue;
                }
                if skip > 0 {
                    let kept: String = sp.content.chars().skip(skip).collect();
                    spans.push(Span::styled(kept, sp.style));
                    skip = 0;
                } else {
                    spans.push(sp);
                }
            }
            let w: usize = spans.iter().map(|sp| sp.content.chars().count()).sum();
            if w < target {
                spans.push(Span::raw(" ".repeat(target - w)));
            }
            Line::from(spans)
        })
        .collect()
}

/// Convert the art CLI's SGR sequence stream into styled spans.
/// ting-art emits `ESC[38;2;r;g;b;48;2;r;g;bm` + glyph + `ESC[0m` cells.
pub fn ansi_line(raw: &str) -> Line<'static> {
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut fg: Option<ratatui::style::Color> = None;
    let mut bg: Option<ratatui::style::Color> = None;
    let mut text = String::new();
    let mut rest = raw;
    while let Some(start) = rest.find('\x1b') {
        let (before, after) = rest.split_at(start);
        if !before.is_empty() {
            text.push_str(before);
            spans.push(make_span(&mut text, fg, bg));
        }
        rest = &after[1..];
        if !rest.starts_with('[') {
            text.push_str(rest);
            spans.push(make_span(&mut text, fg, bg));
            break;
        }
        let Some(end) = rest.find('m') else {
            text.push_str(rest);
            spans.push(make_span(&mut text, fg, bg));
            break;
        };
        let params = &rest[1..end];
        rest = &rest[end + 1..];
        if params == "0" {
            fg = None;
            bg = None;
        } else {
            apply_sgr(params, &mut fg, &mut bg);
        }
    }
    if !rest.is_empty() {
        text.push_str(rest);
        spans.push(make_span(&mut text, fg, bg));
    }
    // Trailing cells that are only unpainted spaces carry no art, but they
    // do count toward the line width — dropping them is what lets the
    // panel's centring put the cover in the actual middle.
    while spans
        .last()
        .is_some_and(|sp| sp.style.bg.is_none() && sp.content.chars().all(|c| c == ' '))
    {
        spans.pop();
    }
    Line::from(spans)
}

fn apply_sgr(
    params: &str,
    fg: &mut Option<ratatui::style::Color>,
    bg: &mut Option<ratatui::style::Color>,
) {
    let nums: Vec<u32> = params.split(';').filter_map(|p| p.parse().ok()).collect();
    let mut i = 0;
    while i + 2 < nums.len() {
        match (nums[i], nums[i + 1]) {
            (38, 2) => {
                *fg = Some(ratatui::style::Color::Rgb(
                    nums[i + 2] as u8,
                    nums[i + 3] as u8,
                    nums[i + 4] as u8,
                ));
                i += 5;
            }
            (48, 2) => {
                *bg = Some(ratatui::style::Color::Rgb(
                    nums[i + 2] as u8,
                    nums[i + 3] as u8,
                    nums[i + 4] as u8,
                ));
                i += 5;
            }
            _ => i += 1,
        }
    }
}

fn make_span(
    text: &mut String,
    fg: Option<ratatui::style::Color>,
    bg: Option<ratatui::style::Color>,
) -> Span<'static> {
    let content = std::mem::take(text);
    let mut style = ratatui::style::Style::new();
    if let Some(c) = fg {
        style = style.fg(c);
    }
    if let Some(c) = bg {
        style = style.bg(c);
    }
    Span::styled(content, style)
}

/// Resolve the art CLI: the configured path if set, else `ting-art`
/// sitting beside the running player binary, else the bare name for
/// PATH. Without the sibling lookup a default install silently loses
/// both cover art and the album theme's palette derivation.
pub fn resolve_art_cli(app: &App) -> std::path::PathBuf {
    if let Some(cli) = &app.settings.art_cli {
        return cli.clone();
    }
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.to_path_buf()));
    let Some(exe_dir) = exe_dir else {
        return std::path::PathBuf::from("ting-art");
    };
    // Windows binaries carry an .exe suffix; check it first, then the
    // bare name for cross-built or renamed installs.
    for name in ["ting-art.exe", "ting-art"] {
        let sibling = exe_dir.join(name);
        if sibling.is_file() {
            return sibling;
        }
    }
    std::path::PathBuf::from("ting-art")
}

pub(crate) fn spawn_refresh(app: &App, track: &ting_core::Track, cols: u16, rows: u16) {
    let state = app.art_state.clone();
    let id = track.id.clone();
    let art_path = track
        .art_path
        .clone()
        .or_else(|| track.path.as_ref().map(|p| p.to_string_lossy().to_string()));
    let art_cli = resolve_art_cli(app);
    tokio::spawn(async move {
        let Some(path) = art_path else {
            state.lines.write().clear();
            *state.for_track.write() = Some(id);
            return;
        };
        let out = tokio::process::Command::new(&art_cli)
            .arg("--path")
            .arg(&path)
            .arg("--cols")
            .arg(cols.to_string())
            .arg("--rows")
            .arg(rows.to_string())
            .output()
            .await;
        let mut lines = state.lines.write();
        *state.for_track.write() = Some(id);
        match out {
            Ok(o) if o.status.success() => {
                *lines = String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .map(|l| l.to_string())
                    .collect();
            }
            _ => {
                // Missing CLI or unreadable cover: say so kindly instead
                // of leaving a permanent "drawing artwork" spinner.
                *lines = vec![
                    String::new(),
                    "  no cover art for this track".to_string(),
                    "  the music plays just as well".to_string(),
                ];
            }
        }
    });
}

/// Millis since the epoch right now, for retry cooldown bookkeeping.
fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Last failed palette attempt; retries back off two seconds so a
/// broken art tool cannot spawn a process every frame.
static PALETTE_COOLDOWN_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
const PALETTE_COOLDOWN: u64 = 2_000;

fn note_failed_palette_attempt() {
    PALETTE_COOLDOWN_MS.store(now_ms(), std::sync::atomic::Ordering::Relaxed);
}

pub fn spawn_album_palette(app: &App, track: &ting_core::Track) {
    let last = PALETTE_COOLDOWN_MS.load(std::sync::atomic::Ordering::Relaxed);
    if last != 0 && now_ms().saturating_sub(last) < PALETTE_COOLDOWN {
        return;
    }
    if !crate::ui::album_theme_on() {
        return;
    }
    let in_flight = crate::ui::ALBUM_PALETTE_TRACK.read().clone();
    if in_flight.as_deref() == Some(track.id.as_str()) {
        return;
    }
    // Show an in-flight marker while the CLI runs; it is only armed as
    // the REAL key after a palette arrives, and cleared on failure, so
    // a failed or timed-out call can be retried next frame instead of
    // locking the track out of its palette forever.
    *crate::ui::ALBUM_PALETTE_TRACK.write() = Some(track.id.clone());
    let track_id = track.id.clone();
    let Some(path) = track
        .art_path
        .clone()
        .or_else(|| track.path.as_ref().map(|p| p.to_string_lossy().to_string()))
    else {
        // No art and no file to read: nothing to derive from, clear the
        // marker so a fresh attempt is possible if art appears.
        *crate::ui::ALBUM_PALETTE_TRACK.write() = None;
        return;
    };
    let cli = resolve_art_cli(app);
    tokio::spawn(async move {
        let out = tokio::process::Command::new(cli)
            .arg("--palette")
            .arg("--path")
            .arg(&path)
            .output()
            .await;
        let ok = matches!(&out, Ok(o) if o.status.success());
        if !ok {
            // Failed or timed-out call: clear the in-flight marker so
            // the next frame retries after the cooldown instead of
            // staying locked out; the gate arms for real only once a
            // palette lands.
            if crate::ui::ALBUM_PALETTE_TRACK.read().as_deref() == Some(track_id.as_str()) {
                *crate::ui::ALBUM_PALETTE_TRACK.write() = None;
            }
            note_failed_palette_attempt();
            return;
        }
        if let Ok(o) = out {
            if o.status.success() {
                let text = String::from_utf8_lossy(&o.stdout);
                let mut accent = None;
                let mut bg = None;
                for line in text.lines() {
                    let mut parts = line.split_whitespace();
                    match (parts.next(), parts.next(), parts.next(), parts.next()) {
                        (Some("accent"), Some(r), Some(g), Some(b)) => {
                            accent = Some((
                                r.parse::<u8>().unwrap_or(122),
                                g.parse::<u8>().unwrap_or(162),
                                b.parse::<u8>().unwrap_or(247),
                            ));
                        }
                        (Some("bg"), Some(r), Some(g), Some(b)) => {
                            bg = Some((
                                r.parse::<u8>().unwrap_or(18),
                                g.parse::<u8>().unwrap_or(20),
                                b.parse::<u8>().unwrap_or(28),
                            ));
                        }
                        _ => {}
                    }
                }
                if let (Some(accent), Some(bg)) = (accent, bg) {
                    // Dim stays readable on any cover palette: start
                    // from the accent and lift toward white until it
                    // clears a 3:1 contrast ratio against the derived
                    // bg, instead of a fixed 40% of the accent's
                    // luminance which sinks into warm-dark covers.
                    let lum = |c: (u8, u8, u8)| -> f32 {
                        let f = |v: u8| {
                            let s = v as f32 / 255.0;
                            if s <= 0.039_28 {
                                s / 12.92
                            } else {
                                ((s + 0.055) / 1.055).powf(2.4)
                            }
                        };
                        0.2126 * f(c.0) + 0.7152 * f(c.1) + 0.0722 * f(c.2)
                    };
                    let ratio = |a: (u8, u8, u8), b: (u8, u8, u8)| -> f32 {
                        let (la, lb) = (lum(a), lum(b));
                        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
                    };
                    let mix = |c: (u8, u8, u8), t: f32| -> (u8, u8, u8) {
                        let m = |x: u8| (x as f32 + (255.0 - x as f32) * t).round() as u8;
                        (m(c.0), m(c.1), m(c.2))
                    };
                    let mut dim = mix(accent, 0.35);
                    let mut t = 0.35f32;
                    while ratio(dim, bg) < 3.0 && t < 0.95 {
                        t += 0.05;
                        dim = mix(accent, t);
                    }
                    crate::ui::set_album_palette(ting_core::Theme {
                        name: "album",
                        accent,
                        dim,
                        bg,
                    });
                }
            }
        }
    });
}

//! Album cover: the art tool (default: ting-art) draws it for the exact
//! space there is, and its lines are read once and kept. Terminals that
//! show real pixels get those instead. Whatever is missing or still on its
//! way is said plainly, centred in the frame.
use crate::app::App;
use crate::ui::look::{put, wrap, Palette};
use parking_lot::RwLock;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

const NO_ART: [&str; 3] = [
    "",
    "  no cover art for this track",
    "  the music plays just as well",
];

/// Last rendered art lines shared with the spawned refresh task.
pub struct ArtState {
    pub lines: RwLock<Vec<String>>,
    pub for_track: RwLock<Option<String>>,
    /// Counts requests: only the newest one may deliver.
    wanted: AtomicU64,
    /// The request the lines on hand belong to.
    done: AtomicU64,
    parsed: RwLock<Parsed>,
}

#[derive(Default)]
struct Parsed {
    of: u64,
    art: Arc<Vec<Line<'static>>>,
}

impl ArtState {
    pub fn shared() -> Arc<Self> {
        Arc::new(Self {
            lines: RwLock::new(Vec::new()),
            for_track: RwLock::new(None),
            wanted: AtomicU64::new(0),
            done: AtomicU64::new(0),
            parsed: RwLock::new(Parsed::default()),
        })
    }

    /// The tool looked and this track has no picture.
    pub fn nothing(&self) -> bool {
        self.lines.read().iter().any(|l| l.contains(NO_ART[1].trim()))
    }

    /// The lines as styled text, converted only when they change.
    fn art(&self, plain: bool) -> Arc<Vec<Line<'static>>> {
        let lines = self.lines.read();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        lines.hash(&mut h);
        plain.hash(&mut h);
        let of = h.finish();
        let kept = self.parsed.read();
        if kept.of == of {
            return kept.art.clone();
        }
        drop(kept);
        let mut art = crop_to_content(lines.iter().map(|l| ansi_line(l)).collect());
        if plain {
            art = art.into_iter().map(shade_line).collect();
        }
        let art = Arc::new(art);
        *self.parsed.write() = Parsed {
            of,
            art: art.clone(),
        };
        art
    }
}

/// Plain characters for terminals without colour or block glyphs: darker
/// or lighter by weight alone.
fn shade_line(line: Line<'static>) -> Line<'static> {
    const RAMP: &[u8] = b" .:-=+*#%@";
    let light = |c: Option<Color>| match c {
        Some(Color::Rgb(r, g, b)) => {
            Some((0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32) / 255.0)
        }
        _ => None,
    };
    let text: String = line
        .spans
        .iter()
        .flat_map(|sp| {
            let v = match (light(sp.style.fg), light(sp.style.bg)) {
                (Some(a), Some(b)) => Some((a + b) / 2.0),
                (a, b) => a.or(b),
            };
            sp.content.chars().map(move |c| match v {
                Some(v) => RAMP[(v * (RAMP.len() - 1) as f32).round() as usize] as char,
                None if c.is_ascii() => c,
                None => '#',
            })
        })
        .collect();
    Line::from(text)
}

/// Width of a square cover `rows` tall, with a cell of air on both sides.
pub fn box_width(rows: u16) -> u16 {
    if crate::ui::gfx::graphics_active() {
        let (cw, ch) = crate::ui::gfx::cell_px();
        (rows as usize * ch as usize).div_ceil(cw.max(1) as usize) as u16 + 2
    } else {
        rows * 2 + 2
    }
}

/// A few centred words where a cover would be; the first line is a shade
/// louder than the rest.
fn note(f: &mut ratatui::Frame, area: Rect, lines: &[&str]) {
    let p = Palette::now();
    let w = area.width as usize;
    let rows: Vec<(String, Style)> = lines
        .iter()
        .enumerate()
        .flat_map(|(i, l)| {
            let style = if i == 0 { Style::new().fg(p.accent) } else { p.calm() };
            wrap(l, w).into_iter().map(move |r| (r, style))
        })
        .collect();
    let y = area.y + area.height.saturating_sub(rows.len() as u16) / 2;
    for (i, (text, style)) in rows.iter().enumerate().take(area.height as usize) {
        let x = area.x + area.width.saturating_sub(crate::ui::cells(text) as u16) / 2;
        put(f.buffer_mut(), x, y + i as u16, w, text, *style);
    }
}

/// The cover on its panel, or a word about why there is none.
pub fn draw_art(f: &mut ratatui::Frame, app: &mut App, inner: Rect) {
    if !app.settings.show_art {
        return note(f, inner, &["cover art is off", "o → Cover art turns it on"]);
    }
    if app.audio_status.borrow().now_playing.is_none() {
        return note(f, inner, &["▛▀▀▀▜", "▌ ♪ ▐", "▙▄▄▄▟", "cover art lives here"]);
    }
    draw_cover(f, app, inner);
}

/// The cover itself, as large as fits and centred in `inner`. Asks for a
/// fresh drawing when the track or the space changed.
pub fn draw_cover(f: &mut ratatui::Frame, app: &mut App, inner: Rect) {
    let Some(track) = app.audio_status.borrow().now_playing.clone() else {
        return;
    };
    if inner.width < 4 || inner.height == 0 || !app.settings.show_art {
        return;
    }
    // The palette answer must not wait on an art redraw: switching to the
    // album theme mid-song has to pick up the cover already on screen.
    spawn_album_palette(app, &track);
    app.art_track_id = Some(track.id.clone());

    // Real pixels when the terminal speaks them: the largest square that
    // fits, centred and never cropped; the post-frame pass places it.
    if crate::ui::gfx::graphics_active() && !app.settings.ascii_art {
        let (cw, ch) = crate::ui::gfx::cell_px();
        let side_px =
            (inner.width as usize * cw as usize).min(inner.height as usize * ch as usize);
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
            if crate::ui::artimg::ensure(&track, rect, px) {
                app.gfx.art = Some(rect);
                return;
            }
            return note(f, inner, &[NO_ART[1].trim(), NO_ART[2].trim()]);
        }
    }

    let want = (
        track.id.clone(),
        inner.width.saturating_sub(2).clamp(2, 60),
        inner.height.min(28),
    );
    if app.fx.art_request.as_ref() != Some(&want) {
        spawn_refresh(app, &track, want.1, want.2);
        app.art_cols = want.1;
        app.art_rows = want.2;
        app.fx.art_request = Some(want);
    }

    let state = app.art_state.clone();
    if state.lines.read().is_empty() {
        return note(f, inner, &["· · ·", "drawing artwork"]);
    }
    if state.nothing() {
        return note(f, inner, &[NO_ART[1].trim(), NO_ART[2].trim()]);
    }
    let art = state.art(app.settings.ascii_art);
    let (w, h) = (
        art.iter().map(|l| l.width()).max().unwrap_or(0) as u16,
        art.len() as u16,
    );
    // A cover drawn for another size would lose an edge here. The right one
    // is already on its way; only a tool that ignores sizes gets cropped.
    let settled = state.done.load(Ordering::Acquire) == state.wanted.load(Ordering::Acquire);
    let waiting = state.wanted.load(Ordering::Acquire) > 0 && !settled;
    if (h > inner.height || w > inner.width) && waiting {
        let lines = ["▛▀▀▀▜", "▌ ♪ ▐", "▙▄▄▄▟", "cover art is refitting"];
        return note(f, inner, &lines);
    }
    let x = inner.x + inner.width.saturating_sub(w) / 2;
    let y = inner.y + inner.height.saturating_sub(h) / 2;
    for (i, line) in art.iter().enumerate().take(inner.height as usize) {
        let room = inner.right() - x;
        f.buffer_mut().set_line(x, y + i as u16, line, room);
    }
}

/// Crop every line to the art's shared content box: unpainted lead-in
/// cells (background never set) carry no image, but they do count toward
/// each line's width, so centring would shift the cover to the right.
/// Rows come back at one uniform width.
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
    let mut fg: Option<Color> = None;
    let mut bg: Option<Color> = None;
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
    fg: &mut Option<Color>,
    bg: &mut Option<Color>,
) {
    let nums: Vec<u32> = params.split(';').filter_map(|p| p.parse().ok()).collect();
    let mut i = 0;
    while i < nums.len() {
        match (nums[i], nums.get(i + 1).copied().unwrap_or(0)) {
            // Cut short: nothing sensible can follow.
            (38 | 48, 2) if i + 4 >= nums.len() => break,
            (38, 2) => {
                *fg = Some(Color::Rgb(
                    nums[i + 2] as u8,
                    nums[i + 3] as u8,
                    nums[i + 4] as u8,
                ));
                i += 5;
            }
            (48, 2) => {
                *bg = Some(Color::Rgb(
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
    fg: Option<Color>,
    bg: Option<Color>,
) -> Span<'static> {
    let content = std::mem::take(text);
    let mut style = Style::new();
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

/// Ask the art tool for a cover this big. Only the newest request may
/// deliver, so skipping quickly never leaves an older song's picture.
fn spawn_refresh(app: &App, track: &ting_core::Track, cols: u16, rows: u16) {
    let state = app.art_state.clone();
    let id = track.id.clone();
    let path = art_source(track);
    let art_cli = resolve_art_cli(app);
    let Ok(runtime) = tokio::runtime::Handle::try_current() else {
        return;
    };
    let me = state.wanted.fetch_add(1, Ordering::AcqRel) + 1;
    runtime.spawn(async move {
        let stale = |s: &ArtState| s.wanted.load(Ordering::Acquire) != me;
        // Dragging a window edge asks for dozens of sizes; draw the last.
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        if stale(&state) {
            return;
        }
        let out = match &path {
            None => None,
            Some(path) => tokio::process::Command::new(&art_cli)
                .arg("--path")
                .arg(path)
                .arg("--cols")
                .arg(cols.to_string())
                .arg("--rows")
                .arg(rows.to_string())
                .stdin(std::process::Stdio::null())
                .kill_on_drop(true)
                .output()
                .await
                .ok(),
        };
        if stale(&state) {
            return;
        }
        let drawn: Vec<String> = match out {
            Some(o) if o.status.success() => String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(str::to_string)
                .collect(),
            _ => Vec::new(),
        };
        *state.lines.write() = if drawn.is_empty() {
            NO_ART.map(str::to_string).to_vec()
        } else {
            drawn
        };
        *state.for_track.write() = Some(id);
        state.done.store(me, Ordering::Release);
    });
}

/// Where a track's cover is read from: its own image, else the file.
fn art_source(track: &ting_core::Track) -> Option<String> {
    track
        .art_path
        .clone()
        .or_else(|| track.path.as_ref().map(|p| p.to_string_lossy().to_string()))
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
    let Ok(runtime) = tokio::runtime::Handle::try_current() else {
        return;
    };
    *crate::ui::ALBUM_PALETTE_TRACK.write() = Some(track.id.clone());
    let track_id = track.id.clone();
    let Some(path) = art_source(track) else {
        // No art and no file to read: nothing to derive from, clear the
        // marker so a fresh attempt is possible if art appears.
        *crate::ui::ALBUM_PALETTE_TRACK.write() = None;
        return;
    };
    let cli = resolve_art_cli(app);
    runtime.spawn(async move {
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
        // The song changed while the tool ran: these are the wrong colours.
        if crate::ui::ALBUM_PALETTE_TRACK.read().as_deref() != Some(track_id.as_str()) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broken_escapes_never_panic() {
        for raw in ["\x1b[38;2;1mx", "\x1b[38;2;1;2mx", "\x1b[48;2;1;2;3;38;2mx", "\x1b[", "\x1b[38m"] {
            let _ = ansi_line(raw);
        }
        let l = ansi_line("\x1b[38;2;1;2;3;48;2;4;5;6mx\x1b[0m");
        assert_eq!(l.spans[0].style.fg, Some(Color::Rgb(1, 2, 3)));
        assert_eq!(l.spans[0].style.bg, Some(Color::Rgb(4, 5, 6)));
    }

    #[test]
    fn plain_art_is_plain() {
        let l = shade_line(ansi_line("\x1b[38;2;255;255;255mA\x1b[38;2;0;0;0mB\x1b[0m"));
        assert_eq!(l.to_string(), "@ ");
    }
}

//! Colours, text fitting and small drawing tools every screen shares. All
//! ink is derived from the live theme, so a palette change (or an album
//! palette easing in) carries through the whole interface at once.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// The row for key hints in a frame `h` rows tall: the last one, or the one
/// above it when there is space for a margin.
pub fn foot(h: u16) -> u16 {
    h.saturating_sub(if h >= 28 { 2 } else { 1 })
}

/// `a` at 0, `b` at 1. Colours that are not RGB pass through untouched.
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    match (a, b) {
        (Color::Rgb(r1, g1, b1), Color::Rgb(r2, g2, b2)) => {
            let t = t.clamp(0.0, 1.0);
            let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
            Color::Rgb(m(r1, r2), m(g1, g2), m(b1, b2))
        }
        _ => b,
    }
}

/// The live theme spelled out as everything a screen needs. Read once per
/// draw; cheaper than asking for each cell.
#[derive(Clone, Copy)]
pub struct Palette {
    pub accent: Color,
    pub bright: Color,
    pub deep: Color,
    /// The accent leaned toward its neighbour on the colour wheel: the far
    /// end of every gradient.
    pub shifted: Color,
    pub dim: Color,
    pub faint: Color,
    pub bg: Color,
    /// Primary and secondary text.
    pub ink: Color,
    pub soft: Color,
    /// Text on top of an accent fill.
    pub on_accent: Color,
    /// Dialogs and cards: one step above the page.
    pub surface: Color,
    /// A selected row that does not have the keyboard.
    pub rest: Color,
    /// Where a highlight catches light: white on a dark page, ink on paper.
    pub glint: Color,
    /// A thin line at rest.
    pub line: Color,
    /// A living theme: its scene shows behind everything, so nothing large
    /// may be filled in, and its pigments colour the bars.
    pub scenic: bool,
    ring: [Color; 5],
}

const fn hex(v: u32) -> Color {
    Color::Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// How far apart two colours are for reading, 1 to 21.
pub fn contrast(a: Color, b: Color) -> f32 {
    let light = |c: Color| match c {
        Color::Rgb(r, g, b) => {
            let one = |v: u8| {
                let v = v as f32 / 255.0;
                if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            Some(0.2126 * one(r) + 0.7152 * one(g) + 0.0722 * one(b))
        }
        _ => None,
    };
    match (light(a), light(b)) {
        (Some(a), Some(b)) => (a.max(b) + 0.05) / (a.min(b) + 0.05),
        _ => 21.0,
    }
}

impl Palette {
    pub fn now() -> Self {
        Self::of(*crate::ui::THEME.read())
    }

    pub fn of(t: ting_core::Theme) -> Self {
        let light = t.light();
        let look = crate::ui::scenery::look(t.name);
        let rgb = |(r, g, b): (u8, u8, u8)| Color::Rgb(r, g, b);
        let (accent, dim, bg) = (rgb(t.accent), rgb(t.dim), rgb(t.bg));
        let white = Color::Rgb(255, 255, 255);
        let ink = match look {
            Some(l) => hex(l.ink),
            None if light => mix(Color::Rgb(20, 20, 24), accent, 0.12),
            None => mix(white, accent, 0.08),
        };
        let glint = if light { ink } else { white };
        let (r, g, b) = t.accent;
        let luma = 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32;
        Palette {
            accent,
            bright: mix(accent, glint, 0.35),
            deep: if light { mix(accent, bg, 0.35) } else { mix(Color::Rgb(0, 0, 0), accent, 0.72) },
            shifted: look.map_or(rgb(turn_hue(t.accent, 48.0)), |l| hex(l.pigments[2])),
            dim,
            faint: look.map_or(mix(dim, bg, 0.5), |l| hex(l.quiet)),
            bg,
            ink,
            soft: mix(ink, bg, if light { 0.1 } else { 0.26 }),
            on_accent: if light {
                mix(white, bg, 0.5)
            } else if luma > 110.0 {
                mix(Color::Rgb(8, 8, 12), bg, 0.4)
            } else {
                white
            },
            surface: mix(mix(bg, glint, 0.035), accent, 0.06),
            rest: mix(bg, accent, 0.2),
            glint,
            line: look.map_or(mix(bg, dim, 0.35), |l| hex(l.line)),
            scenic: look.is_some(),
            ring: look.map_or([accent; 5], |l| l.pigments.map(hex)),
        }
    }

    pub fn plain(&self) -> Style {
        Style::new().fg(self.ink)
    }
    pub fn quiet(&self) -> Style {
        Style::new().fg(self.dim)
    }
    /// Quiet text on a lit panel, where the plain dim would sink.
    pub fn calm(&self) -> Style {
        Style::new().fg(mix(self.dim, self.ink, 0.38))
    }
    pub fn strong(&self) -> Style {
        Style::new().fg(self.accent).add_modifier(Modifier::BOLD)
    }
    /// The highlighted row: filled when it has the keyboard, a tint of the
    /// page when the focus is elsewhere, so only one row ever shouts.
    pub fn band(&self, focused: bool) -> Style {
        if focused {
            Style::new()
                .fg(self.on_accent)
                .bg(self.accent)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::new()
                .fg(self.accent)
                .bg(self.rest)
                .add_modifier(Modifier::BOLD)
        }
    }
    /// Across the width, 0..=1: the accent leaning into its neighbour.
    pub fn sweep(&self, t: f32) -> Color {
        if !self.scenic {
            return mix(self.accent, self.shifted, t);
        }
        let at = t.clamp(0.0, 1.0) * 4.0;
        let i = (at as usize).min(3);
        mix(self.ring[i], self.ring[i + 1], at - i as f32)
    }
}

/// Rotate a colour around the wheel by `deg`, keeping how light it is.
fn turn_hue((r, g, b): (u8, u8, u8), deg: f32) -> (u8, u8, u8) {
    let (s, c) = deg.to_radians().sin_cos();
    let (r, g, b) = (r as f32, g as f32, b as f32);
    let m = |a: f32, x: f32, y: f32| (a * r + x * g + y * b).clamp(0.0, 255.0) as u8;
    // The standard luminance-preserving hue rotation matrix.
    (
        m(
            0.213 + c * 0.787 - s * 0.213,
            0.715 - c * 0.715 - s * 0.715,
            0.072 - c * 0.072 + s * 0.928,
        ),
        m(
            0.213 - c * 0.213 + s * 0.143,
            0.715 + c * 0.285 + s * 0.140,
            0.072 - c * 0.072 - s * 0.283,
        ),
        m(
            0.213 - c * 0.213 - s * 0.787,
            0.715 - c * 0.715 + s * 0.715,
            0.072 + c * 0.928 + s * 0.072,
        ),
    )
}

/// Text on an accent fill.
pub fn ON_ACCENT() -> Color {
    Palette::now().on_accent
}
pub fn INK() -> Color {
    Palette::now().ink
}
pub fn SOFT() -> Color {
    Palette::now().soft
}
pub fn SURFACE() -> Color {
    Palette::now().surface
}

/// A raised panel: the same page, one step closer.
pub fn panel(buf: &mut Buffer, area: Rect, p: &Palette) {
    if p.scenic {
        return;
    }
    buf.set_style(area.intersection(buf.area), Style::new().bg(p.surface));
}

/// Light from a point inside `area` (both 0..=1), falling off into the
/// page. It holds still, so a frame of music costs nothing extra to send.
pub fn glow(buf: &mut Buffer, area: Rect, at: (f32, f32), strength: f32, p: &Palette) {
    if p.scenic {
        return;
    }
    let area = area.intersection(buf.area);
    let (w, h) = (area.width.max(2) as f32 - 1.0, area.height.max(2) as f32 - 1.0);
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            let fx = (x - area.x) as f32 / w;
            let dx = fx - at.0;
            // A row is two cells tall, and panels are wide: squash the
            // fall-off so the light looks round.
            let dy = ((y - area.y) as f32 / h - at.1) * (2.0 * h / w).min(0.8);
            let d = (dx * dx + dy * dy).sqrt();
            let lit = strength * (1.0 - d).clamp(0.0, 1.0).powf(1.7);
            buf[(x, y)].bg = mix(p.surface, p.sweep(fx), lit);
        }
    }
}

/// Figures three rows tall, for the numbers a page is about.
pub fn big(text: &str) -> [String; 3] {
    let mut rows = [String::new(), String::new(), String::new()];
    for c in text.chars() {
        let glyph = match c {
            '0' => ["█▀█", "█ █", "▀▀▀"],
            '1' => ["▀█ ", " █ ", "▀▀▀"],
            '2' => ["▀▀█", "█▀▀", "▀▀▀"],
            '3' => ["▀▀█", "▀▀█", "▀▀▀"],
            '4' => ["█ █", "▀▀█", "  ▀"],
            '5' => ["█▀▀", "▀▀█", "▀▀▀"],
            '6' => ["█▀▀", "█▀█", "▀▀▀"],
            '7' => ["▀▀█", "  █", "  ▀"],
            '8' => ["█▀█", "█▀█", "▀▀▀"],
            '9' => ["█▀█", "▀▀█", "▀▀▀"],
            ':' => ["▄", " ", "▀"],
            'h' => ["█  ", "█▀█", "▀ ▀"],
            'm' => ["     ", "█▀█▀█", "▀ ▀ ▀"],
            _ => [" "; 3],
        };
        for (row, part) in rows.iter_mut().zip(glyph) {
            row.push_str(part);
            row.push(' ');
        }
    }
    rows
}

/// Cells `s` takes on screen; wide glyphs count twice.
pub fn cells(s: &str) -> usize {
    s.width()
}

/// Cut to `max` cells, ending in an ellipsis when something was lost.
pub fn fit(s: &str, max: usize) -> String {
    if cells(s) <= max {
        return s.to_string();
    }
    let mut out = String::new();
    let mut used = 0;
    for c in s.chars() {
        let w = c.width().unwrap_or(0);
        if used + w + 1 > max {
            break;
        }
        out.push(c);
        used += w;
    }
    if max == 0 {
        return String::new();
    }
    out.truncate(out.trim_end().len());
    out.push('…');
    out
}

/// Exactly `w` cells: cut or padded. Columns stay straight whatever
/// script the text is in. Blank text shows as a dash.
pub fn column(s: &str, w: usize) -> String {
    let mut out = fit(if s.trim().is_empty() { "—" } else { s }, w);
    out.push_str(&" ".repeat(w.saturating_sub(cells(&out))));
    out
}

/// Break into rows of at most `max` cells, between words where possible.
pub fn wrap(s: &str, max: usize) -> Vec<String> {
    let max = max.max(1);
    let mut rows = Vec::new();
    let mut row = String::new();
    for word in s.split_whitespace() {
        if !row.is_empty() && cells(&row) + 1 + cells(word) > max {
            rows.push(std::mem::take(&mut row));
        }
        if !row.is_empty() {
            row.push(' ');
        }
        // A word (or a script without spaces) wider than the row breaks.
        for c in word.chars() {
            if cells(&row) + c.width().unwrap_or(0) > max {
                rows.push(std::mem::take(&mut row));
            }
            row.push(c);
        }
    }
    if !row.is_empty() || rows.is_empty() {
        rows.push(row);
    }
    rows
}

/// Write one line at (x, y) in at most `max` cells; returns the next x.
pub fn put(buf: &mut Buffer, x: u16, y: u16, max: usize, s: &str, style: Style) -> u16 {
    if y < buf.area.top() || y >= buf.area.bottom() || x >= buf.area.right() || max == 0 {
        return x;
    }
    buf.set_stringn(x, y, s, max, style).0
}

/// A slim thumb along the right edge of a list that is longer than its room.
pub fn scrollbar(buf: &mut Buffer, area: Rect, top: usize, len: usize, p: &Palette) {
    let room = area.height as usize;
    if room == 0 || len <= room || area.width == 0 {
        return;
    }
    let thumb = (room * room / len).clamp(1, room);
    let at = top * (room - thumb) / (len - room);
    for i in 0..room {
        let on = i >= at && i < at + thumb;
        let cell = &mut buf[(area.right() - 1, area.y + i as u16)];
        cell.set_symbol(if on { "▐" } else { "│" });
        cell.set_style(Style::new().fg(if on { p.dim } else { p.rest }));
    }
}

/// Lower eighth blocks, empty to full.
pub const EIGHTHS: [&str; 9] = [" ", "▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];

/// The part of a bar `h` rows tall that falls in the cell `up` rows above
/// its base, in eighths.
pub fn eighths(h: f32, up: usize) -> usize {
    ((h - up as f32) * 8.0).round().clamp(0.0, 8.0) as usize
}

/// A canvas of braille dots, two across and four down per cell: enough
/// resolution for a line to look like a line.
pub struct Dots {
    cols: usize,
    rows: usize,
    bits: Vec<u8>,
}

impl Dots {
    pub fn new(cols: usize, rows: usize) -> Self {
        Dots {
            cols,
            rows,
            bits: vec![0; cols * rows],
        }
    }
    pub fn width(&self) -> usize {
        self.cols * 2
    }
    pub fn height(&self) -> usize {
        self.rows * 4
    }
    pub fn set(&mut self, x: usize, y: usize) {
        if x < self.width() && y < self.height() {
            const BIT: [[u8; 2]; 4] = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];
            self.bits[y / 4 * self.cols + x / 2] |= BIT[y % 4][x % 2];
        }
    }
    /// A joined-up line through one height per dot column, 0 at the top and
    /// 1 at the bottom.
    pub fn trace(&mut self, y_at: impl Fn(f32) -> f32) {
        let (w, h) = (self.width(), self.height());
        if w < 2 || h == 0 {
            return;
        }
        let row = |x: usize| {
            let v = y_at(x as f32 / (w - 1) as f32).clamp(0.0, 1.0);
            (v * (h - 1) as f32).round() as usize
        };
        let mut prev = row(0);
        for x in 0..w {
            let y = row(x);
            // Fill the step between neighbours, half from either side.
            let (a, b) = if y > prev { (prev + 1, y) } else { (y, prev.max(y + 1) - 1) };
            for yy in a.min(y)..=b.max(y) {
                self.set(x, yy);
            }
            prev = y;
        }
    }
    pub fn paint(&self, buf: &mut Buffer, area: Rect, ink: impl Fn(usize, usize) -> Color) {
        for r in 0..self.rows.min(area.height as usize) {
            for c in 0..self.cols.min(area.width as usize) {
                let bits = self.bits[r * self.cols + c];
                if bits != 0 {
                    let ch = char::from_u32(0x2800 + bits as u32).unwrap_or(' ');
                    let cell = &mut buf[(area.x + c as u16, area.y + r as u16)];
                    cell.set_char(ch).set_fg(ink(c, r));
                }
            }
        }
    }
}

/// Read a band array at `x` (0..=1), smoothly between bands, so any number
/// of bars can be drawn without steps between neighbours.
pub fn sample(bands: &[f32], x: f32) -> f32 {
    if bands.is_empty() {
        return 0.0;
    }
    let at = x.clamp(0.0, 1.0) * (bands.len() - 1) as f32;
    let i = at as usize;
    let j = (i + 1).min(bands.len() - 1);
    let t = at - i as f32;
    let t = t * t * (3.0 - 2.0 * t);
    bands[i] + (bands[j] - bands[i]) * t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_hold_their_width_in_every_script() {
        for s in ["short", "a title that goes on for a while", "夜に駆ける 夜に駆ける", ""] {
            assert_eq!(cells(&column(s, 14)), 14, "{s:?}");
        }
        assert_eq!(fit("hello", 5), "hello");
        assert_eq!(fit("hello there", 8), "hello t…");
        assert_eq!(fit("anything", 0), "");
    }

    #[test]
    fn wrapping_loses_no_words_and_fits() {
        let rows = wrap("Midnight Station — the longest title we ship", 14);
        assert!(rows.iter().all(|r| cells(r) <= 14), "{rows:?}");
        assert_eq!(rows.join(" "), "Midnight Station — the longest title we ship");
        assert!(wrap("夜に駆ける夜に駆ける", 7).iter().all(|r| cells(r) <= 7));
        assert_eq!(wrap("", 5), [""]);
    }

    #[test]
    fn selected_rows_stay_readable_on_every_theme() {
        for t in ting_core::THEMES {
            let p = Palette::of(*t);
            let reads = contrast(p.on_accent, p.accent);
            assert!(reads >= 4.5, "{}: {reads}", t.name);
            let reads = contrast(p.accent, p.rest);
            assert!(reads >= 3.0, "{} at rest: {reads}", t.name);
        }
    }

    #[test]
    fn a_trace_has_no_gaps() {
        let mut d = Dots::new(20, 4);
        d.trace(|x| if x < 0.5 { 0.0 } else { 1.0 });
        for x in 0..20 {
            let col = (0..4).fold(0u8, |a, r| a | d.bits[r * 20 + x]);
            assert_ne!(col, 0, "column {x} is empty");
        }
        let tall = (0..20).any(|x| (0..4).all(|r| d.bits[r * 20 + x] != 0));
        assert!(tall, "the jump is drawn as a vertical stroke");
    }
}

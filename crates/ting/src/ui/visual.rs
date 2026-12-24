//! Everything that moves with the music: the strip under the player, the
//! Visual tab and the full-screen show all draw from here, so a style looks
//! the same wherever it appears.

use crate::app::App;
use crate::audio::AudioStatus;
use crate::ui::fx::{glide, step_bars, Hit};
use crate::ui::look::{eighths, mix, put, sample, Dots, Palette, EIGHTHS};
use crate::ui::VisualizerKind;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};

/// Two cells of bar, one of air.
const STRIDE: usize = 3;

/// The full-size styles, in the order `V` walks them.
pub const STYLES: [&str; 4] = ["filled", "bars", "mirrored", "wave"];

/// The style `step` places after `current`, wrapping either way.
pub fn style_after(current: &str, step: isize) -> &'static str {
    let at = STYLES.iter().position(|s| *s == current).unwrap_or(0) as isize;
    STYLES[(at + step).rem_euclid(STYLES.len() as isize) as usize]
}

/// Playing with nowhere to be heard and nothing measured yet: the picture
/// falls back to a plausible shape instead of an empty field.
fn unmeasured(s: &AudioStatus) -> bool {
    s.now_playing.is_some() && s.playing && !s.audible && s.spectrum.iter().all(|b| *b == 0.0)
}

/// How tall the picture stands at `x`, 0..=1 from bass to treble.
fn level(s: &AudioStatus, gain: f32, x: f32) -> f32 {
    if unmeasured(s) {
        let ripple = (x * 41.0).sin() * 0.05 + (x * 17.0 + 1.3).cos() * 0.05;
        return (0.34 + 0.62 * (-x * 5.5).exp() + ripple * x.sqrt()).clamp(0.3, 1.0);
    }
    if !s.playing {
        return idle(x);
    }
    // Bands arrive in decibels: drop the noise floor, open up the rest.
    let v = ((sample(&s.spectrum, x) - 0.12) / 0.78).clamp(0.0, 1.0);
    (v.powf(1.35) * gain).min(1.0)
}

/// Low, still hills while nothing plays.
fn idle(x: f32) -> f32 {
    0.05 + 0.05 * ((x * 19.0).sin() * (x * 7.0 + 0.6).cos() + 1.0) * 0.5
}

/// Follow the loudness of the material slowly, so quiet and loud masters
/// both fill the field without single hits pumping it.
fn follow_gain(app: &mut App, s: &AudioStatus, dt: f32) -> f32 {
    if s.playing && !unmeasured(s) {
        let top = s.spectrum.iter().copied().fold(0.0f32, f32::max);
        let top = ((top - 0.12) / 0.78).clamp(0.0, 1.0).powf(1.35);
        let want = (0.94 / top.max(0.42)).clamp(0.9, 2.2);
        let g = app.fx.gain;
        app.fx.gain = if g == 0.0 {
            want
        } else {
            glide(g, want, dt, if want < g { 0.12 } else { 1.6 })
        };
    }
    app.fx.gain.max(0.9)
}

/// Frame time, with a sane value for a screen drawn on its own.
fn step_secs(app: &App) -> f32 {
    if app.fx.dt > 0.0 {
        app.fx.dt
    } else {
        1.0 / 60.0
    }
}

/// Ink for a point `x` across and `h` up: the accent leans into its
/// neighbour from left to right, deep at the foot and lit at the top.
fn ink(p: &Palette, gradient: bool, x: f32, h: f32) -> Color {
    if !gradient {
        return p.accent;
    }
    let base = p.sweep(x);
    if h < 0.5 {
        mix(p.bg, base, 0.5 + h)
    } else {
        mix(base, p.glint, (h - 0.5) * 0.7)
    }
}

/// Move the big field's bars toward the music.
fn step_field(app: &mut App, s: &AudioStatus, n: usize) {
    let dt = step_secs(app);
    let gain = follow_gain(app, s, dt);
    let snap = app.settings.reduced_motion;
    step_bars(&mut app.viz_levels, &mut app.viz_peaks, n, dt, snap, |i| {
        level(s, gain, i as f32 / (n.max(2) - 1) as f32)
    });
    // Once the music stops the bars still have to come to rest.
    app.fx.moving |= !s.playing
        && app
            .viz_peaks
            .iter()
            .enumerate()
            .any(|(i, peak)| peak - idle(i as f32 / (n.max(2) - 1) as f32) > 0.02);
}

/// How many bars a field of `cols` cells holds.
fn bars_in(cols: usize) -> usize {
    ((cols + 1) / STRIDE).max(1)
}

/// Where bar `b` of `n` sits in `cols` cells: its left cell and width.
/// Leftover cells are shared out along the field, so it ends flush without
/// a clipped bar at the edge.
fn slot(b: usize, n: usize, cols: usize) -> (usize, usize) {
    let at = |b: usize| b * (cols + 1) / n;
    (at(b), at(b + 1) - at(b) - 1)
}

/// The full-size picture for the current family and style.
pub fn draw_pane(f: &mut ratatui::Frame, app: &mut App, s: &AudioStatus, area: Rect) {
    app.viz_rect = Some(area);
    app.fx.hit(area, Hit::VizStyle);
    if area.width < 4 || area.height == 0 {
        return;
    }
    let p = Palette::now();
    let buf = f.buffer_mut();
    match app.visualizer {
        VisualizerKind::Spectrum => match app.settings.viz_style.as_str() {
            "bars" => leds(buf, app, s, area, &p),
            "mirrored" => mirrored(buf, app, s, area, &p),
            "wave" => ribbons(buf, app, s, area, &p),
            _ => filled(buf, app, s, area, &p),
        },
        VisualizerKind::Waveform => loudness(buf, app, s, area, &p),
        VisualizerKind::Oscilloscope => {
            scope(s).paint_into(buf, area, |x| ink(&p, true, x, 0.55))
        }
    }
}

/// Solid bars with sub-cell tops and caps that hang behind them.
fn filled(buf: &mut Buffer, app: &mut App, s: &AudioStatus, area: Rect, p: &Palette) {
    let (cols, rows) = (area.width as usize, area.height as usize);
    let n = bars_in(cols);
    step_field(app, s, n);
    let gradient = app.settings.viz_gradient;
    // One row stays free on top for the caps.
    let scale = rows.saturating_sub(1).max(1) as f32;
    let cap_ink = mix(p.bright, p.glint, 0.45);
    for b in 0..n {
        let x = b as f32 / (n.max(2) - 1) as f32;
        let h = (app.viz_levels[b] * scale).max(0.125);
        let peak = app.viz_peaks[b];
        let cap = (h.ceil() as usize).max((peak * scale).round() as usize);
        let (x0, w) = slot(b, n, cols);
        for up in 0..rows {
            let y = area.bottom() - 1 - up as u16;
            let e = eighths(h, up);
            let (sym, fg) = if e > 0 {
                (EIGHTHS[e], ink(p, gradient, x, up as f32 / scale))
            } else if up == cap && peak > 0.12 {
                ("▔", cap_ink)
            } else {
                continue;
            };
            for c in 0..w {
                // The right edge of each bar catches a little light.
                let fg = if gradient && c + 1 == w && e > 0 {
                    mix(fg, p.glint, 0.16)
                } else {
                    fg
                };
                buf[(area.x + (x0 + c) as u16, y)].set_symbol(sym).set_fg(fg);
            }
        }
    }
}

/// A wall of little lamps, lit from the bottom.
fn leds(buf: &mut Buffer, app: &mut App, s: &AudioStatus, area: Rect, p: &Palette) {
    let (cols, rows) = (area.width as usize, area.height as usize);
    let n = bars_in(cols);
    step_field(app, s, n);
    let off = mix(p.bg, p.dim, 0.18);
    for b in 0..n {
        let x = b as f32 / (n.max(2) - 1) as f32;
        let lit = app.viz_levels[b] * rows as f32;
        let peak = (app.viz_peaks[b] * rows as f32) as usize;
        let (x0, w) = slot(b, n, cols);
        for up in 0..rows {
            // A lamp warms up rather than snapping on.
            let on = (lit - up as f32).clamp(0.0, 1.0);
            let hot = ink(p, app.settings.viz_gradient, x, up as f32 / rows as f32);
            let fg = if up == peak && peak > 0 {
                p.bright
            } else {
                mix(off, hot, on)
            };
            for c in 0..w {
                buf[(area.x + (x0 + c) as u16, area.bottom() - 1 - up as u16)]
                    .set_symbol("▄")
                    .set_fg(fg);
            }
        }
    }
}

/// One column growing both ways from the middle; the lower half is a
/// slightly shorter, dimmer reflection.
fn both_ways(buf: &mut Buffer, area: Rect, x: u16, h: f32, p: &Palette, ink: impl Fn(f32) -> Color) {
    let up_rows = area.height / 2;
    let mid = area.y + up_rows;
    for up in 0..up_rows {
        let e = eighths((h * up_rows as f32).max(0.125), up as usize);
        if e > 0 {
            buf[(x, mid - 1 - up)]
                .set_symbol(EIGHTHS[e])
                .set_fg(ink(up as f32 / up_rows as f32));
        }
    }
    let down_rows = area.height - up_rows;
    for down in 0..down_rows {
        let e = eighths(h * 0.8 * up_rows as f32, down as usize);
        let fg = mix(ink(down as f32 / up_rows.max(1) as f32), p.bg, 0.45);
        let cell = &mut buf[(x, mid + down)];
        // There are no blocks that hang from the top of a cell, so the
        // gap below the fill is what gets drawn.
        match e {
            0 => {}
            8 => {
                cell.set_symbol("█").set_fg(fg);
            }
            e => {
                cell.set_symbol(EIGHTHS[8 - e]).set_fg(p.bg).set_bg(fg);
            }
        }
    }
}

fn mirrored(buf: &mut Buffer, app: &mut App, s: &AudioStatus, area: Rect, p: &Palette) {
    let cols = area.width as usize;
    let n = bars_in(cols);
    step_field(app, s, n);
    let gradient = app.settings.viz_gradient;
    for (b, level) in app.viz_levels.iter().enumerate().take(n) {
        let x = b as f32 / (n.max(2) - 1) as f32;
        let (x0, w) = slot(b, n, cols);
        for c in 0..w {
            let at = area.x + (x0 + c) as u16;
            both_ways(buf, area, at, *level, p, |h| ink(p, gradient, x, h));
        }
    }
}

/// Three slow ribbons, one each for bass, middle and treble.
fn ribbons(buf: &mut Buffer, app: &mut App, s: &AudioStatus, area: Rect, p: &Palette) {
    step_field(app, s, 3);
    let t = app.fx.clock();
    for k in (0..3).rev() {
        let amp = 0.08 + app.viz_levels[k] * 0.4;
        let (turns, speed) = ([1.3, 2.1, 3.4][k], [0.9, 1.4, 2.1][k]);
        let mut dots = Dots::new(area.width as usize, area.height as usize);
        dots.trace(|x| {
            // Pinned at both ends, so the ribbon belongs to its frame.
            let swell = (x * std::f32::consts::PI).sin().max(0.0).sqrt();
            let a = x * turns * std::f32::consts::TAU + t * speed + k as f32 * 1.9;
            0.5 + (a.sin() + 0.35 * (a * 1.7 - t).sin()) * 0.74 * amp * swell
        });
        let fade = 0.62 - k as f32 * 0.14;
        dots.paint_into(buf, area, |x| {
            ink(p, true, (x + k as f32 * 0.35).min(1.0), fade)
        });
    }
}

/// How loud the music has been over the last few seconds, newest at right.
fn loudness(buf: &mut Buffer, app: &mut App, s: &AudioStatus, area: Rect, p: &Palette) {
    if app.settings.reduced_motion {
        return mirrored(buf, app, s, area, p);
    }
    let cols = area.width as usize;
    let trail = trail(app, s, cols);
    for (c, v) in trail.iter().enumerate() {
        let x = c as f32 / (cols.max(2) - 1) as f32;
        // Older sound sinks into the page.
        let age = 0.35 + 0.65 * x;
        both_ways(buf, area, area.x + c as u16, *v, p, |h| {
            mix(p.bg, ink(p, true, x, h), age)
        });
    }
}

/// The last `n` loudness samples, padded on the left with quiet.
fn trail(app: &mut App, s: &AudioStatus, n: usize) -> Vec<f32> {
    if unmeasured(s) && app.fx.loud.is_empty() {
        return (0..n)
            .map(|i| {
                let x = i as f32 * 0.21;
                0.35 + 0.3 * x.sin().abs() + 0.25 * (x * 0.37).cos().abs()
            })
            .collect();
    }
    let dt = step_secs(app);
    let gain = follow_gain(app, s, dt);
    let now = s.playing.then(|| {
        // Weighted to the low end, where the beat is.
        let v = |x: f32| level(s, gain, x);
        (v(0.06) * 0.4 + v(0.16) * 0.3 + v(0.4) * 0.2 + v(0.7) * 0.1).clamp(0.0, 1.0)
    });
    let kept = app.fx.trail(now, 512);
    let have = kept.len().min(n);
    let mut out = vec![0.0; n - have];
    out.extend_from_slice(&kept[kept.len() - have..]);
    out
}

/// The sound itself, a few milliseconds of it.
fn scope(s: &AudioStatus) -> impl Trace + '_ {
    let top = s.scope.iter().fold(0.0f32, |a, v| a.max(v.abs()));
    let synthetic = unmeasured(s);
    let gain = 0.46 / top.max(0.22);
    move |x: f32| {
        if s.scope.len() > 1 {
            let at = x * (s.scope.len() - 1) as f32;
            let i = at as usize;
            let j = (i + 1).min(s.scope.len() - 1);
            0.5 - (s.scope[i] + (s.scope[j] - s.scope[i]) * (at - i as f32)) * gain
        } else if synthetic {
            let a = x * std::f32::consts::TAU * 3.0;
            0.5 - (a.sin() + (a * 4.3).sin() * 0.2) * 0.36
        } else {
            0.5
        }
    }
}

/// A line described by its height at every point across.
trait Trace: Fn(f32) -> f32 + Sized {
    fn paint_into(&self, buf: &mut Buffer, area: Rect, ink: impl Fn(f32) -> Color) {
        let mut dots = Dots::new(area.width as usize, area.height as usize);
        dots.trace(self);
        dots.paint_into(buf, area, ink);
    }
}
impl<F: Fn(f32) -> f32> Trace for F {}

impl Dots {
    /// Paint with ink that only varies across.
    fn paint_into(&self, buf: &mut Buffer, area: Rect, ink: impl Fn(f32) -> Color) {
        let w = (area.width.max(2) - 1) as f32;
        self.paint(buf, area, |c, _| ink(c as f32 / w));
    }
}

/// The slim strip under the player: a labelled rule, then the picture.
pub fn draw_strip(f: &mut ratatui::Frame, app: &mut App, s: &AudioStatus, area: Rect) {
    if area.width < 4 || area.height < 2 {
        return;
    }
    let p = Palette::now();
    app.viz_rect = Some(area);
    app.fx.hit(area, Hit::VizStyle);
    let buf = f.buffer_mut();
    rule(buf, area, app.visualizer.label(), "c style · v hide", &p);
    let body = Rect::new(area.x, area.y + 1, area.width, area.height - 1);
    let cols = body.width as usize;
    let dt = step_secs(app);
    match app.visualizer {
        VisualizerKind::Spectrum => {
            let n = bars_in(cols);
            let gain = follow_gain(app, s, dt);
            let snap = app.settings.reduced_motion;
            app.fx.strip.step(n, dt, snap, |i| {
                level(s, gain, i as f32 / (n.max(2) - 1) as f32)
            });
            let rows = body.height as f32;
            for b in 0..n {
                let x = b as f32 / (n.max(2) - 1) as f32;
                let v = app.fx.strip.levels[b];
                app.fx.moving |= !s.playing && v - idle(x) > 0.02;
                let h = (v * rows).max(0.125);
                let (x0, w) = slot(b, n, cols);
                for up in 0..body.height {
                    let e = eighths(h, up as usize);
                    if e == 0 {
                        break;
                    }
                    let fg = if s.playing {
                        ink(&p, app.settings.viz_gradient, x, 0.2 + 0.7 * up as f32 / rows)
                    } else {
                        p.faint
                    };
                    for c in 0..w {
                        buf[(body.x + (x0 + c) as u16, body.bottom() - 1 - up)]
                            .set_symbol(EIGHTHS[e])
                            .set_fg(fg);
                    }
                }
            }
        }
        VisualizerKind::Waveform => {
            let mut dots = Dots::new(cols, body.height as usize);
            let half = dots.height() as f32 / 2.0;
            for (x, v) in trail(app, s, cols * 2).iter().enumerate() {
                // Always at least a line, so the strip never has holes.
                let reach = (v * half).round() as usize;
                let mid = half as usize;
                for y in mid.saturating_sub(reach.max(1))..mid + reach {
                    dots.set(x, y);
                }
            }
            dots.paint_into(buf, body, |x| {
                mix(p.bg, ink(&p, true, x, 0.5), 0.35 + 0.65 * x)
            });
        }
        VisualizerKind::Oscilloscope => scope(s).paint_into(buf, body, |x| {
            if s.playing {
                ink(&p, true, x, 0.55)
            } else {
                p.faint
            }
        }),
    }
}

/// `SPECTRUM ────────── c style · v hide`
pub fn rule(buf: &mut Buffer, area: Rect, label: &str, note: &str, p: &Palette) {
    // Drawn relative to whatever it lies on, so it reads the same on the
    // page and on a lit panel.
    let lit = buf[(area.x, area.y)].bg != p.bg && buf[(area.x, area.y)].bg != Color::Reset;
    let label_ink = if lit { p.calm() } else { p.quiet() };
    let mut x = put(buf, area.x, area.y, area.width as usize, label, label_ink);
    let note_w = crate::ui::look::cells(note) as u16;
    let show_note = area.width >= note_w + 34;
    let end = area.right() - if show_note { note_w + 1 } else { 0 };
    x += 1;
    while x < end {
        let under = if lit { buf[(x, area.y)].bg } else { p.bg };
        x = put(buf, x, area.y, 1, "─", Style::new().fg(mix(under, p.dim, 0.35)));
    }
    if show_note {
        let faint = if lit { p.calm() } else { Style::new().fg(p.faint) };
        put(buf, end + 1, area.y, note_w as usize, note, faint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_fill_the_field_exactly() {
        for cols in 4..200usize {
            let n = bars_in(cols);
            let (x, w) = slot(n - 1, n, cols);
            assert_eq!(x + w, cols, "{cols} cells");
            assert!((0..n).all(|b| (2..=4).contains(&slot(b, n, cols).1)));
            assert!(w >= 2);
        }
    }

    #[test]
    fn styles_cycle_both_ways() {
        assert_eq!(style_after("filled", 1), "bars");
        assert_eq!(style_after("filled", -1), "wave");
        assert_eq!(style_after("no such style", 1), "bars");
    }

    #[test]
    fn a_paused_track_shows_a_calm_field() {
        let s = AudioStatus::default();
        for i in 0..50 {
            let v = level(&s, 2.0, i as f32 / 49.0);
            assert!((0.0..0.15).contains(&v), "{v}");
        }
    }
}

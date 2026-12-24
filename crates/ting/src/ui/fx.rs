//! What the interface remembers between frames: the clock every animation
//! runs on, smoothed levels, scroll offsets, cached lists and the map of
//! what can be clicked. Everything moves by elapsed time and never by frame
//! count, so motion looks the same at 60 fps and on a slow terminal.

use crate::app::{SidebarSection, Tab, View};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use std::time::Instant;
use ting_core::Track;

/// Something on screen that answers to the mouse.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Tab(Tab),
    SearchBox,
    LiveRow(usize),
    SideRow(usize),
    Section(SidebarSection),
    QueueRow(usize),
    DetailRow(usize),
    DiscoverRow(usize),
    SettingRow(usize),
    PaletteRow(usize),
    SearchRow(usize),
    DeviceRow(usize),
    PlaylistRow(usize),
    HomePill(usize),
    /// A screen named in the top bar.
    Go(crate::app::View),
    /// A lyric line, by the second it starts at.
    Lyric(f64),
    /// The progress line: position on it is position in the track.
    Seek,
    Volume,
    Prev,
    PlayPause,
    Next,
    VizStyle,
    /// Swallows clicks: an open dialog's own surface.
    Panel,
}

/// Lyrics of the current track, read and parsed once.
#[derive(Default)]
pub struct Lyrics {
    pub track: String,
    /// Read from the file or its sidecar, as opposed to looked up online.
    pub from_file: bool,
    pub timed: Vec<(f64, String)>,
    pub plain: Vec<String>,
}

/// A row of the first tab's list, owned so it outlives the library lock.
#[derive(Clone)]
pub enum LiveRow {
    Local(Track),
    Remote(crate::search::Song),
}

/// Smoothed bar heights and the caps that fall behind them.
#[derive(Default)]
pub struct Bars {
    pub levels: Vec<f32>,
    pub peaks: Vec<f32>,
}

impl Bars {
    /// Move every bar toward `want(i)`: quick up, gentle down. A fresh set
    /// (first frame, resized window) starts where it belongs.
    pub fn step(&mut self, n: usize, dt: f32, snap: bool, want: impl Fn(usize) -> f32) {
        step_bars(&mut self.levels, &mut self.peaks, n, dt, snap, want);
    }
}

pub fn step_bars(
    levels: &mut Vec<f32>,
    peaks: &mut Vec<f32>,
    n: usize,
    dt: f32,
    snap: bool,
    want: impl Fn(usize) -> f32,
) {
    let snap = snap || levels.len() != n || peaks.len() != n;
    levels.resize(n, 0.0);
    peaks.resize(n, 0.0);
    for i in 0..n {
        let to = want(i).clamp(0.0, 1.0);
        let now = levels[i];
        levels[i] = if snap {
            to
        } else {
            glide(now, to, dt, if to > now { 0.045 } else { 0.18 })
        };
        // Caps fall at a steady half screen a second.
        peaks[i] = if snap {
            levels[i]
        } else {
            (peaks[i] - 0.5 * dt).max(levels[i])
        };
    }
}

/// Exponential approach: `tau` seconds closes about two thirds of the gap,
/// however many frames that takes.
pub fn glide(from: f32, to: f32, dt: f32, tau: f32) -> f32 {
    from + (to - from) * (1.0 - (-dt / tau.max(1e-4)).exp())
}

/// Ease-out: fast start, soft landing.
pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// Everything a sidebar list depends on; unchanged means still valid.
#[derive(Clone, PartialEq)]
pub struct ListKey {
    pub version: u64,
    pub len: usize,
    pub sort: ting_core::SortMode,
    pub section: SidebarSection,
    pub artist: Option<String>,
    pub album: Option<String>,
    /// Total plays: the "top" lists reorder when it moves.
    pub plays: u64,
}

#[derive(Clone, PartialEq, Default)]
pub struct LiveKey {
    pub query: String,
    pub version: u64,
    pub counts: [usize; 4],
    pub edges: [Option<String>; 2],
}

/// Searchable text for the whole library, rebuilt only when it changes.
#[derive(Default)]
pub struct SearchIndex {
    pub key: Option<(u64, usize)>,
    pub tracks: Vec<String>,
    pub albums: Vec<String>,
    pub artists: Vec<String>,
}

#[derive(Default)]
pub struct Fx {
    /// Set by the real event loop. Transitions only run there; a single
    /// drawn frame always shows the finished state.
    pub live: bool,
    pub reduced: bool,
    start: Option<Instant>,
    last: Option<Instant>,
    /// Seconds since the previous frame, and since the first one.
    pub dt: f32,
    pub time: f32,
    /// Something is still on its way: keep drawing at full rate.
    pub moving: bool,

    seen_view: Option<View>,
    seen_tab: Option<Tab>,
    view_at: f32,
    tab_at: f32,

    /// Highlights that just moved on: which list, which row, and when.
    glows: Vec<(&'static str, usize, f32)>,
    marks: std::collections::HashMap<&'static str, usize>,
    song: Option<String>,
    pub world: crate::ui::scenery::World,
    song_at: f32,

    pub strip: Bars,
    /// Loudness, newest last, sampled at a steady rate: the waveform.
    pub loud: Vec<f32>,
    loud_at: f32,
    /// Slow gain so quiet and loud masters both fill the bars.
    pub gain: f32,
    /// Position shown on the progress line; glides after a jump.
    pub seek_shown: f64,
    seek_track: Option<String>,
    /// Where the pointer is dragging the playhead to, 0..=1.
    pub scrub: Option<f64>,
    /// What the pointer pressed and still holds: the progress or volume bar.
    pub drag: Option<(Rect, Hit)>,
    /// The volume last asked for, until the engine reports it back.
    pub volume: Option<(f32, Instant)>,
    /// Terminal size at the last frame.
    pub screen: (u16, u16),
    /// Highlighted row on the discover screen.
    pub pick: usize,

    pub side_top: usize,
    /// First visible row of the live results.
    pub live_top: usize,
    pub queue_top: usize,
    pub detail_top: usize,

    pub hits: Vec<(Rect, Hit)>,
    pub lyrics: Lyrics,
    pub list_key: Option<ListKey>,
    pub live_key: Option<LiveKey>,
    pub live_rows: Vec<LiveRow>,
    pub index: SearchIndex,
    /// The search box text the results on screen belong to.
    pub searched: Option<(String, u64, usize)>,
    heard_key: (usize, u64),
    pub heard: std::collections::HashMap<String, u64>,
    /// What the art panel last asked for: track, columns, rows.
    pub art_request: Option<(String, u16, u16)>,
    /// The newest engine notice already shown.
    pub notice: u64,
    /// Highest library count seen, to tell "new music" from a plain rescan.
    pub quiet_rescan: bool,
}

impl Fx {
    /// For the real event loop: transitions switched on.
    pub fn live() -> Self {
        Fx {
            live: true,
            ..Default::default()
        }
    }

    /// Start a frame: advance the clock and forget last frame's targets.
    pub fn begin(&mut self, view: View, tab: Tab, reduced: bool) {
        let now = Instant::now();
        let start = *self.start.get_or_insert(now);
        // A long pause (or a debugger) must not make everything leap.
        self.dt = self
            .last
            .map_or(1.0 / 60.0, |l| (now - l).as_secs_f32())
            .clamp(0.0005, 0.1);
        self.last = Some(now);
        self.time = (now - start).as_secs_f32();
        self.reduced = reduced;
        self.moving = false;
        self.hits.clear();
        if self.seen_view != Some(view) {
            // Nothing to fade from on the very first frame.
            self.view_at = if self.seen_view.is_some() { self.time } else { f32::MIN };
            self.seen_view = Some(view);
            self.seen_tab = Some(tab);
        } else if self.seen_tab != Some(tab) {
            self.tab_at = self.time;
            self.seen_tab = Some(tab);
        }
    }

    /// Animation clock for drifting shapes: frozen under reduced motion.
    pub fn clock(&self) -> f32 {
        if self.reduced {
            0.0
        } else {
            self.time
        }
    }

    fn fade(&mut self, since: f32, secs: f32) -> f32 {
        if !self.live || self.reduced {
            return 1.0;
        }
        let t = (self.time - since) / secs;
        if t < 1.0 {
            self.moving = true;
        }
        ease_out(t)
    }

    /// 0..=1 as a newly opened screen comes up.
    pub fn view_fade(&mut self) -> f32 {
        self.fade(self.view_at, 0.18)
    }

    /// 0..=1 as a newly chosen tab comes up.
    pub fn tab_fade(&mut self) -> f32 {
        self.fade(self.tab_at, 0.14)
    }

    /// 0..=1 as the words about a new song come up.
    pub fn song_fade(&mut self, track: Option<&str>) -> f32 {
        if self.song.as_deref() != track {
            // Nothing to fade from when the first song of the day starts.
            self.song_at = if self.song.is_some() { self.time } else { f32::MIN };
            self.song = track.map(str::to_string);
        }
        self.fade(self.song_at, 0.32)
    }

    /// Let the row a highlight just left cool down instead of going dark at
    /// once, so the eye can follow it. `area` holds one row per line from
    /// `top` on.
    pub fn afterglow(
        &mut self,
        buf: &mut Buffer,
        list: &'static str,
        sel: usize,
        top: usize,
        area: Rect,
        p: &crate::ui::look::Palette,
    ) {
        const SECS: f32 = 0.16;
        let before = self.marks.insert(list, sel);
        if !self.live || self.reduced {
            return;
        }
        let now = self.time;
        self.glows.retain(|(_, _, at)| now - at < SECS);
        if let Some(old) = before.filter(|old| *old != sel) {
            self.glows.push((list, old, now));
        }
        self.moving |= !self.glows.is_empty();
        for (_, row, at) in self.glows.iter().filter(|(l, row, _)| *l == list && *row != sel) {
            if *row < top || *row - top >= area.height as usize {
                continue;
            }
            let left = 1.0 - (now - at) / SECS;
            let y = area.y + (*row - top) as u16;
            for x in area.left()..area.right() {
                let cell = &mut buf[(x, y)];
                cell.bg = crate::ui::mix(cell.bg, p.accent, 0.42 * left * left);
            }
        }
    }

    /// The fraction to show on the progress line.
    pub fn seek_position(&mut self, track: Option<&str>, elapsed: f64, total: f64) -> f64 {
        if total <= 0.0 {
            return 0.0;
        }
        if let Some(p) = self.scrub {
            self.seek_shown = p * total;
            return p;
        }
        let same = self.seek_track.as_deref() == track;
        let gap = (elapsed - self.seek_shown).abs();
        // Ordinary playback is followed exactly; only a jump is eased.
        if !self.live || self.reduced || !same || gap < 0.6 {
            self.seek_shown = elapsed;
            if !same {
                self.seek_track = track.map(str::to_string);
            }
        } else {
            let k = 1.0 - (-self.dt as f64 / 0.07).exp();
            self.seek_shown += (elapsed - self.seek_shown) * k;
            self.moving = true;
        }
        (self.seek_shown / total).clamp(0.0, 1.0)
    }

    /// Add to the loudness trail at a fixed rate, whatever the frame rate.
    /// Returns the trail; it stands still while `level` is `None`.
    pub fn trail(&mut self, level: Option<f32>, keep: usize) -> &[f32] {
        const EVERY: f32 = 1.0 / 30.0;
        let Some(level) = level else {
            self.loud_at = self.time;
            return &self.loud;
        };
        let due = (((self.time - self.loud_at) / EVERY) as usize).min(8);
        for _ in 0..due {
            self.loud.push(level);
            self.loud_at += EVERY;
        }
        if self.time - self.loud_at > 8.0 * EVERY {
            self.loud_at = self.time;
        }
        let extra = self.loud.len().saturating_sub(keep.max(1));
        self.loud.drain(..extra);
        &self.loud
    }

    pub fn hit(&mut self, rect: Rect, what: Hit) {
        if rect.width > 0 && rect.height > 0 {
            self.hits.push((rect, what));
        }
    }

    /// Whatever was drawn last at this spot, which is what the eye sees.
    pub fn at(&self, x: u16, y: u16) -> Option<(Rect, Hit)> {
        self.hits
            .iter()
            .rev()
            .find(|(r, _)| r.contains((x, y).into()))
            .copied()
    }

    /// A dialog opened over the screen: nothing behind it takes clicks.
    pub fn cover(&mut self, area: Rect) {
        self.hits.clear();
        self.hit(area, Hit::Panel);
    }

    /// When each track was last heard, by id.
    pub fn refresh_heard(&mut self, log: &ting_core::ScrobbleLog) {
        let key = (log.entries.len(), log.entries.last().map_or(0, |e| e.at));
        if self.heard_key == key {
            return;
        }
        self.heard_key = key;
        self.heard.clear();
        for e in &log.entries {
            self.heard.insert(e.track_id.clone(), e.at);
        }
    }
}

/// First row to show so that `sel` stays in view with a little context,
/// moving no more than it has to.
pub fn scroll_to(top: usize, sel: usize, room: usize, len: usize) -> usize {
    if room == 0 || len <= room {
        return 0;
    }
    let margin = 2.min(room.saturating_sub(1) / 2);
    let mut top = top.min(len - room);
    if sel < top + margin {
        top = sel.saturating_sub(margin);
    } else if sel + margin >= top + room {
        top = sel + margin + 1 - room;
    }
    top.min(len - room)
}

/// Blend a region toward the page colour; `t` = 1 leaves it alone.
pub fn fade_area(buf: &mut Buffer, area: Rect, bg: ratatui::style::Color, t: f32) {
    if t >= 0.999 {
        return;
    }
    let area = area.intersection(buf.area);
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            let cell = &mut buf[(x, y)];
            cell.fg = crate::ui::mix(bg, cell.fg, t);
            cell.bg = crate::ui::mix(bg, cell.bg, t);
        }
    }
}

/// Bring text up out of whatever it stands on; `t` = 1 leaves it alone.
pub fn fade_ink(buf: &mut Buffer, area: Rect, t: f32) {
    if t >= 0.999 {
        return;
    }
    let area = area.intersection(buf.area);
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            let cell = &mut buf[(x, y)];
            cell.fg = crate::ui::mix(cell.bg, cell.fg, t);
        }
    }
}

/// Frame timings, written to ting.log on exit when `TING_PERF` is set.
#[derive(Default)]
pub struct Perf {
    draw_us: Vec<u32>,
    gap_us: Vec<u32>,
    last: Option<Instant>,
}

impl Perf {
    pub fn on() -> Option<Self> {
        std::env::var_os("TING_PERF").map(|_| Perf::default())
    }

    /// Record one frame that took since `began`; `paced` marks frames the
    /// clock asked for, the only ones whose spacing means anything.
    pub fn frame(&mut self, began: Instant, paced: bool) {
        self.draw_us.push(began.elapsed().as_micros() as u32);
        if let (Some(last), true) = (self.last, paced) {
            self.gap_us.push((began - last).as_micros() as u32);
        }
        self.last = Some(began);
    }

    pub fn report(mut self) -> String {
        let line = |v: &mut Vec<u32>| {
            v.sort_unstable();
            let at = |q: f32| {
                v.get(((v.len() as f32 - 1.0) * q) as usize)
                    .copied()
                    .unwrap_or(0) as f32
                    / 1000.0
            };
            format!("p50 {:.2} p95 {:.2} p99 {:.2} ms", at(0.5), at(0.95), at(0.99))
        };
        format!(
            "perf: {} frames · draw {} · spacing {}",
            self.draw_us.len(),
            line(&mut self.draw_us),
            line(&mut self.gap_us)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motion_does_not_depend_on_the_frame_rate() {
        let run = |fps: usize| {
            let mut b = Bars::default();
            b.step(1, 0.0, false, |_| 0.0);
            for _ in 0..fps / 5 {
                b.step(1, 1.0 / fps as f32, false, |_| 1.0);
            }
            b.levels[0]
        };
        assert!((run(60) - run(30)).abs() < 0.01);
        assert!(run(60) > 0.95, "a fifth of a second is plenty to rise");
    }

    #[test]
    fn scrolling_moves_only_when_it_must() {
        assert_eq!(scroll_to(0, 5, 10, 100), 0);
        assert_eq!(scroll_to(0, 8, 10, 100), 1);
        assert_eq!(scroll_to(20, 25, 10, 100), 20, "still in view: hold");
        assert_eq!(scroll_to(20, 20, 10, 100), 18, "context above, too");
        assert_eq!(scroll_to(95, 99, 10, 100), 90);
        assert_eq!(scroll_to(7, 3, 10, 8), 0, "a short list never scrolls");
    }

    #[test]
    fn the_topmost_target_wins() {
        let mut fx = Fx::default();
        fx.hit(Rect::new(0, 0, 10, 10), Hit::SideRow(1));
        fx.hit(Rect::new(0, 0, 5, 5), Hit::Next);
        assert_eq!(fx.at(1, 1).map(|h| h.1), Some(Hit::Next));
        assert_eq!(fx.at(8, 8).map(|h| h.1), Some(Hit::SideRow(1)));
        fx.cover(Rect::new(4, 4, 2, 2));
        assert_eq!(fx.at(1, 1), None, "a dialog blocks what is behind it");
    }
}

//! What moves behind the window: a small living scene to each look.
//!
//! It is painted last. In the lists it is only where nothing is written, and it fades away
//! before it gets to a word. Behind the conversation it goes on under what was said, softly,
//! and never so much of it that a word is harder to read. What lives in it - a fish, a
//! flower, a jellyfish - is given a stretch of the window for a home and stays there: words
//! go by over one that lives in the conversation, and one that lives anywhere else fades out
//! when somebody writes on it, and another finds room elsewhere.

mod canvas;
mod looks;
mod scenes;

use std::sync::LazyLock;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};

use crate::ui::look::{contrast, mix};
use canvas::{Canvas, Cell, block, smooth};
pub use looks::{look, Look, Scene, LOOKS};

/// Not every terminal can show a small block; there the scenery is made of quarter blocks.
static COARSE: LazyLock<bool> = LazyLock::new(|| {
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    let (program, term) = (var("TERM_PROGRAM"), var("TERM"));
    let fine = !var("WT_SESSION").is_empty()
        || matches!(program.as_str(), "WezTerm" | "ghostty")
        || term.contains("kitty")
        || term.contains("ghostty");
    !fine
});

static BLOCKS: LazyLock<[char; 256]> = LazyLock::new(|| std::array::from_fn(|bits| block(bits as u8)));

/// how much bigger than usual the scenery is in a window this big, so a wall of a window is
/// a big picture and not a big sheet with a small picture in the middle
fn zoom((columns, rows): (usize, usize)) -> f32 {
    (columns as f32 / 170.0).min(rows as f32 / 44.0).clamp(1.0, 2.6)
}

/// how much of the painting shows behind what was said
const UNDER: f32 = 0.5;

/// how long a scene holds each picture. everything in one drifts, so thirty a second is as
/// smooth to look at as sixty and half the work; the words over it are drawn as often as ever
const STEP: f32 = 1.0 / 30.0;

/// whether a word on the paper can have the painting behind it: what has a colour of its own
/// behind it already, a picture or a card or the message that is picked, keeps that
fn afloat(buf: &Buffer, paper: Color, x: u16, y: u16) -> bool {
    let cell = &buf[(x, y)];
    cell.bg == paper && !cell.modifier.contains(Modifier::REVERSED)
}

/// how much of a colour can be behind a word that is no harder to read for it, nought to one
fn bearable(word: Color, paper: Color, color: Color) -> f32 {
    let plain = contrast(word, paper);
    let least = if plain > 5.2 { (plain * 0.62).max(4.6) } else { plain * 0.88 };
    let reads = |share: f32| contrast(word, mix(paper, color, share)) >= least;
    if reads(1.0) {
        return 1.0;
    }
    let (mut good, mut bad) = (0.0, 1.0);
    for _ in 0..6 {
        let half = (good + bad) / 2.0;
        if reads(half) { good = half } else { bad = half }
    }
    good
}

fn color([r, g, b]: [u8; 3]) -> Color {
    Color::Rgb(r, g, b)
}

/// the one colour a cell comes to, where it cannot be painted because it is written on
fn flat(now: &Cell, paper: Color) -> Color {
    let under = now.ground.map_or(paper, color);
    mix(under, color(now.ink), now.bits.count_ones() as f32 / 8.0)
}

/// let every cell be not much brighter than the ones beside it, so what is dimmed for a word is
/// a shade around the whole line and not a box behind each word of it
fn shade(share: &mut [f32], columns: usize) {
    const ASIDE: f32 = 0.07;
    const ABOVE: f32 = 0.14;
    for at in 0..share.len() {
        if at % columns > 0 {
            share[at] = share[at].min(share[at - 1] + ASIDE);
        }
        if at >= columns {
            share[at] = share[at].min(share[at - columns] + ABOVE);
        }
    }
    for at in (0..share.len()).rev() {
        if at % columns + 1 < columns {
            share[at] = share[at].min(share[at + 1] + ASIDE);
        }
        if at + columns < share.len() {
            share[at] = share[at].min(share[at + columns] + ABOVE);
        }
    }
}

/// an empty stretch of the window, in dots
#[derive(Debug, Clone, Copy, PartialEq)]
struct Patch {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

/// the room a scene wants for each thing in it, in cells, and how many there may be
#[derive(Debug, Clone, Copy)]
struct Room {
    least: (usize, usize),
    most: (usize, usize),
    count: usize,
    /// how much of the window, from the top, is theirs: a moon does not hang in the sea
    down: f32,
}

/// somewhere something lives
#[derive(Debug, Clone)]
struct Home {
    patch: Patch,
    /// what makes this one unlike the next
    seed: usize,
    /// which of a scene's places it has taken: no two at once have the same one
    slot: usize,
    /// how much of it is there, and whether it is on its way out
    here: f32,
    leaving: bool,
}

/// what the scenery remembers from one frame to the next
#[derive(Debug, Default)]
pub struct World {
    scene: Option<Scene>,
    /// when this scene was put on
    since: f32,
    size: (usize, usize),
    homes: Vec<Home>,
    born: usize,
    then: f32,
    /// what was free when room was last looked for, so it is not looked for again in vain
    searched: Vec<bool>,
    /// what was free last frame, and for how long it has been just that
    lately: Vec<bool>,
    quiet: f32,
    /// what the terminal was last given
    sent: Vec<Option<Cell>>,
    /// how much of the painting each cell was given last frame, for the sake of the words near it
    shaded: Vec<f32>,
    /// what a scene worked out once and only has to light from then on
    still: Vec<[f32; 4]>,
    /// from where to where the conversation is, in dots
    page: (f32, f32),
}

/// a cell with nothing on it that is not inside a box, which has a colour of its own
fn bare(buf: &Buffer, paper: Color, x: u16, y: u16) -> bool {
    buf[(x, y)].symbol() == " " && afloat(buf, paper, x, y)
}

/// whether a cell is part of a drawn line, which is what a light can run along
fn line(symbol: &str) -> bool {
    symbol
        .chars()
        .next()
        .is_some_and(|c| ('\u{2500}'..='\u{257f}').contains(&c) || matches!(c, '\u{25c6}' | '\u{2727}' | '\u{2218}'))
}

/// how far every cell is from the nearest word, in columns, a row being two of them
fn survey(buf: &Buffer, paper: Color, area: Rect, kept: &[Rect]) -> Vec<f32> {
    let (w, h) = (area.width as usize, area.height as usize);
    let mut far = vec![99.0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let at = (area.x + x as u16, area.y + y as u16);
            let cell = &buf[at];
            if kept.iter().any(|r| r.contains(at.into())) || !bare(buf, paper, at.0, at.1) && !line(cell.symbol()) {
                far[y * w + x] = 0.0;
            }
        }
    }
    let step = |far: &mut Vec<f32>, at: usize, from: usize, cost: f32| {
        if far[from] + cost < far[at] {
            far[at] = far[from] + cost;
        }
    };
    for y in 0..h {
        for x in 0..w {
            let at = y * w + x;
            if x > 0 {
                step(&mut far, at, at - 1, 1.0);
            }
            if y > 0 {
                step(&mut far, at, at - w, 2.0);
                if x > 0 {
                    step(&mut far, at, at - w - 1, 2.3);
                }
                if x + 1 < w {
                    step(&mut far, at, at - w + 1, 2.3);
                }
            }
        }
    }
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            let at = y * w + x;
            if x + 1 < w {
                step(&mut far, at, at + 1, 1.0);
            }
            if y + 1 < h {
                step(&mut far, at, at + w, 2.0);
                if x > 0 {
                    step(&mut far, at, at + w - 1, 2.3);
                }
                if x + 1 < w {
                    step(&mut far, at, at + w + 1, 2.3);
                }
            }
        }
    }
    far
}

/// the biggest empty stretch, no bigger than a scene has use for
fn roomiest(free: &[bool], (columns, rows): (usize, usize), room: Room) -> Option<(usize, usize, usize, usize)> {
    let mut heights = vec![0usize; columns];
    let mut best = None;
    let mut most = 0;
    for row in 0..(rows as f32 * room.down) as usize {
        for (x, height) in heights.iter_mut().enumerate() {
            *height = if free[row * columns + x] { *height + 1 } else { 0 };
        }
        for left in 0..columns {
            let mut low = room.most.1;
            for (w, height) in heights[left..].iter().take(room.most.0).enumerate() {
                low = low.min(*height);
                if low < room.least.1 {
                    break;
                }
                let w = w + 1;
                // of two the same size the lower one, where a thing can stand on the ground
                if w >= room.least.0 && w * low >= most {
                    most = w * low;
                    best = Some((left, row + 1 - low, w, low));
                }
            }
        }
    }
    best
}

/// a place in the conversation, where the emptier the better but not only the emptiest, or
/// everything would live in the same corner
fn among(open: &[bool], blank: &[bool], (columns, rows): (usize, usize), room: Room, seed: usize) -> Option<(usize, usize, usize, usize)> {
    // how many of the cells above and to the left are so, which makes any rectangle four sums
    let sums = |of: &[bool]| {
        let mut sums = vec![0usize; (columns + 1) * (rows + 1)];
        for y in 0..rows {
            let mut line = 0;
            for x in 0..columns {
                line += usize::from(of[y * columns + x]);
                sums[(y + 1) * (columns + 1) + x + 1] = sums[y * (columns + 1) + x + 1] + line;
            }
        }
        sums
    };
    let (open, blank) = (sums(open), sums(blank));
    let count = |of: &[usize], x: usize, y: usize, w: usize, h: usize| {
        let at = |x: usize, y: usize| of[y * (columns + 1) + x];
        at(x + w, y + h) + at(x, y) - at(x + w, y) - at(x, y + h)
    };
    let deep = (rows as f32 * room.down) as usize;
    // as big as it likes to be, and then smaller until there is somewhere to put it
    for size in [1.0, 0.75, 0.5, 0.0f32] {
        let part = |least: usize, most: usize| least + ((most.max(least) - least) as f32 * size) as usize;
        let (w, h) = (part(room.least.0, room.most.0), part(room.least.1, room.most.1));
        let mut best = None;
        for y in 0..(deep + 1).saturating_sub(h) {
            for x in (0..(columns + 1).saturating_sub(w)).step_by(2) {
                if count(&open, x, y, w, h) == w * h {
                    let empty = count(&blank, x, y, w, h) as f32 / (w * h) as f32;
                    let score = empty * 0.6 + canvas::chance(y * columns + x, seed + 77);
                    if best.is_none_or(|(most, _)| score > most) {
                        best = Some((score, (x, y, w, h)));
                    }
                }
            }
        }
        if let Some((_, place)) = best {
            return Some(place);
        }
    }
    None
}

impl World {
    /// see that everything still has its room, and find some for what has not
    ///
    /// `free` is where nothing is written, and `page` where it does not matter if it is
    fn settle(&mut self, free: &[bool], page: &[bool], room: Room, passed: f32) {
        let columns = self.size.0;
        let cells = |patch: &Patch| {
            let (x, y) = (patch.x as usize / 2, patch.y as usize / 4);
            (x, y, patch.w as usize / 2, patch.h as usize / 4)
        };
        for home in &mut self.homes {
            let (x, y, w, h) = cells(&home.patch);
            home.leaving |= !(y..y + h).all(|row| (row * columns + x..row * columns + x + w).all(|at| free[at] || page[at]));
            let toward = if home.leaving { -passed / 0.35 } else { passed / 0.9 };
            home.here = (home.here + toward).clamp(0.0, 1.0);
        }
        self.homes.retain(|home| !home.leaving || home.here > 0.0);
        // while a page is being scrolled nothing new moves in, or the window would be full of
        // things that come up only to go away again
        if self.lately == free {
            self.quiet += passed;
        } else {
            self.lately = free.to_vec();
            self.quiet = if passed > 100.0 { passed } else { 0.0 };
        }
        if self.searched == free || self.quiet < 0.35 {
            return;
        }
        let mut left = free.to_vec();
        let mut talk = page.to_vec();
        for home in &self.homes {
            let (x, y, w, h) = cells(&home.patch);
            for row in y.saturating_sub(1)..(y + h + 1).min(self.size.1) {
                let there = row * columns + x.saturating_sub(2)..row * columns + (x + w + 2).min(columns);
                left[there.clone()].fill(false);
                talk[there].fill(false);
            }
        }
        while self.homes.len() < room.count {
            // about half of them live in the conversation, and the rest where nobody writes
            let inside = |home: &Home| {
                let (x, y, w, h) = cells(&home.patch);
                page[(y + h / 2) * columns + x + w / 2]
            };
            let in_page = self.homes.iter().filter(|home| inside(home)).count();
            let place = (in_page * 2 < room.count)
                .then(|| among(&talk, free, self.size, room, self.born))
                .flatten()
                .or_else(|| roomiest(&left, self.size, room));
            let Some((x, y, w, h)) = place else {
                self.searched = free.to_vec();
                break;
            };
            for row in y.saturating_sub(1)..(y + h + 1).min(self.size.1) {
                let there = row * columns + x.saturating_sub(2)..row * columns + (x + w + 2).min(columns);
                left[there.clone()].fill(false);
                talk[there].fill(false);
            }
            let patch = Patch { x: x as f32 * 2.0, y: y as f32 * 4.0, w: w as f32 * 2.0, h: h as f32 * 4.0 };
            let slot = (0..room.count).find(|slot| self.homes.iter().all(|home| home.slot != *slot)).unwrap_or(0);
            self.homes.push(Home { patch, seed: self.born, slot, here: if passed > 100.0 { 1.0 } else { 0.0 }, leaving: false });
            self.born += 1;
        }
    }

    /// paint the scene wherever the window has nothing to say, and softly behind the words
    ///
    /// `kept` is where pictures are, which are left alone. `clock` is the time things come and
    /// go by, and is nothing when there will be no next frame: then it is one whole picture
    pub fn draw(&mut self, buf: &mut Buffer, scene: Scene, paper: Color, kept: &[Rect], seconds: f32, clock: Option<f32>) {
        let area = buf.area;
        self.paint(buf, scene, paper, *COARSE, (area, area), kept, seconds, clock);
    }

    #[allow(clippy::too_many_arguments)]
    fn paint(
        &mut self,
        buf: &mut Buffer,
        scene: Scene,
        paper_ink: Color,
        coarse: bool,
        (area, page): (Rect, Rect),
        kept: &[Rect],
        seconds: f32,
        clock: Option<f32>,
    ) {
        let area = area.intersection(buf.area);
        if area.width < 3 || area.height < 3 {
            return;
        }
        let size = (area.width as usize, area.height as usize);
        // a still picture is a whole one: everything in it has already arrived
        let mut passed = clock.map_or(1000.0, |clock| (clock - self.then).clamp(0.0, 0.1));
        let same = self.size == size && self.scene == Some(scene);
        if !same || clock.is_none() {
            let still = if same { std::mem::take(&mut self.still) } else { Vec::new() };
            let born = if clock.is_some() { self.born } else { 0 };
            // a scene that is new comes up out of the paper; a window that only changed size has it already
            let since = if self.scene == Some(scene) { self.since } else { clock.unwrap_or(0.0) };
            *self = Self { scene: Some(scene), since, size, still, born, ..Self::default() };
            passed = 1000.0;
        }
        if let Some(clock) = clock.filter(|_| same && !self.sent.is_empty()) {
            if clock - self.then < STEP - 0.004 {
                return self.lay(buf, paper_ink, area, kept);
            }
        }
        self.then = clock.unwrap_or(seconds);

        let shown = clock.map_or(1.0, |clock| smooth(0.0, 0.7, clock - self.since));

        let far = survey(buf, paper_ink, area, kept);
        let mut open = vec![0.0; far.len()];
        let mut clear = vec![false; far.len()];
        let mut free = vec![false; far.len()];
        let mut under = vec![false; far.len()];
        for (at, far) in far.iter().enumerate() {
            let (x, y) = (area.x + (at % size.0) as u16, area.y + (at / size.0) as u16);
            // a painting goes on past a drawn line, though none of it is put on the line
            open[at] = smooth(2.5, 6.5, *far);
            if kept.iter().any(|r| r.contains((x, y).into())) {
                continue;
            }
            let blank = bare(buf, paper_ink, x, y);
            clear[at] = open[at] > 0.0 && (blank || (afloat(buf, paper_ink, x, y) && line(buf[(x, y)].symbol())));
            free[at] = blank && *far >= 3.5;
            if page.contains((x, y).into()) && afloat(buf, paper_ink, x, y) {
                under[at] = true;
                clear[at] = true;
                open[at] = UNDER + (1.0 - UNDER) * open[at];
            }
        }
        let Color::Rgb(r, g, b) = paper_ink else { return };
        let paper = [r, g, b].map(|part| f32::from(part) / 255.0);
        self.settle(&free, &under, scenes::room(scene, zoom(size)), passed);
        let left = f32::from(page.x.saturating_sub(area.x)) * 2.0;
        self.page = (left, left + f32::from(page.width) * 2.0);
        let mut canvas = Canvas::new(size, paper, &open);
        scenes::paint(&mut canvas, self, scene, seconds);

        self.sent.resize(size.0 * size.1, None);
        canvas::share(&mut self.sent, size.0, 8_000, |first, sent| {
            for (at, sent) in sent.iter_mut().enumerate() {
                let at = first + at;
                let now = if clear[at] { canvas.cell(at % size.0, at / size.0, coarse, shown) } else { None };
                // what nobody could tell from the last frame is left as it was
                if !matches!((&now, &*sent), (Some(new), Some(old)) if new.like(old)) {
                    *sent = now;
                }
            }
        });
        let place = |at: usize| (area.x + (at % size.0) as u16, area.y + (at / size.0) as u16);
        let mut share = vec![1.0f32; self.sent.len()];
        for (at, now) in self.sent.iter().enumerate() {
            let cell = &buf[place(at)];
            if let Some(now) = now {
                if cell.symbol() != " " && !line(cell.symbol()) {
                    share[at] = bearable(cell.fg, paper_ink, flat(now, paper_ink));
                }
            }
        }
        shade(&mut share, size.0);
        // it gets darker at once, since a word has to be read, and lighter only slowly and when it
        // is worth it, or every wave that went by would make the words blink
        self.shaded.resize(share.len(), 1.0);
        let ease = 1.0 - (-passed * 0.8).exp();
        for (had, share) in self.shaded.iter_mut().zip(&share) {
            if share < had || passed > 100.0 {
                *had = *share;
            } else if share - *had > 0.08 {
                *had += (share - *had) * ease;
            }
        }
        self.lay(buf, paper_ink, area, kept);
    }

    /// put the picture there is behind what the window says now
    fn lay(&self, buf: &mut Buffer, paper_ink: Color, area: Rect, kept: &[Rect]) {
        let columns = area.width as usize;
        let word = |buf: &Buffer, x: u16, y: u16| {
            let symbol = buf[(x, y)].symbol();
            symbol != " " && !line(symbol)
        };
        let mut before = false;
        for (at, now) in self.sent.iter().enumerate() {
            // the gap between two words belongs to the sentence, so it is a shade like they are
            let (x, y) = (area.x + (at % columns) as u16, area.y + (at / columns) as u16);
            let after_word = std::mem::replace(&mut before, word(buf, x, y)) && x > area.x;
            let gap = after_word && !before && x + 1 < area.right() && word(buf, x + 1, y);
            let Some(now) = now else { continue };
            if !afloat(buf, paper_ink, x, y) || kept.iter().any(|r| r.contains((x, y).into())) {
                continue;
            }
            let dim = |color: Color| if self.shaded[at] < 1.0 { mix(paper_ink, color, self.shaded[at]) } else { color };
            let cell = &mut buf[(x, y)];
            if gap || cell.symbol() != " " {
                // a drawn line crosses the painting instead of cutting it in two
                cell.set_bg(dim(flat(now, paper_ink)));
                continue;
            }
            cell.set_char(BLOCKS[usize::from(now.bits)]).set_fg(dim(color(now.ink)));
            if let Some(ground) = now.ground {
                cell.set_bg(dim(color(ground)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::look::Palette;
    use ratatui::style::Style;

    fn paper(look: &Look) -> Color {
        let (r, g, b) = ting_core::theme_by_name(look.name).expect("a theme for every look").bg;
        Color::Rgb(r, g, b)
    }

    fn sheet(look: &Look, area: Rect) -> Buffer {
        let mut buf = Buffer::empty(area);
        buf.set_style(area, Style::new().bg(paper(look)));
        buf
    }

    fn blank_page(look: &Look, area: Rect, seconds: f32, coarse: bool) -> Buffer {
        let mut buf = sheet(look, area);
        World::default().paint(&mut buf, look.scene, paper(look), coarse, (area, area), &[], seconds, None);
        buf
    }

    #[test]
    fn every_look_has_something_to_see_that_moves() {
        let area = Rect::new(0, 0, 100, 30);
        for look in &LOOKS {
            let (first, later) = (blank_page(look, area, 1.0, false), blank_page(look, area, 2.7, false));
            let painted = first.content.iter().filter(|c| c.symbol() != " " || c.bg != paper(look)).count();
            assert!(painted > 60, "{} drew {painted}", look.name);
            assert_ne!(first, later, "{} stands still", look.name);
        }
    }

    #[test]
    fn every_word_still_reads_with_the_scene_behind_it() {
        let area = Rect::new(0, 0, 100, 30);
        for look in &LOOKS {
            let p = Palette::of(ting_core::theme_by_name(look.name).unwrap());
            let inks = [p.ink, p.soft, p.dim, p.faint, p.accent];
            let mut buf = sheet(look, area);
            for y in 0..30 {
                let ink = Style::new().fg(inks[y as usize % inks.len()]);
                buf.set_string(2, y, "a song with a title, the artist who sings it, and the album it is from 3:20", ink);
            }
            let plain = buf.clone();
            World::default().paint(&mut buf, look.scene, p.bg, false, (area, area), &[], 6.0, None);
            for (was, is) in plain.content.iter().zip(&buf.content).filter(|(was, _)| was.symbol() != " ") {
                assert_eq!((was.symbol(), was.fg), (is.symbol(), is.fg), "{}", look.name);
                let (before, after) = (contrast(was.fg, p.bg), contrast(is.fg, is.bg));
                assert!(after >= 4.5 || after >= before * 0.85, "{} {before} {after}", look.name);
            }
            // and it can still be found and copied as it was written
            let row: String = (0..100).map(|x| buf[(x, 4)].symbol()).collect();
            assert!(row.contains("a song with a title, the artist who sings it"), "{}: {row}", look.name);
        }
    }

    #[test]
    fn pictures_and_boxes_are_left_alone() {
        let area = Rect::new(0, 0, 100, 30);
        let (cover, card) = (Rect::new(10, 5, 20, 10), Rect::new(50, 10, 30, 12));
        for look in &LOOKS {
            let mut buf = sheet(look, area);
            buf.set_style(card, Style::new().bg(Color::Rgb(1, 2, 3)));
            let before = buf.clone();
            World::default().paint(&mut buf, look.scene, paper(look), false, (area, area), &[cover], 2.0, None);
            for at in cover.positions().chain(card.positions()) {
                assert_eq!(buf[at], before[at], "{} painted on {at}", look.name);
            }
        }
    }

    #[test]
    fn a_terminal_without_small_blocks_is_only_given_the_old_ones() {
        for look in &LOOKS {
            for cell in &blank_page(look, Rect::new(0, 0, 100, 30), 1.0, true).content {
                let glyph = cell.symbol().chars().next().unwrap_or(' ');
                assert!(glyph == ' ' || ('\u{2580}'..='\u{259f}').contains(&glyph), "{} {glyph:?}", look.name);
            }
        }
    }

    #[test]
    fn every_way_of_filling_a_cell_has_a_character_of_its_own() {
        let all: std::collections::BTreeSet<char> = (0..=255).map(block).collect();
        assert_eq!(all.len(), 256);
        assert_eq!(block(0x04), '\u{1cd00}');
        assert_eq!(block(0xfe), '\u{1cde5}');
    }

    #[test]
    fn any_size_of_window_is_safe() {
        for look in &LOOKS {
            for (w, h) in [(1u16, 1u16), (3, 3), (40, 12), (260, 70)] {
                blank_page(look, Rect::new(0, 0, w, h), 1234.5, false);
            }
        }
    }
}

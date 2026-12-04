//! Graphics-protocol output for the splash artwork.
//!
//! Speaking kitty or sixel, the disc and the wordmark are transmitted as
//! true images at cell-pixel density — sharper than any glyph art.
//! Sixel support is probed once at startup: a DA1 query, the parent
//! process chain (Windows Terminal by name), and the usual env hints —
//! a ting started from a bare console still gets real pixels. Everywhere
//! else the splash keeps the supersampled braille renderer, square dots
//! at eight per cell. `TING_NO_GRAPHICS=1` forces glyphs; `TING_SIXEL=1`
//! forces the sixel path.

use ratatui::layout::Rect;
use std::io::Write;

const DISC_ID: u32 = 0x74696e67;
const LOGO_ID: u32 = 0x74696e68;
const ART_ID: u32 = 0x74696e69;
/// Pixels per cell: 4 across, 8 down — square pixels on a 1:2 cell.
pub const DENSITY_X: u16 = 4;
pub const DENSITY_Y: u16 = 8;


fn b64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            T[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// One image: transmit-and-place at `rect`, id-stable so a repaint
/// replaces the previous pixels instead of stacking.
fn image_escape(id: u32, w_px: usize, h_px: usize, rgb: &[u8], rect: Rect) -> String {
    let payload = b64(rgb);
    let mut out = String::with_capacity(payload.len() + 96);
    // Park the cursor on the image's first cell.
    out.push_str(&format!("\x1b[{};{}H", rect.y + 1, rect.x + 1));
    let mut first = true;
    let mut rest = payload.as_str();
    while !rest.is_empty() {
        let take = rest.len().min(4096);
        let (chunk, tail) = rest.split_at(take);
        rest = tail;
        let more = if rest.is_empty() { 0 } else { 1 };
        if first {
            out.push_str(&format!(
                "\x1b_Gf=32,s={w_px},v={h_px},a=T,i={id},c={},r={},q=2,m={more};{chunk}\x1b\\",
                rect.width, rect.height
            ));
            first = false;
        } else {
            out.push_str(&format!("\x1b_Gm={more};{chunk}\x1b\\"));
        }
    }
    out
}

fn delete_escape(id: u32) -> String {
    format!("\x1b_Ga=d,d=I,i={id},q=2;\x1b\\")
}

/// What the host told us about its graphics support. Filled once at
/// startup by `probe_terminal`, after raw mode is on and before the first
/// frame; env vars alone miss a ting started from a fresh console (an
/// Explorer shortcut hands it a console that carries no WT_SESSION).
#[derive(Clone, Copy, Default, Debug)]
pub struct Caps {
    pub kitty: bool,
    pub sixel: bool,
    /// Device pixels per text cell, as the host reports them (CSI 16 t).
    pub cell_w: u16,
    pub cell_h: u16,
}

impl Caps {
    fn cell(&self) -> (u16, u16) {
        // 8×16 is the common default; the probe usually replaces it.
        let w = if self.cell_w == 0 { 8 } else { self.cell_w };
        let h = if self.cell_h == 0 { 16 } else { self.cell_h };
        (w, h)
    }
}

static PROBED: parking_lot::Mutex<Option<Caps>> = parking_lot::Mutex::new(None);

fn env_flag(name: &str) -> bool {
    std::env::var_os(name)
        .map(|v| v != "0")
        .unwrap_or(false)
}

fn kitty_env() -> bool {
    std::env::var_os("KITTY_WINDOW_ID").is_some()
        || std::env::var("TERM").is_ok_and(|t| t.contains("kitty"))
        || std::env::var("TERM_PROGRAM").is_ok_and(|t| {
            let t = t.to_ascii_lowercase();
            t.contains("wezterm") || t.contains("ghostty")
        })
}

fn sixel_env() -> bool {
    if std::env::var_os("WT_SESSION").is_some() {
        return true;
    }
    let term = std::env::var("TERM").unwrap_or_default().to_ascii_lowercase();
    term.contains("sixel") || term == "foot" || term.starts_with("foot-")
}

/// A primary device-attributes reply carries attribute 4 when the host
/// speaks sixel: ESC [ ? 1 ; 2 ; 4 c
pub fn da1_has_sixel(reply: &str) -> bool {
    // Only complete replies count: the sequence ends with a final 'c',
    // so the trailing segment is an unterminated partial and is ignored.
    let mut parts: Vec<&str> = reply.split('c').collect();
    parts.pop(); // the segment after the last 'c' is unterminated
    for part in parts {
        let Some(idx) = part.find("[?") else { continue };
        let params = &part[idx + 2..];
        if params.split(';').any(|p| p.trim() == "4") {
            return true;
        }
    }
    false
}

/// Cell size from a CSI 16 t reply: `ESC [ 6 ; height ; width t` names
/// the text cell in device pixels. A 14 t window report (`ESC [ 4 ; h ; w
/// t`) divided by the terminal's grid is the fallback for hosts that only
/// answer that one.
pub fn parse_cell_size(reply: &str) -> Option<(u16, u16)> {
    fn params(reply: &str, tag: &str) -> Option<Vec<u32>> {
        let idx = reply.find(tag)?;
        let rest = &reply[idx + tag.len()..];
        let end = rest.find('t')?;
        rest[..end]
            .split(';')
            .map(|p| p.trim().parse::<u32>().ok())
            .collect()
    }
    if let Some(p) = params(reply, "[6;") {
        if p.len() >= 2 && p[0] > 0 && p[1] > 0 {
            return Some((p[1] as u16, p[0] as u16));
        }
    }
    let p = params(reply, "[4;")?;
    if p.len() < 2 || p[0] == 0 || p[1] == 0 {
        return None;
    }
    let (win_h, win_w) = (p[0] as u16, p[1] as u16);
    let (cols, rows) = crossterm::terminal::size().ok()?;
    if cols == 0 || rows == 0 {
        return None;
    }
    Some(((win_w / cols).max(1), (win_h / rows).max(1)))
}

/// Probe the host once, from `run_with` right after the terminal is put
/// into raw mode: environment hints, the parent process chain (Windows
/// Terminal launches it by name even when WT_SESSION never reaches us),
/// and a DA1 query for sixel support.
pub fn probe_terminal() {
    use std::io::IsTerminal;
    if !std::io::stdout().is_terminal() {
        return;
    }
    let mut caps = Caps {
        kitty: kitty_env(),
        sixel: sixel_env(),
        cell_w: 0,
        cell_h: 0,
    };
    // A DA1 reply is definitive: it either advertises sixel (attribute 4)
    // or it does not. Only silence falls back to process/env heuristics.
    let reply = da1_query();
    let note = match &reply {
        Some(r) => {
            caps.sixel = da1_has_sixel(r);
            if let Some((w, h)) = parse_cell_size(r) {
                caps.cell_w = w;
                caps.cell_h = h;
            }
            format!(" da1={:?}", r.escape_debug().to_string())
        }
        None => {
            if !caps.sixel {
                caps.sixel = parent_is_windows_terminal();
            }
            " da1=none".to_string()
        }
    };
    // One line in ting.log: the exact evidence for the chosen protocol,
    // so a "still chunky" report can be traced without a debugger.
    if let Ok(dir) = ting_core::paths::ensure_ting_dir() {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("ting.log"))
        {
            let (cw, ch) = caps.cell();
            let _ = writeln!(
                f,
                "graphics: kitty={} sixel={}{} cell={cw}x{ch}",
                caps.kitty, caps.sixel, note
            );
            let _ = f.flush();
        }
    }
    *PROBED.lock() = Some(caps);
}

fn caps() -> Caps {
    static ONCE: std::sync::LazyLock<Caps> = std::sync::LazyLock::new(|| {
        use std::io::IsTerminal;
        // Never emit graphics into a pipe: tests and redirects keep the
        // glyph fallback and their text frames.
        if !std::io::stdout().is_terminal() {
            return Caps::default();
        }
        if let Some(probed) = *PROBED.lock() {
            return probed;
        }
        // No probe (a host that never called it): best-effort env only.
        Caps {
            kitty: kitty_env(),
            sixel: sixel_env(),
            cell_w: 0,
            cell_h: 0,
        }
    });
    *ONCE
}

pub fn kitty_supported() -> bool {
    caps().kitty
}

pub fn sixel_supported() -> bool {
    if env_flag("TING_NO_GRAPHICS") {
        return false;
    }
    if env_flag("TING_SIXEL") {
        return true;
    }
    if caps().kitty {
        return false;
    }
    caps().sixel
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Proto {
    Kitty,
    Sixel,
}

#[cfg(test)]
static TEST_PROTO: parking_lot::Mutex<Option<Proto>> = parking_lot::Mutex::new(None);

fn active_proto() -> Option<Proto> {
    #[cfg(test)]
    if let Some(p) = *TEST_PROTO.lock() {
        return Some(p);
    }
    static ONCE: std::sync::LazyLock<Option<Proto>> = std::sync::LazyLock::new(|| {
        use std::io::IsTerminal;
        if !std::io::stdout().is_terminal() {
            return None;
        }
        if kitty_supported() {
            Some(Proto::Kitty)
        } else if sixel_supported() {
            Some(Proto::Sixel)
        } else {
            None
        }
    });
    *ONCE
}

/// Ask for the primary device attributes (ESC [ c) and read whatever the
/// host sends back inside `DA1_TIMEOUT`.
#[cfg(windows)]
fn da1_query() -> Option<String> {
    use std::io::Write;
    const DA1_TIMEOUT: u64 = 220;
    let mut out = std::io::stdout();
    // Primary DA (sixel bit) and the cell-size report, one round trip.
    out.write_all(b"\x1b[c\x1b[16t").ok()?;
    out.flush().ok()?;
    win::read_console(DA1_TIMEOUT)
}

#[cfg(not(windows))]
fn da1_query() -> Option<String> {
    None
}

#[cfg(windows)]
fn parent_is_windows_terminal() -> bool {
    win::parent_is_windows_terminal()
}

#[cfg(not(windows))]
fn parent_is_windows_terminal() -> bool {
    false
}

#[cfg(windows)]
mod win {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::Storage::FileSystem::ReadFile;
    use windows::Win32::System::Console::{
        GetNumberOfConsoleInputEvents, GetStdHandle, STD_INPUT_HANDLE,
    };
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    /// Walk the parent chain by process id: Windows Terminal (or its
    /// console host, OpenConsole) shows up even when the env is bare.
    pub fn parent_is_windows_terminal() -> bool {
        unsafe {
            let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                return false;
            };
            let mut parents: std::collections::HashMap<u32, (u32, String)> =
                std::collections::HashMap::new();
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            if Process32FirstW(snap, &mut entry).is_ok() {
                loop {
                    let name = String::from_utf16_lossy(&entry.szExeFile)
                        .trim_end_matches('\0')
                        .to_string();
                    parents.insert(entry.th32ProcessID, (entry.th32ParentProcessID, name));
                    if Process32NextW(snap, &mut entry).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snap);
            let mut pid = std::process::id();
            for _ in 0..12 {
                let Some((ppid, _)) = parents.get(&pid) else { break };
                let Some((_, name)) = parents.get(ppid) else { break };
                let lower = name.to_ascii_lowercase();
                if lower.contains("windowsterminal") || lower.contains("openconsole") {
                    return true;
                }
                if lower == "explorer.exe" || lower == "svchost.exe" || lower == "wininit.exe" {
                    break;
                }
                pid = *ppid;
            }
            false
        }
    }

    /// Raw console read with a deadline; only what is already waiting is
    /// consumed, so a stray keystroke cannot hang the probe.
    pub fn read_console(ms: u64) -> Option<String> {
        unsafe {
            let h = GetStdHandle(STD_INPUT_HANDLE).ok()?;
            let start = std::time::Instant::now();
            let mut acc = String::new();
            while start.elapsed() < std::time::Duration::from_millis(ms) {
                let mut queued = 0u32;
                let _ = GetNumberOfConsoleInputEvents(h, &mut queued);
                if queued == 0 {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                    continue;
                }
                let mut buf = [0u8; 256];
                let mut read = 0u32;
                if ReadFile(h, Some(&mut buf), Some(&mut read), None).is_ok() && read > 0 {
                    acc.push_str(&String::from_utf8_lossy(&buf[..read as usize]));
                    // Both answers in: DA1 ends with 'c', cell size with 't'.
                    if acc.contains('c') && acc.contains('t') {
                        return Some(acc);
                    }
                }
            }
            (!acc.is_empty()).then_some(acc)
        }
    }
}

/// Device pixels per text cell as measured at probe time.
pub fn cell_px() -> (u16, u16) {
    caps().cell()
}

/// Encode a square cover for sixel placement (page colour transparent).
pub fn sixel_cover(w: usize, h: usize, rgb: &[u8]) -> String {
    sixel_escape_over(w, h, rgb, Some(crate::ui::brand::page_bg()))
}

/// True when either graphics protocol is live (the cell layer then keeps
/// the artwork bands blank).
pub fn graphics_active() -> bool {
    active_proto().is_some()
}

/// Palette + per-pixel indices for sixel. Exact colours while they fit
/// in 255 registers; beyond that a 6-level-per-channel cube keeps the
/// gradients smooth.
/// Palette + indices; `bg` pixels become index 0 sentinel `NO_INK` so the
/// band pass skips them and the host's own background shows.
const NO_INK: u16 = u16::MAX;

fn sixel_indices_over(rgb: &[u8], bg: Option<(u8, u8, u8)>) -> (Vec<(u8, u8, u8)>, Vec<u16>) {
    use std::collections::HashMap;
    let px = rgb.len() / 3;
    let mut map: HashMap<u32, u8> = HashMap::new();
    let mut palette: Vec<(u8, u8, u8)> = Vec::new();
    let quant = |c: u8| -> u8 { ((c as u16 * 5) / 255 * 255 / 5) as u8 };
    let mut idx: Vec<u16> = Vec::with_capacity(px);
    let mut exact = true;
    for i in 0..px {
        let (r, g, b) = (rgb[i * 3], rgb[i * 3 + 1], rgb[i * 3 + 2]);
        if let Some((br, bgc, bb)) = bg {
            // Near-equal to the page colour: leave the host pixel alone.
            let d = (r as i32 - br as i32).abs()
                + (g as i32 - bgc as i32).abs()
                + (b as i32 - bb as i32).abs();
            if d <= 6 {
                idx.push(NO_INK);
                continue;
            }
        }
        if exact {
            let key = ((r as u32) << 16) | ((g as u32) << 8) | b as u32;
            if let Some(&k) = map.get(&key) {
                idx.push(k as u16);
                continue;
            }
            if palette.len() < 255 {
                let k = palette.len() as u8;
                palette.push((r, g, b));
                map.insert(key, k);
                idx.push(k as u16);
                continue;
            }
            exact = false;
        }
        // Cube fallback (also used for the rest of the image).
        let q = (quant(r), quant(g), quant(b));
        let key = ((q.0 as u32) << 16) | ((q.1 as u32) << 8) | q.2 as u32;
        let k = match map.get(&key) {
            Some(&k) => k,
            None => {
                let k = (palette.len() % 256) as u8;
                palette.push(q);
                map.insert(key, k);
                k
            }
        };
        idx.push(k as u16);
    }
    (palette, idx)
}

#[cfg(test)]
fn sixel_escape(w: usize, h: usize, rgb: &[u8]) -> String {
    sixel_escape_over(w, h, rgb, None)
}

/// Sixel encoding with the page colour made transparent: the host draws
/// only the ink, so the app's own background (whatever the font renders
/// as) shows through instead of a pasted rectangle. P2=1 asks for a
/// transparent background explicitly.
fn sixel_escape_over(w: usize, h: usize, rgb: &[u8], bg: Option<(u8, u8, u8)>) -> String {
    if w == 0 || h == 0 || rgb.len() < w * h * 3 {
        return String::new();
    }
    let (palette, idx) = sixel_indices_over(rgb, bg);
    let mut out = String::with_capacity(w * h / 4 + 1024);
    out.push_str("\x1bP0;1;0q");
    out.push_str(&format!("\"1;1;{w};{h}"));
    for (i, (r, g, b)) in palette.iter().enumerate() {
        let p = |c: u8| (c as u32 * 100 / 255) as u8;
        out.push_str(&format!("#{i};2;{};{};{}", p(*r), p(*g), p(*b)));
    }
    let bands = h.div_ceil(6);
    for band in 0..bands {
        let y0 = band * 6;
        let mut first_color = true;
        for (pi, _color) in palette.iter().enumerate() {
            // Any pixel of this colour in the band?
            let mut any = false;
            for x in 0..w {
                for dy in 0..6 {
                    let y = y0 + dy;
                    if y < h && idx[y * w + x] == pi as u16 {
                        any = true;
                        break;
                    }
                }
                if any {
                    break;
                }
            }
            if !any {
                continue;
            }
            if !first_color {
                out.push('$');
            }
            first_color = false;
            out.push_str(&format!("#{pi}"));
            let mut run: Option<(char, usize)> = None;
            for x in 0..w {
                let mut bits = 0u8;
                for dy in 0..6 {
                    let y = y0 + dy;
                    if y < h && idx[y * w + x] == pi as u16 {
                        bits |= 1 << dy;
                    }
                }
                let ch = (0x3F + bits) as char;
                match run {
                    Some((c, n)) if c == ch => run = Some((c, n + 1)),
                    Some((c, n)) => {
                        push_run(&mut out, c, n);
                        run = Some((ch, 1));
                    }
                    None => run = Some((ch, 1)),
                }
            }
            if let Some((c, n)) = run {
                push_run(&mut out, c, n);
            }
        }
        if band + 1 < bands {
            out.push('-');
        }
    }
    out.push_str("\x1b\\");
    out
}

fn push_run(out: &mut String, ch: char, n: usize) {
    if n >= 4 {
        out.push_str(&format!("!{n}{ch}"));
    } else {
        for _ in 0..n {
            out.push(ch);
        }
    }
}

/// A solid block of one colour, used to scrub sixel pixels away when the
/// splash closes (sixel has no delete-by-id).
fn bg_sixel(w: usize, h: usize, bg: (u8, u8, u8)) -> String {
    if w == 0 || h == 0 {
        return String::new();
    }
    let mut out = String::new();
    out.push_str("\x1bPq");
    out.push_str(&format!("\"1;1;{w};{h}"));
    let p = |c: u8| (c as u32 * 100 / 255) as u8;
    out.push_str(&format!("#0;2;{};{};{}", p(bg.0), p(bg.1), p(bg.2)));
    out.push_str("#0");
    let fill = "~".repeat(w); // 0x7E = all six bits
    for band in 0..h.div_ceil(6) {
        if band > 0 {
            out.push('-');
        }
        out.push_str(&if h - band * 6 >= 6 {
            fill.clone()
        } else {
            let ch = (0x3F + ((1u16 << (h - band * 6)) - 1)) as u8 as char;
            ch.to_string().repeat(w)
        });
    }
    out.push_str("\x1b\\");
    out
}

/// What the splash draw recorded for the graphics pass.
#[derive(Default, Clone, Copy)]
pub struct Placed {
    pub disc: Option<Rect>,
    pub logo: Option<Rect>,
    pub size: (u16, u16),
    /// The album-art panel's square rect, when the graphics pass owns it.
    pub art: Option<Rect>,
}

static STATE: std::sync::LazyLock<parking_lot::Mutex<State>> =
    std::sync::LazyLock::new(|| parking_lot::Mutex::new(State::default()));

#[derive(Default)]
struct State {
    placed: bool,
    disc: Rect,
    logo: Rect,
    art: Option<Rect>,
    art_key: String,
    cell: (u16, u16),
}

/// After each frame: place the artwork once per size, and clear it when
/// the splash is no longer on screen. Cheap enough to call every frame.
/// Paint a rect's cells with one background colour. Writing spaces from
/// the host's text layer is what actually removes sixel pixels: the image
/// lives in the cell area, and a text write replaces it.
fn erase_rect(out: &mut impl Write, r: Rect, bg: (u8, u8, u8)) -> std::io::Result<()> {
    if r.width == 0 || r.height == 0 {
        return Ok(());
    }
    write!(out, "\x1b[48;2;{};{};{}m", bg.0, bg.1, bg.2)?;
    for y in 0..r.height {
        write!(out, "\x1b[{};{}H", r.y + y + 1, r.x + 1)?;
        for _ in 0..r.width {
            out.write_all(b" ")?;
        }
    }
    out.write_all(b"\x1b[0m")
}

/// Before the frame is drawn: retire the splash pixels while the screen
/// about to be painted is still unknown, so the draw that follows owns
/// those cells instead of being clobbered by an erase.
pub fn pre_frame(
    splash_visible: bool,
    art_visible: bool,
    theme_bg: (u8, u8, u8),
    out: &mut impl Write,
) -> std::io::Result<()> {
    let Some(proto) = active_proto() else { return Ok(()) };
    let mut state = STATE.lock();
    let mut wrote = false;
    if !splash_visible && state.placed {
        match proto {
            Proto::Kitty => {
                write!(out, "{}{}", delete_escape(DISC_ID), delete_escape(LOGO_ID))?;
            }
            Proto::Sixel => {
                for r in [state.disc, state.logo] {
                    erase_rect(out, r, theme_bg)?;
                }
            }
        }
        state.placed = false;
        wrote = true;
    }
    if !art_visible {
        if let Some(rect) = state.art {
            match proto {
                Proto::Kitty => {
                    write!(out, "{}", delete_escape(ART_ID))?;
                }
                Proto::Sixel => erase_rect(out, rect, theme_bg)?,
            }
            state.art = None;
            state.art_key.clear();
            wrote = true;
        }
    }
    if wrote {
        out.flush()?;
    }
    Ok(())
}

pub fn post_frame(
    visible: bool,
    placed: &Placed,
    theme_bg: (u8, u8, u8),
    out: &mut impl Write,
) -> std::io::Result<()> {
    let Some(proto) = active_proto() else {
        // No protocol: nothing can be drawn, and any bookkeeping about a
        // previous drawing is retired so a later frame starts clean.
        let mut state = STATE.lock();
        state.placed = false;
        state.art = None;
        state.art_key.clear();
        return Ok(());
    };
    let mut state = STATE.lock();
    let mut wrote = false;

    // ---- splash group -------------------------------------------------
    // Sixel has no delete: the only way a drawing goes away is painting
    // over it. Any layout change therefore scrubs the old rects before
    // the new image goes down, so a resize or a late row can never leave
    // a ghost of the previous draw behind.
    let (cw, ch) = caps().cell();
    let scrub = |out: &mut dyn Write, rects: &[(Rect, u16, u16)]| -> std::io::Result<()> {
        match proto {
            Proto::Sixel => {
                for (r, px_w, px_h) in rects {
                    write!(
                        out,
                        "\x1b[{};{}H{}",
                        r.y + 1,
                        r.x + 1,
                        bg_sixel(*px_w as usize, *px_h as usize, theme_bg)
                    )?;
                }
                Ok(())
            }
            Proto::Kitty => {
                write!(out, "{}{}", delete_escape(DISC_ID), delete_escape(LOGO_ID))
            }
        }
    };
    let splash_want = visible && placed.disc.is_some() && placed.logo.is_some();
    if splash_want {
        let (disc, logo) = (placed.disc.unwrap(), placed.logo.unwrap());
        let same = state.placed
            && state.disc == disc
            && state.logo == logo
            && state.cell == (cw, ch);
        if !same {
            if state.placed {
                let old = [
                    (
                        state.disc,
                        state.disc.width * state.cell.0,
                        state.disc.height * state.cell.1,
                    ),
                    (
                        state.logo,
                        state.logo.width * state.cell.0,
                        state.logo.height * state.cell.1,
                    ),
                ];
                scrub(out, &old)?;
            }
            match proto {
                Proto::Kitty => {
                    let (dw, dh) = (
                        disc.width as usize * DENSITY_X as usize,
                        disc.height as usize * DENSITY_Y as usize,
                    );
                    let (lw, lh) = (
                        logo.width as usize * DENSITY_X as usize,
                        logo.height as usize * DENSITY_Y as usize,
                    );
                    write!(
                        out,
                        "{}{}",
                        image_escape(DISC_ID, dw, dh, &crate::ui::brand::disc_rgb(dw, dh), disc),
                        image_escape(
                            LOGO_ID,
                            lw,
                            lh,
                            &crate::ui::brand::wordmark_rgb(lw, lh),
                            logo
                        )
                    )?;
                }
                Proto::Sixel => {
                    // Exact device pixels, not an assumed cell size: the
                    // image fills its cell rect one-for-one.
                    let dims = |r: Rect| -> (usize, usize) {
                        let mut w = r.width as usize * cw as usize;
                        let mut h = r.height as usize * ch as usize;
                        while w * h > 900_000 && w > 8 && h > 8 {
                            w = (w / 2).max(8);
                            h = (h / 2).max(8);
                        }
                        (w, h)
                    };
                    let (dw, dh) = dims(disc);
                    let (lw, lh) = dims(logo);
                    let page = crate::ui::brand::page_bg();
                    write!(
                        out,
                        "\x1b[{};{}H{}\x1b[{};{}H{}",
                        disc.y + 1,
                        disc.x + 1,
                        sixel_escape_over(dw, dh, &crate::ui::brand::disc_rgb(dw, dh), Some(page)),
                        logo.y + 1,
                        logo.x + 1,
                        sixel_escape_over(
                            lw,
                            lh,
                            &crate::ui::brand::wordmark_rgb(lw, lh),
                            Some(page)
                        )
                    )?;
                }
            }
            wrote = true;
            state.placed = true;
            state.disc = disc;
            state.logo = logo;
            state.cell = (cw, ch);
        }
    } else if state.placed {
        match proto {
            Proto::Kitty => {
                write!(out, "{}{}", delete_escape(DISC_ID), delete_escape(LOGO_ID))?;
            }
            Proto::Sixel => {
                for r in [state.disc, state.logo] {
                    erase_rect(out, r, theme_bg)?;
                }
            }
        }
        state.placed = false;
        wrote = true;
    }

    // ---- album art ----------------------------------------------------
    // Independent of the splash: the panel shows on its own screens.
    let slot = crate::ui::artimg::current();
    let wanted_art = placed.art.and_then(|rect| {
        slot.filter(|(_, srect, _)| *srect == rect)
            .map(|(key, _, px)| (rect, key, px))
    });
    match wanted_art {
        Some((rect, key, px)) => {
            if state.art != Some(rect) || state.art_key != key {
                if let Some(old) = state.art {
                    if old != rect {
                        match proto {
                            Proto::Sixel => {
                                let (cw, ch) = caps().cell();
                                write!(
                                    out,
                                    "\x1b[{};{}H{}",
                                    old.y + 1,
                                    old.x + 1,
                                    bg_sixel(
                                        old.width as usize * cw as usize,
                                        old.height as usize * ch as usize,
                                        theme_bg
                                    )
                                )?;
                            }
                            Proto::Kitty => {
                                write!(out, "{}", delete_escape(ART_ID))?;
                            }
                        }
                    }
                }
                if let Some((_, sixel, rgb, dims)) = crate::ui::artimg::ready(rect) {
                    match proto {
                        Proto::Kitty => {
                            write!(
                                out,
                                "{}",
                                image_escape(ART_ID, dims.0, dims.1, &rgb, rect)
                            )?;
                        }
                        Proto::Sixel => {
                            write!(
                                out,
                                "\x1b[{};{}H{}",
                                rect.y + 1,
                                rect.x + 1,
                                sixel
                            )?;
                        }
                    }
                    state.art = Some(rect);
                    state.art_key = key;
                    wrote = true;
                    let _ = px;
                }
            }
        }
        None => {
            if state.art.is_some() {
                match proto {
                    Proto::Kitty => {
                        write!(out, "{}", delete_escape(ART_ID))?;
                    }
                    Proto::Sixel => {
                        if let Some(old) = state.art {
                            let (cw, ch) = caps().cell();
                            write!(
                                out,
                                "\x1b[{};{}H{}",
                                old.y + 1,
                                old.x + 1,
                                bg_sixel(
                                    old.width as usize * cw as usize,
                                    old.height as usize * ch as usize,
                                    theme_bg
                                )
                            )?;
                        }
                    }
                }
                state.art = None;
                state.art_key.clear();
                wrote = true;
            }
        }
    }

    if wrote {
        out.flush()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaving_the_splash_erases_cells_before_the_next_draw() {
        // Sixel has no delete: the pixels go away only when their cells
        // are rewritten. The erase must be a text write (spaces with the
        // theme background) issued before the next frame's cells are
        // drawn, or it hides what the draw just put there.
        *TEST_PROTO.lock() = Some(Proto::Sixel);
        *STATE.lock() = State::default();
        let disc = Rect::new(10, 4, 14, 7);
        let logo = Rect::new(8, 12, 24, 6);
        let placed = Placed {
            disc: Some(disc),
            logo: Some(logo),
            size: (160, 50),
            art: None,
        };
        let mut out = Vec::new();
        post_frame(true, &placed, (18, 20, 28), &mut out).unwrap();
        assert!(
            String::from_utf8_lossy(&out).contains("\x1bP0;1;0q"),
            "art was placed"
        );

        // Same layout again: nothing is redrawn (no doubling).
        let mut again = Vec::new();
        post_frame(true, &placed, (18, 20, 28), &mut again).unwrap();
        assert!(again.is_empty(), "an unchanged layout writes nothing");

        // Leaving: spaces in the theme colour over both rects.
        let mut clear = Vec::new();
        pre_frame(false, false, (18, 20, 28), &mut clear).unwrap();
        let text = String::from_utf8_lossy(&clear);
        assert!(text.contains("\x1b[48;2;18;20;28m"), "theme bg used");
        assert!(text.contains("              "), "14 spaces over the disc");
        assert!(text.contains("\x1b[5;11H"), "positions the disc top-left");
        assert!(!text.contains("\x1bP"), "no sixel block over fresh cells");
        assert!(!STATE.lock().placed);

        // A second pre_frame is silent.
        let mut twice = Vec::new();
        pre_frame(false, false, (18, 20, 28), &mut twice).unwrap();
        assert!(twice.is_empty());
        *TEST_PROTO.lock() = None;
    }

    #[test]
    fn da1_attribute_four_advertises_sixel() {
        // Windows Terminal answers with attribute 4 when sixel is on.
        assert!(da1_has_sixel("\x1b[?62;4;6;22c"));
        assert!(da1_has_sixel("\x1b[?1;2;4c"));
        // A host without sixel never reports 4.
        assert!(!da1_has_sixel("\x1b[?1;2c"));
        assert!(!da1_has_sixel("\x1b[?62;22c"));
        // Noise or a missing reply is not a capability.
        assert!(!da1_has_sixel(""));
        assert!(!da1_has_sixel("plain text"));
        assert!(!da1_has_sixel("\x1b[?4"));
    }

    #[test]
    fn cell_size_comes_from_the_host_report() {
        // CSI 16 t: ESC [ 6 ; height ; width t
        assert_eq!(parse_cell_size("\x1b[6;20;10t"), Some((10, 20)));
        assert_eq!(parse_cell_size("\x1b[?62;4c\x1b[6;18;9t"), Some((9, 18)));
        assert_eq!(parse_cell_size("\x1b[6;0;0t"), None);
        assert_eq!(parse_cell_size("\x1b[?1;2c"), None);
    }

    #[test]
    fn page_colour_pixels_stay_transparent() {
        // A navy page with one ink column: only the ink is encoded.
        let navy = (18u8, 20u8, 28u8);
        let mut rgb = Vec::new();
        for _ in 0..2 {
            for _ in 0..4 {
                rgb.extend_from_slice(&[navy.0, navy.1, navy.2]);
            }
        }
        // Bottom-right cell pixel is ink.
        let k = (2 * 4 - 1) * 3;
        rgb[k] = 255;
        rgb[k + 1] = 0;
        rgb[k + 2] = 0;
        let enc = sixel_escape_over(4, 2, &rgb, Some(navy));
        assert!(enc.contains("\x1bP0;1;0q"));
        assert!(enc.contains("#0;2;100;0;0"), "the ink colour is the palette");
        assert!(!enc.contains("18"), "no page-colour palette entry");
    }

    #[test]
    fn sixel_escape_carries_a_raster_header_and_palette() {
        let rgb: Vec<u8> = vec![255, 0, 0, 0, 0, 255, 255, 0, 0, 0, 0, 255];
        let enc = sixel_escape(2, 2, &rgb);
        assert!(enc.starts_with("\x1bP0;1;0q"), "DCS with P2=1 transparency");
        assert!(enc.contains("\"1;1;2;2"), "raster attributes");
        assert!(enc.contains("#0;2;"), "palette entry");
        assert!(enc.ends_with("\x1b\\"), "string terminator");
    }

    #[test]
    fn base64_matches_the_standard_alphabet() {
        assert_eq!(b64(b""), "");
        assert_eq!(b64(b"f"), "Zg==");
        assert_eq!(b64(b"fo"), "Zm8=");
        assert_eq!(b64(b"foo"), "Zm9v");
        assert_eq!(b64(b"foob"), "Zm9vYg==");
        assert_eq!(b64(b"fooba"), "Zm9vYmE=");
        assert_eq!(b64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn image_escape_places_by_id_and_chunks_long_payloads() {
        let rgb = vec![200u8; 200 * 200 * 3];
        let rect = Rect::new(3, 4, 20, 20);
        let esc = image_escape(7, 200, 200, &rgb, rect);
        assert!(esc.starts_with("\x1b[5;4H"), "cursor parks on the cell");
        assert!(esc.contains("f=32,s=200,v=200,a=T,i=7,c=20,r=20"));
        let chunks = esc.matches("\x1b_G").count();
        assert!(chunks > 1, "payload chunks: {chunks}");
        assert!(esc.contains("m=0;"), "the last chunk closes the transfer");
        assert!(delete_escape(7).contains("a=d,d=I,i=7"));
    }
}

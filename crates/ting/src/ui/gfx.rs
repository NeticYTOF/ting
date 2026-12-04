//! Graphics-protocol output for the splash artwork.
//!
//! On terminals that speak the kitty graphics protocol (kitty, WezTerm,
//! Ghostty) the disc and the wordmark are transmitted as true images at
//! 4× cell density — far sharper than any glyph art. Everywhere else the
//! splash keeps the supersampled half-block renderer, so nothing ever
//! looks pixelated. `TING_NO_GRAPHICS=1` forces the glyph path.

use ratatui::layout::Rect;
use std::io::Write;

const DISC_ID: u32 = 0x74696e67;
const LOGO_ID: u32 = 0x74696e68;
/// Pixels per cell: 4 across, 8 down — square pixels on a 1:2 cell.
pub const DENSITY_X: u16 = 4;
pub const DENSITY_Y: u16 = 8;

/// Whether the terminal speaks the kitty graphics protocol.
pub fn kitty_supported() -> bool {
    static ONCE: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        if std::env::var_os("TING_NO_GRAPHICS")
            .map(|v| v != "0")
            .unwrap_or(false)
        {
            return false;
        }
        if std::env::var_os("KITTY_WINDOW_ID").is_some() {
            return true;
        }
        let term = std::env::var("TERM")
            .unwrap_or_default()
            .to_ascii_lowercase();
        if term.contains("kitty") || term.contains("ghostty") {
            return true;
        }
        let prog = std::env::var("TERM_PROGRAM")
            .unwrap_or_default()
            .to_ascii_lowercase();
        matches!(prog.as_str(), "wezterm" | "ghostty" | "kitty")
    });
    *ONCE
}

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

/// Windows Terminal 1.22+ (and foot/wezterm-ish hosts) speak sixel.
/// `WT_SESSION` identifies Windows Terminal; `TING_SIXEL=1` forces it and
/// `TING_NO_GRAPHICS=1` disables every protocol.
pub fn sixel_supported() -> bool {
    static ONCE: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        if std::env::var_os("TING_NO_GRAPHICS")
            .map(|v| v != "0")
            .unwrap_or(false)
        {
            return false;
        }
        if std::env::var_os("TING_SIXEL")
            .map(|v| v != "0")
            .unwrap_or(false)
        {
            return true;
        }
        // kitty-protocol hosts get the sharper path instead.
        if kitty_supported() {
            return false;
        }
        if std::env::var_os("WT_SESSION").is_some() {
            return true;
        }
        let term = std::env::var("TERM").unwrap_or_default().to_ascii_lowercase();
        term.contains("sixel") || term == "foot" || term.starts_with("foot-")
    });
    *ONCE
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Proto {
    Kitty,
    Sixel,
}

fn active_proto() -> Option<Proto> {
    static ONCE: std::sync::LazyLock<Option<Proto>> = std::sync::LazyLock::new(|| {
        use std::io::IsTerminal;
        // Never emit graphics into a pipe: tests and redirects keep the
        // glyph fallback and their text frames.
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

/// True when either graphics protocol is live (the cell layer then keeps
/// the artwork bands blank).
pub fn graphics_active() -> bool {
    active_proto().is_some()
}

/// Palette + per-pixel indices for sixel. Exact colours while they fit
/// in 255 registers; beyond that a 6-level-per-channel cube keeps the
/// gradients smooth.
fn sixel_indices(rgb: &[u8]) -> (Vec<(u8, u8, u8)>, Vec<u8>) {
    use std::collections::HashMap;
    let px = rgb.len() / 3;
    let mut map: HashMap<u32, u8> = HashMap::new();
    let mut palette: Vec<(u8, u8, u8)> = Vec::new();
    let quant = |c: u8| -> u8 { ((c as u16 * 5) / 255 * 255 / 5) as u8 };
    let mut idx = Vec::with_capacity(px);
    let mut exact = true;
    for i in 0..px {
        let (r, g, b) = (rgb[i * 3], rgb[i * 3 + 1], rgb[i * 3 + 2]);
        if exact {
            let key = ((r as u32) << 16) | ((g as u32) << 8) | b as u32;
            if let Some(&k) = map.get(&key) {
                idx.push(k);
                continue;
            }
            if palette.len() < 255 {
                let k = palette.len() as u8;
                palette.push((r, g, b));
                map.insert(key, k);
                idx.push(k);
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
        idx.push(k);
    }
    (palette, idx)
}

fn sixel_escape(w: usize, h: usize, rgb: &[u8]) -> String {
    if w == 0 || h == 0 || rgb.len() < w * h * 3 {
        return String::new();
    }
    let (palette, idx) = sixel_indices(rgb);
    let mut out = String::with_capacity(w * h / 4 + 1024);
    out.push_str("\x1bPq");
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
                    if y < h && idx[y * w + x] as usize == pi {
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
                    if y < h && idx[y * w + x] as usize == pi {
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
}

static STATE: std::sync::LazyLock<parking_lot::Mutex<State>> =
    std::sync::LazyLock::new(|| parking_lot::Mutex::new(State::default()));

#[derive(Default)]
struct State {
    placed: bool,
    disc: Rect,
    logo: Rect,
}

/// After each frame: place the artwork once per size, and clear it when
/// the splash is no longer on screen. Cheap enough to call every frame.
pub fn post_frame(
    visible: bool,
    placed: &Placed,
    theme_bg: (u8, u8, u8),
    out: &mut impl Write,
) -> std::io::Result<()> {
    let proto = active_proto();
    let mut state = STATE.lock();
    let wanted = visible && proto.is_some() && placed.disc.is_some() && placed.logo.is_some();
    if !wanted {
        if state.placed {
            match proto {
                Some(Proto::Kitty) => {
                    write!(out, "{}{}", delete_escape(DISC_ID), delete_escape(LOGO_ID))?;
                }
                Some(Proto::Sixel) => {
                    // Scrub the pixels with solid background blocks.
                    for r in [state.disc, state.logo] {
                        write!(
                            out,
                            "\x1b[{};{}H{}",
                            r.y + 1,
                            r.x + 1,
                            bg_sixel(
                                r.width as usize * DENSITY_X as usize,
                                r.height as usize * DENSITY_Y as usize,
                                theme_bg
                            )
                        )?;
                    }
                }
                None => {}
            }
            out.flush()?;
            state.placed = false;
        }
        return Ok(());
    }
    let (disc, logo) = (placed.disc.unwrap(), placed.logo.unwrap());
    let same_size =
        state.placed && state.disc == disc && state.logo == logo;
    if same_size {
        return Ok(());
    }
    match proto.unwrap() {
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
                image_escape(LOGO_ID, lw, lh, &crate::ui::brand::wordmark_rgb(lw, lh), logo)
            )?;
        }
        Proto::Sixel => {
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
                "\x1b[{};{}H{}\x1b[{};{}H{}",
                disc.y + 1,
                disc.x + 1,
                sixel_escape(dw, dh, &crate::ui::brand::disc_rgb(dw, dh)),
                logo.y + 1,
                logo.x + 1,
                sixel_escape(lw, lh, &crate::ui::brand::wordmark_rgb(lw, lh))
            )?;
        }
    }
    out.flush()?;
    *state = State {
        placed: true,
        disc,
        logo,
    };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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

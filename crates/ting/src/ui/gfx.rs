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

/// What the splash draw recorded for the graphics pass.
#[derive(Default, Clone, Copy)]
pub struct Placed {
    pub disc: Option<Rect>,
    pub logo: Option<Rect>,
    pub size: (u16, u16),
}

static STATE: std::sync::LazyLock<parking_lot::Mutex<(bool, usize, usize)>> =
    std::sync::LazyLock::new(|| parking_lot::Mutex::new((false, 0, 0)));

/// After each frame: place the artwork once per size, and clear it when
/// the splash is no longer on screen. Cheap enough to call every frame.
pub fn post_frame(
    visible: bool,
    placed: &Placed,
    theme_bg: (u8, u8, u8),
    out: &mut impl Write,
) -> std::io::Result<()> {
    let mut state = STATE.lock();
    let wanted = visible && kitty_supported() && placed.disc.is_some() && placed.logo.is_some();
    if !wanted {
        if state.0 {
            write!(out, "{}{}", delete_escape(DISC_ID), delete_escape(LOGO_ID))?;
            out.flush()?;
            state.0 = false;
        }
        return Ok(());
    }
    let (disc, logo) = (placed.disc.unwrap(), placed.logo.unwrap());
    let same_size = state.0 && state.1 == disc.width as usize && state.2 == disc.height as usize;
    if same_size {
        return Ok(());
    }
    let _ = theme_bg;
    let disc_rgb = crate::ui::brand::disc_rgb(
        disc.width as usize * DENSITY_X as usize,
        disc.height as usize * DENSITY_Y as usize,
    );
    let logo_rgb = crate::ui::brand::wordmark_rgb(
        logo.width as usize * DENSITY_X as usize,
        logo.height as usize * DENSITY_Y as usize,
    );
    write!(
        out,
        "{}{}",
        image_escape(
            DISC_ID,
            disc.width as usize * DENSITY_X as usize,
            disc.height as usize * DENSITY_Y as usize,
            &disc_rgb,
            disc
        ),
        image_escape(
            LOGO_ID,
            logo.width as usize * DENSITY_X as usize,
            logo.height as usize * DENSITY_Y as usize,
            &logo_rgb,
            logo
        )
    )?;
    out.flush()?;
    *state = (true, disc.width as usize, disc.height as usize);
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

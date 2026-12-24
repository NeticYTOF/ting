//! Cover art as real pixels: the album panel hands the same sixel/kitty
//! encoders the splash uses a square, uncropped, area-averaged cover.
//! Decoding happens off the UI thread; the encoded escape is cached per
//! (track, size) and placed by the post-frame pass.

use parking_lot::Mutex;
use ratatui::layout::Rect;
use std::sync::{Arc, LazyLock};

pub struct Slot {
    pub rect: Rect,
    pub key: String,
    pub px: (usize, usize),
    pub sixel: Arc<String>,
    pub rgb: Arc<Vec<u8>>,
}

static SLOT: LazyLock<Mutex<Option<Slot>>> = LazyLock::new(|| Mutex::new(None));
static PENDING: LazyLock<Mutex<Option<String>>> = LazyLock::new(|| Mutex::new(None));

/// The last cover that could not be read, so a frame loop asks once and not
/// sixty times a second.
static FAILED: LazyLock<Mutex<Option<String>>> = LazyLock::new(|| Mutex::new(None));

/// A ready cover: sixel escape, raw RGB for the kitty path, pixel size.
pub type Ready = (Rect, Arc<String>, Arc<Vec<u8>>, (usize, usize));

/// The cover ready for a rect, if the size matches what is cached.
pub fn ready(rect: Rect) -> Option<Ready> {
    let slot = SLOT.lock();
    let slot = slot.as_ref()?;
    if slot.rect.width != rect.width || slot.rect.height != rect.height {
        return None;
    }
    Some((
        rect,
        slot.sixel.clone(),
        slot.rgb.clone(),
        slot.px,
    ))
}

/// The cached slot's rect and key, for the placement pass to notice change.
pub fn current() -> Option<(String, Rect, (usize, usize))> {
    SLOT
        .lock()
        .as_ref()
        .map(|s| (s.key.clone(), s.rect, s.px))
}

/// Ask for a cover for `track` at `px` device pixels (square). Cheap to
/// call every frame: it returns immediately when that key is done or
/// already loading. False when this track turned out to have no cover.
pub fn ensure(track: &ting_core::Track, rect: Rect, px: (usize, usize)) -> bool {
    let key = format!("{}@{}x{}", track.id, px.0, px.1);
    if let Some(slot) = SLOT.lock().as_ref() {
        if slot.key == key && slot.px == px {
            return true;
        }
    }
    if FAILED.lock().as_deref() == Some(key.as_str()) {
        return false;
    }
    {
        let mut pending = PENDING.lock();
        if pending.as_deref() == Some(key.as_str()) {
            return true;
        }
        *pending = Some(key.clone());
    }
    let path = track
        .art_path
        .clone()
        .or_else(|| track.path.as_ref().map(|p| p.to_string_lossy().to_string()));
    let Some(path) = path else {
        *PENDING.lock() = None;
        *FAILED.lock() = Some(key);
        return false;
    };
    let px_for_job = px;
    let key_for_job = key;
    tokio::task::spawn_blocking(move || {
        let Some((w, h, rgb)) = load_cover(&path, px_for_job) else {
            let mut pending = PENDING.lock();
            if pending.as_deref() == Some(key_for_job.as_str()) {
                *pending = None;
            }
            *FAILED.lock() = Some(key_for_job);
            return;
        };
        let sixel = crate::ui::gfx::sixel_cover(w, h, &rgb);
        // Skipped past while this one was decoding: the newer cover wins.
        let mut pending = PENDING.lock();
        if pending.as_deref() != Some(key_for_job.as_str()) {
            return;
        }
        *pending = None;
        drop(pending);
        *SLOT.lock() = Some(Slot {
            rect,
            key: key_for_job,
            px: px_for_job,
            sixel: Arc::new(sixel),
            rgb: Arc::new(rgb),
        });
    });
    true
}

/// Decode a cover (image file or embedded in the media file) and resize
/// it to exactly `px` square: cover-cropped is never allowed, so the
/// longest side wins and the square is area-averaged from the whole
/// frame — the art stays square and uncropped.
pub(crate) fn load_cover(path: &str, px: (usize, usize)) -> Option<(usize, usize, Vec<u8>)> {
    use image::imageops::FilterType;
    let bytes = cover_bytes(path)?;
    let img = image::load_from_memory(&bytes).ok()?;
    let side = px.0.min(px.1).max(16) as u32;
    // Pad to a square instead of cropping: letterbox with the page colour.
    let square = square_unpadded(&img);
    let resized = image::imageops::resize(&square.to_rgba8(), side, side, FilterType::Triangle);
    let rgb = image::DynamicImage::ImageRgba8(resized).to_rgb8();
    Some((side as usize, side as usize, rgb.into_raw()))
}

/// The cover's bytes: an image file directly, or the embedded picture.
fn cover_bytes(path: &str) -> Option<Vec<u8>> {
    let p = std::path::Path::new(path);
    if !p.exists() {
        return None;
    }
    if let Ok(reader) = image::ImageReader::open(p) {
        if let Ok(img) = reader.decode() {
            let mut out = std::io::Cursor::new(Vec::new());
            let rgb = img.to_rgb8();
            image::DynamicImage::ImageRgb8(rgb)
                .write_to(&mut out, image::ImageFormat::Png)
                .ok()?;
            return Some(out.into_inner());
        }
    }
    use lofty::file::TaggedFileExt;
    let tagged = lofty::probe::Probe::open(p).ok()?.read().ok()?;
    for tag in tagged.tags() {
        if let Some(pic) = tag.pictures().first() {
            return Some(pic.data().to_vec());
        }
    }
    None
}

/// Keep the whole frame: a square canvas padded with the page colour (not
/// transparent black, which composites to a dark square) when the cover
/// is not square — never crop the art.
fn square_unpadded(img: &image::DynamicImage) -> image::DynamicImage {
    let (w, h) = (img.width(), img.height());
    if w == h {
        return img.clone();
    }
    let side = w.max(h);
    let (br, bg, bb) = crate::ui::brand::page_bg();
    let mut canvas = image::RgbaImage::from_pixel(side, side, image::Rgba([br, bg, bb, 255]));
    let ox = ((side - w) / 2) as i64;
    let oy = ((side - h) / 2) as i64;
    image::imageops::overlay(&mut canvas, &img.to_rgba8(), ox, oy);
    image::DynamicImage::ImageRgba8(canvas)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn an_unreadable_cover_is_asked_for_once() {
        let track = ting_core::Track::local("/no/such/song.mp3".into());
        let rect = Rect::new(0, 0, 10, 5);
        assert!(ensure(&track, rect, (100, 100)), "still looking");
        for _ in 0..200 {
            if !ensure(&track, rect, (100, 100)) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        assert!(!ensure(&track, rect, (100, 100)), "settled: no cover");
        assert!(PENDING.lock().is_none());
    }

    #[test]
    fn covers_are_squared_not_cropped() {
        // A wide cover gains transparent bands instead of losing its
        // edges; the art keeps its proportions inside the square.
        let img = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
            8,
            4,
            image::Rgb([200, 10, 10]),
        ));
        let sq = square_unpadded(&img);
        assert_eq!((sq.width(), sq.height()), (8, 8));
        let rgba = sq.to_rgba8();
        let (br, bg, bb) = crate::ui::brand::page_bg();
        let pad = rgba.get_pixel(0, 0);
        assert_eq!(
            (pad[0], pad[1], pad[2], pad[3]),
            (br, bg, bb, 255),
            "padding is the page colour, not transparent black"
        );
        assert_eq!(rgba.get_pixel(0, 2)[3], 255, "art row is opaque");
        assert_eq!(rgba.get_pixel(0, 2)[0], 200, "art keeps its colour");
    }
}

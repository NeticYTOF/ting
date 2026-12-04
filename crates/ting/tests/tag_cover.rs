//! Dressing a download: after the engine finishes, the file must carry
//! the catalogue's title/artist/album and its square cover.

use lofty::file::TaggedFileExt;
use lofty::tag::Accessor;
use std::path::PathBuf;

/// 2×2 PNG, enough to prove the cover round-trips.
const PNG_2X2: &[u8] = &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x02, 0x08, 0x06, 0x00, 0x00, 0x00, 0x72, 0xB6, 0x0D, 0x24, 0x00, 0x00, 0x00, 0x11, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x38, 0xA1, 0x61, 0xF3, 0x1F, 0x84, 0x19, 0x60, 0x0C, 0x00, 0x4C, 0xAC, 0x08, 0xAD, 0x5B, 0xF2, 0x87, 0x8D, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82];

fn ffmpeg() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("TING_FFMPEG") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
    }
    let local = std::env::var_os("LOCALAPPDATA")?;
    let p = PathBuf::from(local).join("ting").join("bin").join("ffmpeg.exe");
    p.is_file().then_some(p)
}

#[test]
fn dressed_file_reads_back_with_tags_and_square_cover() {
    let Some(ff) = ffmpeg() else {
        eprintln!("skipping: no ffmpeg on this host");
        return;
    };
    let dir = std::env::temp_dir().join(format!("ting-dress-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("download.mp3");
    let ok = std::process::Command::new(&ff)
        .args(["-f", "lavfi", "-i", "sine=frequency=440:duration=0.4", "-y"])
        .arg(&file)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !ok {
        eprintln!("skipping: ffmpeg could not mint a test mp3");
        return;
    }
    ting::tag_edit::write_tags_full(&file, "DNA.", "Kendrick Lamar", "DAMN.").unwrap();
    ting::tag_edit::write_cover(&file, PNG_2X2.to_vec()).unwrap();

    let tagged = lofty::probe::Probe::open(&file).unwrap().read().unwrap();
    let tag = tagged.primary_tag().expect("a tag after dressing");
    assert_eq!(tag.title().as_deref(), Some("DNA."));
    assert_eq!(tag.artist().as_deref(), Some("Kendrick Lamar"));
    assert_eq!(tag.album().as_deref(), Some("DAMN."));
    let pic = tag.pictures().first().expect("an embedded cover");
    assert_eq!(pic.mime_type(), Some(&lofty::picture::MimeType::Png));
    assert_eq!(pic.data(), PNG_2X2);

    let _ = std::fs::remove_dir_all(&dir);
}

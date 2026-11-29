//! Tag editor lite: safe, reversible writes of title and artist.
//!
//! lofty writes tags in place, so we first copy the file to a sibling temp
//! path, write the tags there, then atomically rename over the original.
//! A failed write leaves the original untouched.

use std::path::Path;

/// Write title/artist into a media file safely. Returns the previous values
/// so the caller can offer undo.
pub fn write_tags(path: &Path, title: &str, artist: &str) -> Result<(String, String), String> {
    use lofty::config::WriteOptions;
    use lofty::file::{AudioFile, TaggedFileExt};
    use lofty::tag::{ItemKey, ItemValue, Tag, TagItem};

    let tagged = lofty::probe::Probe::open(path)
        .map_err(|e| format!("couldn't open the file: {e}"))?
        .read()
        .map_err(|e| format!("couldn't read the tags: {e}"))?;
    let old_title = tagged
        .tags()
        .first()
        .and_then(|t| t.get_string(&lofty::tag::ItemKey::TrackTitle))
        .unwrap_or_default()
        .to_string();
    let old_artist = tagged
        .tags()
        .first()
        .and_then(|t| t.get_string(&lofty::tag::ItemKey::TrackArtist))
        .unwrap_or_default()
        .to_string();

    // Work on a copy so a failure never damages the original.
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("media");
    let tmp = path.with_file_name(format!(
        "{}.ting-tmp-{}.{ext}",
        path.file_stem().map(|s| s.to_string_lossy()).unwrap_or_default(),
        std::process::id()
    ));
    std::fs::copy(path, &tmp).map_err(|e| format!("couldn't make a safe copy: {e}"))?;
    let result = (|| -> Result<(), String> {
        let mut file = lofty::probe::Probe::open(&tmp)
            .map_err(|e| e.to_string())?
            .read()
            .map_err(|e| e.to_string())?;
        let tag_type = file
            .tags()
            .first()
            .map(|t| t.tag_type())
            .unwrap_or_else(|| {
                use lofty::file::FileType;
                FileType::from_path(&tmp)
                    .map(|ft| ft.primary_tag_type())
                    .unwrap_or(lofty::tag::TagType::Id3v2)
            });
        let mut tag = Tag::new(tag_type);
        for (key, value) in [(ItemKey::TrackTitle, title), (ItemKey::TrackArtist, artist)] {
            if !value.trim().is_empty() {
                tag.insert(TagItem::new(key, ItemValue::Text(value.to_string())));
            }
        }
        file.insert_tag(tag);
        let mut handle = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&tmp)
            .map_err(|e| e.to_string())?;
        file.save_to(&mut handle, WriteOptions::default())
            .map_err(|e| e.to_string())?;
        Ok(())
    })();
    if let Err(err) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("couldn't write the tags: {err}"));
    }
    if let Err(err) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("couldn't replace the file safely: {err}"));
    }
    Ok((old_title, old_artist))
}

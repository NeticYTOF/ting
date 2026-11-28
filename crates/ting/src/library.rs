//! Library scanning + cache. Scans runs in background tasks; the UI always
//! shows the last snapshot immediately (instant startup) and merges updates.

use lofty::file::{AudioFile, TaggedFileExt};
use lofty::tag::Accessor;
use std::path::{Path, PathBuf};
use ting_core::{Library, Track};

const AUDIO_EXTS: &[&str] = &[
    "mp3", "m4a", "flac", "ogg", "opus", "wav", "aac", "wma", "aiff",
];
const CACHE_FILE: &str = "library-cache.json";

pub fn scan(music_dirs: &[PathBuf]) -> Library {
    let mut tracks = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for root in music_dirs {
        if !root.as_os_str().is_empty() && root.is_dir() {
            walk(root, &mut tracks, &mut seen);
        }
    }
    tracks.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    Library {
        tracks,
        root: music_dirs.first().cloned().unwrap_or_default(),
        version: 1,
    }
}

fn walk(dir: &Path, out: &mut Vec<Track>, seen: &mut std::collections::HashSet<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if seen.contains(&path) {
            continue;
        }
        if path.is_dir() {
            walk(&path, out, seen);
        } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            if AUDIO_EXTS.contains(&ext.to_lowercase().as_str()) {
                seen.insert(path.clone());
                out.push(read_track(&path));
            }
        }
    }
}

fn read_track(path: &Path) -> Track {
    let mut track = Track::local(path.to_path_buf());
    match lofty::probe::Probe::open(path).and_then(|p| p.read()) {
        Ok(tagged) => {
            let properties = tagged.properties();
            track.duration_secs = properties.duration().as_secs_f64();
            for tag in tagged.tags() {
                if let Some(title) = tag.title() {
                    if !title.is_empty() {
                        track.title = title.to_string();
                    }
                }
                if let Some(artist) = tag.artist() {
                    if !artist.is_empty() {
                        track.artist = artist.to_string();
                    }
                }
                if let Some(album) = tag.album() {
                    if !album.is_empty() {
                        track.album = album.to_string();
                    }
                }
                if let Some(_pic) = tag.pictures().first() {
                    track.art_path = Some(path.to_string_lossy().to_string());
                }
            }
        }
        Err(_) => {}
    }
    track
}

pub fn cache_path() -> PathBuf {
    ting_core::ting_dir().join(CACHE_FILE)
}

pub fn load_cached() -> Option<Library> {
    let path = cache_path();
    let bytes = std::fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

pub fn save_cache(lib: &Library) {
    let _ = ting_core::paths::ensure_ting_dir();
    if let Ok(bytes) = serde_json::to_vec(lib) {
        let tmp = cache_path().with_extension("tmp");
        if std::fs::write(&tmp, bytes).is_ok() {
            let _ = std::fs::rename(&tmp, cache_path());
        }
    }
}

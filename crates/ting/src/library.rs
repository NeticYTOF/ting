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

/// Problems found while scanning, in user-facing words. Empty means clean.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScanReport {
    /// e.g. "your Music folder is missing — press o to point ting at the right place"
    pub warnings: Vec<String>,
    /// How many audio files were added.
    pub found: usize,
}

/// Friendly scan: returns the library plus anything worth telling the user.
pub fn scan_with_report(music_dirs: &[PathBuf]) -> (Library, ScanReport) {
    let tag_cache = load_tag_cache();
    let mut tracks = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut unreadable = 0usize;
    let mut any_dir = false;
    let mut missing: Vec<&PathBuf> = Vec::new();
    let mut new_cache = tag_cache.clone();
    let mut cache_dirty = 0usize;
    for root in music_dirs {
        if root.as_os_str().is_empty() {
            continue;
        }
        if !root.is_dir() {
            missing.push(root);
            continue;
        }
        any_dir = true;
        cache_dirty += walk(
            root,
            &mut tracks,
            &mut seen,
            &mut unreadable,
            &tag_cache,
            &mut new_cache,
        );
    }
    if cache_dirty > 0 && !new_cache.is_empty() {
        save_tag_cache(&new_cache);
    }
    // Overlapping music folders can reach the same file twice (shared
    // folders, junctions, symlinks). Keep one copy of each track id.
    let before = tracks.len();
    let mut ids = std::collections::HashSet::new();
    tracks.retain(|t| ids.insert(t.id.clone()));
    let duplicates = before - tracks.len();
    tracks.sort_by_key(|t| t.title.to_lowercase());
    let lib = Library {
        tracks,
        root: music_dirs.first().cloned().unwrap_or_default(),
        version: 1,
    };

    let mut warnings = Vec::new();
    let found = lib.tracks.len();
    for gone in &missing {
        warnings.push(format!(
            "couldn't open {} — it may have moved; press o to point ting at the right place",
            friendly_dir(gone)
        ));
    }
    if any_dir && lib.tracks.is_empty() {
        warnings.push(
            "your folders are there but hold no music — press F to fetch a link, or add songs and press R".into(),
        );
    }
    if !any_dir && !missing.is_empty() {
        warnings.push(
            "no music found anywhere — press F to fetch a link, or o to add your folders".into(),
        );
    }
    if unreadable > 0 && !lib.tracks.is_empty() {
        warnings.push(format!(
            "skipped {} folder{} it couldn't read — permissions may need a look",
            unreadable,
            if unreadable == 1 { "" } else { "s" }
        ));
    }
    if duplicates > 0 {
        warnings.push(format!(
            "found {duplicates} duplicate{} — kept one copy of each",
            if duplicates == 1 { "" } else { "s" }
        ));
    }
    (lib, ScanReport { warnings, found })
}

/// Old signature kept for cache paths that only need the library.
pub fn scan(music_dirs: &[PathBuf]) -> Library {
    scan_with_report(music_dirs).0
}

/// Cheap fingerprint of all music folders: file count plus newest mtime.
/// Polling this is enough to notice added/removed files without a full scan.
pub fn folder_signature(dirs: &[std::path::PathBuf]) -> (usize, u64) {
    fn walk(path: &std::path::Path, count: &mut usize, newest: &mut u64) {
        let Ok(entries) = std::fs::read_dir(path) else {
            return;
        };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_dir() {
                walk(&entry.path(), count, newest);
            } else {
                *count += 1;
                if let Ok(modified) = meta.modified() {
                    if let Ok(ms) = modified.duration_since(std::time::UNIX_EPOCH) {
                        *newest = (*newest).max(ms.as_millis() as u64);
                    }
                }
            }
        }
    }
    let mut count = 0;
    let mut newest = 0;
    for dir in dirs {
        walk(dir, &mut count, &mut newest);
    }
    (count, newest)
}

/// Test-visible wrapper for the folder watcher signature.
pub fn test_folder_signature(dirs: &[std::path::PathBuf]) -> (usize, u64) {
    folder_signature(dirs)
}

/// Path + modified-time -> parsed Track, so rescans of unchanged files
/// skip tag parsing entirely. This is the 10k-track quick-scan: only
/// files that changed (or are new) pay the probe cost.
fn tag_cache_path() -> PathBuf {
    ting_core::ting_dir().join("tag-cache.json")
}

fn load_tag_cache() -> std::collections::HashMap<String, (u64, Track)> {
    std::fs::read(tag_cache_path())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save_tag_cache(cache: &std::collections::HashMap<String, (u64, Track)>) {
    if let Ok(bytes) = serde_json::to_vec(cache) {
        let _ = ting_core::paths::ensure_ting_dir();
        let tmp = tag_cache_path().with_extension("tmp");
        if std::fs::write(&tmp, bytes).is_ok() {
            let _ = std::fs::rename(&tmp, tag_cache_path());
        }
    }
}

fn friendly_dir(p: &Path) -> String {
    let shown = p
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| p.to_string_lossy().to_string());
    format!(" {shown} ")
}
fn walk(
    dir: &Path,
    out: &mut Vec<Track>,
    seen: &mut std::collections::HashSet<PathBuf>,
    unreadable: &mut usize,
    old_cache: &std::collections::HashMap<String, (u64, Track)>,
    new_cache: &mut std::collections::HashMap<String, (u64, Track)>,
) -> usize {
    let mut dirty = 0usize;
    let Ok(entries) = std::fs::read_dir(dir) else {
        *unreadable += 1;
        return dirty;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if seen.contains(&path) {
            continue;
        }
        if path.is_dir() {
            dirty += walk(&path, out, seen, unreadable, old_cache, new_cache);
        } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            if AUDIO_EXTS.contains(&ext.to_lowercase().as_str()) {
                seen.insert(path.clone());
                let key = path.to_string_lossy().to_string();
                let mtime = entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                match old_cache.get(&key).filter(|(m, _)| *m == mtime) {
                    Some((_, t)) => out.push(t.clone()),
                    None => {
                        let t = read_track(&path);
                        out.push(t.clone());
                        new_cache.insert(key, (mtime, t));
                        dirty += 1;
                    }
                }
            }
        }
    }
    dirty
}

/// Uploader tags often carry a channel name instead of the act:
/// "KendrickLamarVEVO" or "Kendrick Lamar - Topic". Strip the channel
/// suffix and split the camel-cased name back into words, so the artist
/// column reads "Kendrick Lamar" and the row never truncates into
/// "KendrickLamar".
fn tidy_artist(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    for suffix in [" - Topic", "- Topic", " - topic", "VEVO", "vevo"] {
        if let Some(stripped) = s.strip_suffix(suffix) {
            s = stripped.trim_end().to_string();
        }
    }
    if s.contains(' ') {
        return s;
    }
    // Camel case: insert a space wherever a lower-case letter meets an
    // upper-case one ("KendrickLamar" → "Kendrick Lamar").
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len() + 4);
    for (i, c) in chars.iter().enumerate() {
        if i > 0 && c.is_uppercase() && chars[i - 1].is_lowercase() {
            out.push(' ');
        }
        out.push(*c);
    }
    out.trim().to_string()
}

fn read_track(path: &Path) -> Track {
    let mut track = Track::local(path.to_path_buf());
    if let Ok(tagged) = lofty::probe::Probe::open(path).and_then(|p| p.read()) {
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
                    track.artist = tidy_artist(&artist);
                }
            }
            if let Some(album) = tag.album() {
                if !album.is_empty() {
                    track.album = album.to_string();
                }
            }
            if !tag.pictures().is_empty() {
                track.art_path = Some(path.to_string_lossy().to_string());
            }
        }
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

#[cfg(test)]
mod tidy_tests {
    use super::tidy_artist;

    #[test]
    fn uploader_names_read_as_people() {
        assert_eq!(tidy_artist("KendrickLamarVEVO"), "Kendrick Lamar");
        assert_eq!(tidy_artist("Kendrick Lamar - Topic"), "Kendrick Lamar");
        assert_eq!(tidy_artist("Kendrick Lamar"), "Kendrick Lamar");
        assert_eq!(tidy_artist("TameImpala"), "Tame Impala");
        assert_eq!(tidy_artist("AC/DC"), "AC/DC");
    }
}

//! Playlists: named lists of track ids persisted as one JSON file.
//! Safe with a partially-missing library: play resolves ids lazily so
//! deleted files just drop out.

use crate::paths::ensure_ting_dir;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Playlists {
    /// Playlist name -> ordered track ids.
    pub lists: BTreeMap<String, Vec<String>>,
}

impl Playlists {
    pub fn path() -> std::path::PathBuf {
        crate::paths::ting_dir().join("playlists.json")
    }

    pub fn load() -> Self {
        if let Ok(text) = std::fs::read_to_string(Self::path()) {
            if let Ok(p) = serde_json::from_str(&text) {
                return p;
            }
        }
        Self::default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let dir = ensure_ting_dir()?;
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(dir.join("playlists.json"), text)
    }

    pub fn create(&mut self, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() || self.lists.contains_key(name) {
            return false;
        }
        self.lists.insert(name.to_string(), Vec::new());
        true
    }

    pub fn rename(&mut self, old: &str, new: &str) -> bool {
        let new = new.trim();
        if new.is_empty() || self.lists.contains_key(new) {
            return false;
        }
        if let Some(ids) = self.lists.remove(old) {
            self.lists.insert(new.to_string(), ids);
            return true;
        }
        false
    }

    /// Append a track to a playlist, creating the playlist when missing.
    pub fn add(&mut self, name: &str, track_id: &str) {
        self.lists
            .entry(name.trim().to_string())
            .or_default()
            .push(track_id.to_string());
    }

    pub fn remove_track(&mut self, name: &str, track_id: &str) {
        if let Some(ids) = self.lists.get_mut(name) {
            ids.retain(|id| id != track_id);
        }
    }

    pub fn delete(&mut self, name: &str) {
        self.lists.remove(name);
    }

    pub fn names(&self) -> Vec<String> {
        self.lists.keys().cloned().collect()
    }

    /// Move a track within a playlist. Returns false when out of range.
    pub fn move_track(&mut self, name: &str, from: usize, to: usize) -> bool {
        let Some(v) = self.lists.get_mut(name) else {
            return false;
        };
        if from >= v.len() || to >= v.len() {
            return false;
        }
        let item = v.remove(from);
        v.insert(to, item);
        true
    }

    /// Delete a playlist, returning its tracks so a moment of regret can
    /// be undone with `restore`.
    pub fn delete_with_undo(&mut self, name: &str) -> Option<Vec<String>> {
        self.lists.remove(name)
    }

    /// Bring back a playlist removed moments ago.
    pub fn restore(&mut self, name: &str, tracks: Vec<String>) {
        if !tracks.is_empty() {
            self.lists.insert(name.to_string(), tracks);
        }
    }

    /// Import an .m3u/.m3u8 playlist: each non-comment line is a path or
    /// relative path; absolute/deepest-dotdirs are resolved later against
    /// the library by the caller. Returns count of entries imported.
    pub fn import_m3u(&mut self, name: &str, text: &str) -> usize {
        let mut ids = Vec::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            ids.push(line.to_string());
        }
        let n = ids.len();
        self.lists
            .entry(name.trim().to_string())
            .or_default()
            .extend(ids);
        n
    }

    /// Export a playlist as .m3u text with an `#EXTM3U` header. Plain by
    /// design — the library maps these ids back to real files on import.
    pub fn export_m3u(&self, name: &str) -> Option<String> {
        let tracks = self.lists.get(name)?;
        let mut out = String::from("#EXTM3U\n");
        for id in tracks {
            out.push_str(id);
            out.push('\n');
        }
        Some(out)
    }
    /// All playlist names with their track counts, sorted by name.
    pub fn with_counts(&self) -> Vec<(String, usize)> {
        let mut out: Vec<(String, usize)> = self
            .lists
            .iter()
            .map(|(name, tracks)| (name.clone(), tracks.len()))
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_add_rename_and_delete_roundtrip() {
        let mut p = Playlists::default();
        assert!(p.create("focus"));
        assert!(!p.create("focus"), "duplicate rejected");
        p.add("focus", "t1");
        p.add("focus", "t2");
        assert_eq!(p.lists["focus"], vec!["t1", "t2"]);
        p.remove_track("focus", "t1");
        assert_eq!(p.lists["focus"], vec!["t2"]);
        assert!(p.rename("focus", "deep work"));
        assert!(p.lists.contains_key("deep work"));
        p.delete("deep work");
        assert!(p.lists.is_empty());
    }
}

#[cfg(test)]
mod polish_tests {
    use super::*;

    #[test]
    fn move_reorder_and_undo_round_trip() {
        let mut p = Playlists::default();
        p.create("mix");
        for id in ["a", "b", "c"] {
            p.add("mix", id);
        }
        assert!(p.move_track("mix", 2, 0), "c moves to front");
        assert_eq!(p.lists["mix"], vec!["c", "a", "b"]);
        assert!(!p.move_track("mix", 9, 0), "out of range is a no-op");

        let gone = p.delete_with_undo("mix").expect("existed");
        assert!(p.names().is_empty());
        p.restore("mix", gone);
        assert_eq!(p.lists["mix"], vec!["c", "a", "b"], "undo puts it back");
    }

    #[test]
    fn m3u_import_skips_comments_and_blanks() {
        let mut p = Playlists::default();
        let n = p.import_m3u(
            "road trip",
            "#EXTM3U\n#EXTINF:123,Some Song\nC:\\music\\some song.mp3\n\n/home/me/music/another.flac",
        );
        assert_eq!(n, 2);
        assert_eq!(
            p.lists["road trip"],
            vec!["C:\\music\\some song.mp3", "/home/me/music/another.flac"]
        );
        // Importing again appends rather than clobbering.
        let more = p.import_m3u("road trip", "D:\\third.ogg");
        assert_eq!(more, 1);
        assert_eq!(p.lists["road trip"].len(), 3);
    }

    #[test]
    fn export_m3u_and_counts() {
        let mut p = Playlists::default();
        p.create("mix");
        p.add("mix", r"C:\music\a.mp3");
        p.add("mix", "/home/me/b.flac");
        let text = p.export_m3u("mix").expect("export");
        assert!(text.starts_with("#EXTM3U\n"));
        assert!(text.contains("a.mp3") && text.contains("b.flac"));
        assert_eq!(p.export_m3u("missing"), None);
        assert_eq!(p.with_counts(), vec![("mix".to_string(), 2)]);
        let mut q = Playlists::default();
        assert_eq!(q.import_m3u("restored", &text), 2);
        assert_eq!(q.lists["restored"].len(), 2);
    }
}

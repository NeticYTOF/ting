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
        let text = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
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

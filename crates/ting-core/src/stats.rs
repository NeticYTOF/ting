//! Play stats: how many times each track started, persisted as JSON.
//! Keys are track ids (file paths or fetch ids); tracks that no longer
//! exist simply drop out when Top lists are computed.

use crate::paths::ensure_ting_dir;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PlayStats {
    /// Track id -> play count.
    pub counts: HashMap<String, u32>,
}

impl PlayStats {
    pub fn path() -> std::path::PathBuf {
        crate::paths::ting_dir().join("play-stats.json")
    }

    pub fn load() -> Self {
        if let Ok(text) = std::fs::read_to_string(Self::path()) {
            if let Ok(s) = serde_json::from_str(&text) {
                return s;
            }
        }
        Self::default()
    }

    /// Serialize the given counts map (used by the engine thread).
    pub fn save(counts: &HashMap<String, u32>) -> std::io::Result<()> {
        let dir = ensure_ting_dir()?;
        let stats = Self {
            counts: counts.clone(),
        };
        let text = serde_json::to_string_pretty(&stats)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        std::fs::write(dir.join("play-stats.json"), text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_stats_load_and_roundtrip_shape() {
        let s = PlayStats::default();
        assert!(s.counts.is_empty());
        // key order deterministic through the HashMap; serialize once.
        let mut c = std::collections::HashMap::new();
        c.insert("a".to_string(), 3u32);
        assert!(PlayStats::save(&c).is_ok());
        assert_eq!(
            PlayStats::load().counts.get("a"),
            Some(&3),
            "save then load roundtrips"
        );
        // cleanup the shared file so other tests start clean.
        let _ = std::fs::remove_file(PlayStats::path());
    }
}

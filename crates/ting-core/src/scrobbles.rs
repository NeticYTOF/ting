//! Play history log: every track start appended with a timestamp, capped.
//! The "Recently Played" view and any future stats read from here.

use crate::paths::ensure_ting_dir;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ScrobbleEntry {
    /// UNIX seconds.
    pub at: u64,
    pub title: String,
    pub artist: String,
    pub track_id: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ScrobbleLog {
    /// Newest last; capped at 500.
    pub entries: Vec<ScrobbleEntry>,
}

const CAP: usize = 500;

impl ScrobbleLog {
    pub fn path() -> std::path::PathBuf {
        crate::paths::ting_dir().join("history.json")
    }

    pub fn load() -> Self {
        std::fs::read(Self::path())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn push(&mut self, title: &str, artist: &str, track_id: &str) {
        let at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.entries.push(ScrobbleEntry {
            at,
            title: title.to_string(),
            artist: artist.to_string(),
            track_id: track_id.to_string(),
        });
        if self.entries.len() > CAP {
            let cut = self.entries.len() - CAP;
            self.entries.drain(..cut);
        }
    }

    pub fn save(&self) -> std::io::Result<()> {
        let dir = ensure_ting_dir()?;
        let bytes = serde_json::to_vec(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        std::fs::write(dir.join("history.json"), bytes)
    }

    /// Human "2h ago" style labels for the sidebar.
    pub fn relative(entry_at: u64) -> String {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let secs = now.saturating_sub(entry_at);
        match secs {
            0..=59 => "just now".into(),
            60..=3599 => format!("{}m ago", secs / 60),
            3600..=86_399 => format!("{}h ago", secs / 3600),
            _ => format!("{}d ago", secs / 86_400),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_caps_and_persists() {
        let mut log = ScrobbleLog::default();
        for i in 0..(CAP + 20) {
            log.push(&format!("t{i}"), "a", "id");
        }
        assert_eq!(log.entries.len(), CAP, "cap enforced");
        assert_eq!(log.entries.last().unwrap().title, format!("t{}", CAP + 19));
        assert!(log.save().is_ok());
        let back = ScrobbleLog::load();
        assert_eq!(back.entries.len(), CAP, "round trip keeps cap");
        let _ = std::fs::remove_file(ScrobbleLog::path());
    }

    #[test]
    fn relative_labels_buckets() {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        assert_eq!(ScrobbleLog::relative(now), "just now");
        assert_eq!(ScrobbleLog::relative(now - 120), "2m ago");
        assert_eq!(ScrobbleLog::relative(now - 7200), "2h ago");
        assert_eq!(ScrobbleLog::relative(now - 2 * 86_400), "2d ago");
    }
}

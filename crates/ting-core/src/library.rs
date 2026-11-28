use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Kind of a library entry, so UIs can label items in a human way.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    Track,
    Album,
    Playlist,
    Station,
}

/// A single playable item.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    /// Seconds; 0 when unknown (stream will refine it once playing).
    pub duration_secs: f64,
    pub path: Option<PathBuf>,
    /// Ratata source URL for remote items.
    pub source_url: Option<String>,
    pub kind: MediaKind,
    /// Optional art hint: path to cover or a URL.
    pub art_path: Option<String>,
}

impl Track {
    pub fn local(path: PathBuf) -> Self {
        let title = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Untitled".into());
        Self {
            id: path.to_string_lossy().to_string(),
            title,
            artist: "Unknown artist".into(),
            album: "Local files".into(),
            duration_secs: 0.0,
            path: Some(path),
            source_url: None,
            kind: MediaKind::Track,
            art_path: None,
        }
    }

    pub fn is_local(&self) -> bool {
        self.path.is_some()
    }

    /// "3:41" style; shows "--:--" when unknown.
    pub fn duration_label(&self) -> String {
        if self.duration_secs <= 0.0 {
            return "--:--".into();
        }
        format_mmss(self.duration_secs)
    }
}

pub fn format_mmss(secs: f64) -> String {
    let total = secs.max(0.0) as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// One row in a sidebar/library list.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LibraryEntry {
    pub label: String,
    pub sublabel: String,
    pub track: Option<Track>,
}

/// Whole library snapshot pushed to the UI thread.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Library {
    pub tracks: Vec<Track>,
    pub root: PathBuf,
    /// Monotonic version; bumps on every change.
    pub version: u64,
}

impl Library {
    pub fn bump(&mut self) {
        self.version += 1;
    }
}

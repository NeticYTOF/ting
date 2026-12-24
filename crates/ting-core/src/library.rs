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
    /// When the file arrived (UNIX seconds, 0 when unknown): "newest
    /// first" and "recently added" go by this.
    #[serde(default)]
    pub added: u64,
}

impl Track {
    pub fn local(path: PathBuf) -> Self {
        // Show a friendly name: the file name without its extension, and
        // without the leading track-number clutter that most rips carry.
        let raw = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Untitled".into());
        let title = polite_title(&raw);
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
            added: 0,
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

/// Turn `"01 - Some Song"` (or `"01. Some Song"`) into `"Some Song"`.
/// Numbers that are the actual title ("99", "Signal") stay untouched.
pub fn polite_title(raw: &str) -> String {
    let s = raw.trim();
    let stripped = s.trim_start_matches(|c: char| c.is_ascii_digit());
    if stripped.len() == s.len() || stripped.is_empty() {
        // No leading digits, or all digits — both are legitimate titles.
        return s.to_string();
    }
    // Peel the number away when a separator follows it. A lone "4 Minute
    // Wonders" has no separator after the number — that 4 belongs to the
    // title — while "04 -", "04." and "04_" are file-name clutter.
    let next = stripped.chars().next().unwrap_or(' ');
    let sep_follows = [' ', '.', '-', '_'].contains(&next);
    if sep_follows {
        let title = stripped.trim_start_matches([' ', '.', '-', '_']);
        // A single digit followed by a space and a word ("4 Minute") is a
        // real title; two-or-more digits ("04 -") are track-number clutter.
        let clutter = s.len() - stripped.len() >= 2 || next != ' ';
        if clutter && !title.is_empty() {
            return title.to_string();
        }
    }
    s.to_string()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polite_title_strips_track_numbers() {
        assert_eq!(polite_title("01 - Some Song"), "Some Song");
        assert_eq!(polite_title("03. Another One"), "Another One");
        assert_eq!(polite_title("12_lead"), "lead");
        assert_eq!(polite_title("Signal"), "Signal");
        assert_eq!(polite_title("99"), "99");
        assert_eq!(polite_title("4 Minute Wonders"), "4 Minute Wonders");
    }

    #[test]
    fn track_local_title_is_polite_not_a_path() {
        // Named "07 - Test Beat.wav": the user should see the beat, not the path.
        let sep = if cfg!(windows) { '\\' } else { '/' };
        let t = Track::local(PathBuf::from(format!(
            "{sep}music{sep}some album{sep}07 - Test Beat.wav"
        )));
        assert_eq!(t.title, "Test Beat");
    }
}

/// How the library list is ordered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SortMode {
    #[default]
    Title,
    Artist,
    RecentlyAdded,
}

impl SortMode {
    pub fn next(self) -> Self {
        match self {
            SortMode::Title => SortMode::Artist,
            SortMode::Artist => SortMode::RecentlyAdded,
            SortMode::RecentlyAdded => SortMode::Title,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            SortMode::Title => "by name",
            SortMode::Artist => "by artist",
            SortMode::RecentlyAdded => "newest first",
        }
    }
}

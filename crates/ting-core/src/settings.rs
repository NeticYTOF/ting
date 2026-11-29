use crate::paths::ensure_ting_dir;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// User settings persisted as `settings.json` next to the cache.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub music_dirs: Vec<PathBuf>,
    pub volume: f32,
    pub visualizer: String,
    /// Full-screen visualizer drawing style.
    #[serde(default = "default_viz_style")]
    pub viz_style: String,
    pub accent_color: String,
    pub lyrics: LyricsPrefs,
    #[serde(default = "default_art_cli")]
    pub art_cli: Option<PathBuf>,
    #[serde(default)]
    pub pill: PillPrefs,
    /// Gapless crossfade length between tracks, seconds (0 = off).
    #[serde(default)]
    pub crossfade_secs: u32,
    /// Fetch quality: "auto" | "hi" | "balanced".
    #[serde(default = "default_quality")]
    pub quality: String,
    /// Per-source fetch quality overrides (source name -> auto/hi/balanced).
    #[serde(default)]
    pub source_qualities: std::collections::HashMap<String, String>,
    /// Theme preset name.
    #[serde(default = "default_theme")]
    pub theme: String,
    /// Equalizer preset name.
    #[serde(default = "default_eq")]
    pub eq: String,
    /// Optional URL POSTed on every track change.
    #[serde(default)]
    pub presence_url: Option<String>,
    /// Show cover art in the player; turn off for pure text-only speed.
    #[serde(default = "default_true")]
    pub show_art: bool,
    /// The first-run tour only shows until it has been completed once.
    #[serde(default)]
    pub tour_seen: bool,
    /// Freeze visualizer easing and pulse animations.
    #[serde(default)]
    pub reduced_motion: bool,
    /// Use plain ASCII cover art on limited terminals.
    #[serde(default)]
    pub ascii_art: bool,
    /// Gradient fill on spectrum bars from the theme colours.
    #[serde(default = "default_true")]
    pub viz_gradient: bool,
}

fn default_true() -> bool {
    true
}
fn default_viz_style() -> String {
    "filled".into()
}
fn default_theme() -> String {
    "midnight".into()
}
fn default_eq() -> String {
    "flat".into()
}
fn default_quality() -> String {
    "auto".into()
}

/// Mini pill mode: collapsed one-line player and desktop pill window.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PillPrefs {
    /// Preferred corner: "top-left" | "top-right" | "bottom-left" | "bottom-right".
    pub corner: String,
    /// Start the TUI collapsed into the pill.
    #[serde(default)]
    pub start_collapsed: bool,
}

impl Default for PillPrefs {
    fn default() -> Self {
        Self {
            corner: "bottom-right".into(),
            start_collapsed: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LyricsPrefs {
    pub show: bool,
    pub alignment: String,
}

fn default_art_cli() -> Option<PathBuf> {
    None
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            music_dirs: default_music_dirs(),
            volume: 0.8,
            visualizer: "spectrum".into(),
            viz_style: "filled".into(),
            accent_color: "#7aa2f7".into(),
            lyrics: LyricsPrefs {
                show: true,
                alignment: "center".into(),
            },
            art_cli: None,
            pill: PillPrefs::default(),
            crossfade_secs: 0,
            quality: "auto".into(),
            source_qualities: std::collections::HashMap::new(),
            theme: "midnight".into(),
            eq: "flat".into(),
            presence_url: None,
            show_art: true,
            tour_seen: false,
            reduced_motion: false,
            ascii_art: false,
            viz_gradient: true,
        }
    }
}

fn default_music_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(home) = dirs::home_dir() {
        dirs.push(home.join("Music"));
    }
    #[cfg(windows)]
    {
        for drive in ["C:", "D:", "E:"] {
            let candidate = PathBuf::from(format!("{drive}\\Music"));
            if candidate.is_dir() {
                // Only add if not already covered by home Music
                if !dirs.contains(&candidate) {
                    dirs.push(candidate);
                }
            }
        }
    }
    dirs
}

impl Settings {
    pub fn load() -> Self {
        Self::load_from(&Self::path())
    }

    /// Load from an explicit file. Startup uses this through `load()`;
    /// tests can use it to exercise the exact on-disk configuration path.
    pub fn load_from(path: &Path) -> Self {
        if let Ok(text) = std::fs::read_to_string(path) {
            if let Ok(s) = serde_json::from_str(&text) {
                return s;
            }
        }
        let s = Self::default();
        let _ = std::fs::create_dir_all(path.parent().unwrap_or_else(|| Path::new(".")));
        let _ = std::fs::write(path, serde_json::to_string_pretty(&s).unwrap_or_default());
        s
    }

    pub fn path() -> PathBuf {
        ting_dir_path().join("settings.json")
    }

    pub fn save(&self) -> std::io::Result<()> {
        let dir = ensure_ting_dir()?;
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(dir.join("settings.json"), text)
    }
}

fn ting_dir_path() -> PathBuf {
    crate::paths::ting_dir()
}

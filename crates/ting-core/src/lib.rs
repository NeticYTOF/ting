//! Shared building blocks for ting: paths, settings, library model and cache.

pub mod eq;
pub mod library;
pub mod paths;
pub mod playlists;
pub mod scrobbles;
pub mod settings;
pub mod stats;
pub mod theme;

pub use eq::{preset_by_name as eq_by_name, EqPreset, EQ_PRESETS};
pub use library::{format_mmss, Library, LibraryEntry, MediaKind, SortMode, Track};
pub use paths::ting_dir;
pub use playlists::Playlists;
pub use scrobbles::ScrobbleLog;
pub use settings::Settings;
pub use stats::PlayStats;
pub use theme::{theme_by_name, Theme, DEFAULT_THEME, THEMES};

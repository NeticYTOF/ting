//! Library target so integration tests can drive the engine directly.
pub mod app;
pub mod audio;
pub mod engine;
pub mod fetch;
pub mod fuzzy;
pub mod launch;
pub mod library;
pub mod lyrics_net;
pub mod media_keys;
pub mod presence;
pub mod search;
pub mod tag_edit;
pub mod ui;

pub use app::*;

/// Row count of the settings table: tests walk to the last row.
pub fn settings_row_count() -> usize {
    crate::ui::settings_ui::ROWS.len()
}

/// Setting row labels in order: tests score the scroll counter.
pub fn settings_row_labels() -> Vec<&'static str> {
    crate::ui::settings_ui::ROWS
        .iter()
        .map(|r| r.label())
        .collect()
}

/// One line in ting.log. The player owns the screen, so nothing may ever
/// be printed to it: stray output lands on top of the interface.
pub fn log(line: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(ting_core::paths::ting_dir().join("ting.log"))
    {
        let _ = writeln!(f, "{line}");
    }
}

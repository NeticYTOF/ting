//! Library target so integration tests can drive the engine directly.
pub mod app;
pub mod audio;
pub mod fetch;
pub mod fuzzy;
pub mod library;
pub mod lyrics_net;
pub mod presence;
pub mod ui;

pub use app::*;

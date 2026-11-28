use std::path::{Path, PathBuf};

/// Root data directory for ting (cache, settings, library).
pub fn ting_dir() -> PathBuf {
    let base = dirs::data_local_dir()
        .or_else(dirs::data_dir)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("ting")
}

/// Ensure the ting data dir exists and return it.
pub fn ensure_ting_dir() -> std::io::Result<PathBuf> {
    let dir = ting_dir();
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Where the next track should be preloaded (decoded) — internal scratch.
pub fn preload_dir() -> PathBuf {
    ting_dir().join("scratch")
}

/// Resolve a possibly-relative path against the process CWD (terminal apps
/// are often launched from arbitrary directories).
pub fn resolve_rel(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    }
}

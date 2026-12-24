use std::path::{Path, PathBuf};

/// Root config+data directory for ting (cache, settings, library data).
///
/// Linux (and other Unix): XDG — config lives in `$XDG_CONFIG_HOME/ting`
/// (default `~/.config/ting`), runtime data in `$XDG_DATA_HOME/ting`
/// (default `~/.local/share/ting`). Windows and macOS keep the
/// platform-default local data dir so existing installs stay put.
///
/// `$TING_HOME` (absolute) overrides everything: a portable or throwaway
/// profile that never touches the real one.
pub fn ting_dir() -> PathBuf {
    if let Some(home) = home_override() {
        return home;
    }
    if cfg!(unix) && !cfg!(target_os = "macos") {
        // Linux and the BSDs follow XDG; macOS keeps the platform default
        // the same way Windows does.
        xdg_dir("XDG_DATA_HOME", ".local/share")
    } else {
        let base = dirs::data_local_dir()
            .or_else(dirs::data_dir)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("ting")
    }
}

/// Settings / config directory: XDG config on Linux-family, platform
/// default elsewhere.
pub fn config_dir() -> PathBuf {
    if let Some(home) = home_override() {
        return home;
    }
    if cfg!(unix) && !cfg!(target_os = "macos") {
        xdg_dir("XDG_CONFIG_HOME", ".config")
    } else {
        let base = dirs::config_dir()
            .or_else(dirs::data_local_dir)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("ting")
    }
}

/// `$TING_HOME` when set, or a scratch profile for debug test binaries.
/// The suites save settings, playlists and history (and delete them again),
/// so without this `cargo test` would wipe the developer's own library data.
fn home_override() -> Option<PathBuf> {
    static HOME: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    HOME.get_or_init(|| {
        if let Some(p) = std::env::var_os("TING_HOME").map(PathBuf::from) {
            if p.is_absolute() {
                return Some(p);
            }
        }
        #[cfg(debug_assertions)]
        {
            // Cargo ends the name of a test binary in a 16-digit hash; the
            // player itself is plain "ting". (Where the file sits differs
            // between cargo versions, so the folder is no guide.)
            let exe = std::env::current_exe().ok()?;
            let name = exe.file_stem()?.to_string_lossy().to_string();
            let hashed = name.rsplit_once('-').is_some_and(|(_, h)| {
                h.len() == 16 && h.bytes().all(|b| b.is_ascii_hexdigit())
            });
            if hashed {
                return Some(std::env::temp_dir().join("ting-tests").join(name).join("ting"));
            }
        }
        None
    })
    .clone()
}

fn xdg_dir(env_var: &str, default_suffix: &str) -> PathBuf {
    // Absolute $XDG_*_HOME wins; anything else (unset, relative) falls back.
    let xdg = std::env::var_os(env_var).map(PathBuf::from);
    let base = match xdg {
        Some(p) if p.is_absolute() => p,
        _ => dirs::home_dir()
            .map(|h| h.join(default_suffix))
            .unwrap_or_else(|| PathBuf::from(".")),
    };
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tests_never_see_the_real_profile() {
        if std::env::var_os("TING_HOME").is_none() {
            assert!(ting_dir().starts_with(std::env::temp_dir()));
            assert!(config_dir().starts_with(std::env::temp_dir()));
        }
    }

    #[test]
    fn ting_dir_is_named_ting() {
        let d = ting_dir();
        assert!(d.ends_with("ting"), "data dir must end in ting: {d:?}");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_uses_xdg_layout() {
        // On a real Linux box the data dir follows XDG even when env is unset.
        let d = ting_dir();
        let s = d.to_string_lossy();
        assert!(
            s.contains(".local/share") || std::env::var_os("XDG_DATA_HOME").is_some(),
            "expected XDG default, got {s}"
        );
    }
}

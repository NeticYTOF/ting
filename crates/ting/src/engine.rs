//! The download engine (ratata): locating it, and installing it on the
//! first run when it is missing. The installers (install.sh on Unix,
//! scripts/install.ps1 on Windows) place the engine beside ting too; at
//! runtime a missing engine is fetched once, with progress, instead of
//! failing the fetch.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const RELEASES_API: &str = "https://api.github.com/repos/NeticYTOF/ratata/releases";

/// Where ting parks an engine it installed itself.
pub fn install_dir() -> PathBuf {
    ting_core::paths::ting_dir().join("bin")
}

fn engine_filename() -> &'static str {
    if cfg!(windows) {
        "ratata.exe"
    } else {
        "ratata"
    }
}

/// Locate the engine without spawning it: beside this binary, in ting's
/// own bin dir, then PATH. Zero-byte WindowsApps alias stubs are skipped
/// (they are reparse points, not real programs).
pub fn find_engine() -> Option<PathBuf> {
    let name = engine_filename();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let beside = dir.join(name);
            if is_real_file(&beside) {
                return Some(beside);
            }
        }
    }
    let own = install_dir().join(name);
    if is_real_file(&own) {
        return Some(own);
    }
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(name);
        if is_real_file(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn is_real_file(p: &Path) -> bool {
    std::fs::metadata(p)
        .map(|m| m.is_file() && m.len() > 0)
        .unwrap_or(false)
}

/// Pick the newest release asset built for this platform. `releases` is
/// the GitHub releases JSON (newest first). Returns (name, url).
fn pick_asset(releases: &serde_json::Value) -> Option<(String, String)> {
    let list = releases.as_array()?;
    for rel in list {
        if rel.get("draft").and_then(|d| d.as_bool()).unwrap_or(false)
            || rel
                .get("prerelease")
                .and_then(|p| p.as_bool())
                .unwrap_or(false)
        {
            continue;
        }
        let Some(assets) = rel.get("assets").and_then(|a| a.as_array()) else {
            continue;
        };
        for asset in assets {
            let name = asset.get("name").and_then(|n| n.as_str()).unwrap_or("");
            let url = asset
                .get("browser_download_url")
                .and_then(|u| u.as_str())
                .unwrap_or("");
            if asset_fits(name) && !url.is_empty() {
                return Some((name.to_string(), url.to_string()));
            }
        }
    }
    None
}

fn asset_fits(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    if cfg!(windows) {
        n.ends_with(".zip") && (n.contains("windows") || n.contains("win64") || n.contains("win-"))
    } else if cfg!(target_os = "macos") {
        (n.ends_with(".tar.gz") || n.ends_with(".zip"))
            && (n.contains("macos") || n.contains("darwin") || n.contains("apple"))
    } else {
        n.ends_with(".tar.gz") && n.contains("linux")
    }
}

/// Download and install the engine into ting's own bin dir, reporting
/// 0-100 progress. Returns the installed program's path.
pub fn install<F: FnMut(f64)>(mut progress: F) -> Result<PathBuf, String> {
    if let Some(found) = find_engine() {
        return Ok(found);
    }
    let releases: serde_json::Value = ureq::get(RELEASES_API)
        .set("User-Agent", "ting")
        .timeout(std::time::Duration::from_secs(30))
        .call()
        .map_err(|e| format!("engine lookup failed: {e}"))?
        .into_json()
        .map_err(|e| format!("engine lookup failed: {e}"))?;
    let (asset, url) =
        pick_asset(&releases).ok_or_else(|| "no engine build for this platform".to_string())?;

    let dir = install_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("engine folder: {e}"))?;
    let archive = dir.join(&asset);

    let resp = ureq::get(&url)
        .set("User-Agent", "ting")
        // A big package (with ffmpeg) may run for minutes on a slow
        // line; the ceiling keeps a dead connection from hanging.
        .timeout(std::time::Duration::from_secs(600))
        .call()
        .map_err(|e| format!("engine download failed: {e}"))?;
    let total: Option<u64> = resp
        .header("Content-Length")
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|t| *t > 0);
    let mut reader = resp.into_reader();
    let mut file = std::fs::File::create(&archive).map_err(|e| format!("engine file: {e}"))?;
    let mut buf = [0u8; 64 * 1024];
    let mut done = 0u64;
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("engine download failed: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("engine file: {e}"))?;
        done += n as u64;
        if let Some(t) = total {
            progress((done as f64 / t as f64 * 100.0).clamp(0.0, 99.0));
        }
    }
    file.flush().map_err(|e| format!("engine file: {e}"))?;

    let stage = dir.join("stage");
    let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(&stage).map_err(|e| format!("engine folder: {e}"))?;
    extract(&archive, &stage)?;

    let want = engine_filename();
    let found = find_in_tree(&stage, want)
        .ok_or_else(|| "the engine package had no program".to_string())?;
    let dest = dir.join(want);
    std::fs::copy(&found, &dest).map_err(|e| format!("engine install: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o755));
    }
    // The Windows build ships ffmpeg beside the exe; keep the pair
    // together so downloads never need a separate ffmpeg install.
    let ff = if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    };
    if let Some(p) = find_in_tree(&stage, ff) {
        let _ = std::fs::copy(p, dir.join(ff));
    }

    let _ = std::fs::remove_file(&archive);
    let _ = std::fs::remove_dir_all(&stage);
    progress(100.0);
    Ok(dest)
}

/// Unpack an archive: bsdtar (shipped as `tar` on Windows 10+ and every
/// sane Unix) reads both tar.gz and zip; PowerShell covers zip when tar
/// is absent.
fn extract(archive: &Path, dest: &Path) -> Result<(), String> {
    let tar_ok = std::process::Command::new("tar")
        .arg("-xf")
        .arg(archive)
        .arg("-C")
        .arg(dest)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if tar_ok {
        return Ok(());
    }
    #[cfg(windows)]
    {
        let script = format!(
            "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
            archive.display(),
            dest.display()
        );
        let ps_ok = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ps_ok {
            return Ok(());
        }
    }
    Err("could not unpack the engine package".into())
}

/// Breadth-first search for a file by name inside a small tree.
fn find_in_tree(root: &Path, want: &str) -> Option<PathBuf> {
    let mut queue = vec![root.to_path_buf()];
    let mut depth_guard = 0;
    while let Some(dir) = queue.pop() {
        depth_guard += 1;
        if depth_guard > 2000 {
            return None;
        }
        for entry in std::fs::read_dir(&dir).ok()?.flatten() {
            let p = entry.path();
            if p.is_dir() {
                queue.push(p);
            } else if p
                .file_name()
                .map(|n| n.to_string_lossy().eq_ignore_ascii_case(want))
                .unwrap_or(false)
            {
                return Some(p);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn releases_fixture() -> serde_json::Value {
        serde_json::json!([
            {
                "tag_name": "v9.9.9",
                "draft": true,
                "prerelease": false,
                "assets": [{ "name": "ratata-v9.9.9-windows-x64.zip",
                             "browser_download_url": "https://example.invalid/draft.zip" }]
            },
            {
                "tag_name": "v0.2.0",
                "draft": false,
                "prerelease": false,
                "assets": [{ "name": "ratata-v0.2.0-windows-x64.zip",
                             "browser_download_url": "https://example.invalid/win.zip" }]
            },
            {
                "tag_name": "v0.1.0",
                "draft": false,
                "prerelease": false,
                "assets": [
                    { "name": "ratata-v0.1.0-x86_64-pc-windows-msvc.zip",
                      "browser_download_url": "https://example.invalid/win-old.zip" },
                    { "name": "ratata-v0.1.0-x86_64-unknown-linux-gnu.tar.gz",
                      "browser_download_url": "https://example.invalid/linux.tar.gz" },
                    { "name": "SHA256SUMS",
                      "browser_download_url": "https://example.invalid/sums" }
                ]
            }
        ])
    }

    #[test]
    fn newest_matching_asset_wins_per_platform() {
        let picked = pick_asset(&releases_fixture()).expect("an asset");
        #[cfg(windows)]
        assert_eq!(picked.0, "ratata-v0.2.0-windows-x64.zip");
        #[cfg(all(unix, not(target_os = "macos")))]
        assert_eq!(picked.0, "ratata-v0.1.0-x86_64-unknown-linux-gnu.tar.gz");
        assert!(picked.1.starts_with("https://"));
    }

    #[test]
    fn draft_and_prerelease_assets_are_skipped() {
        let json = serde_json::json!([
            {
                "tag_name": "v5", "draft": false, "prerelease": true,
                "assets": [{ "name": "ratata-v5-windows-x64.zip",
                             "browser_download_url": "https://example.invalid/a.zip" }]
            },
            {
                "tag_name": "v4", "draft": false, "prerelease": false,
                "assets": [{ "name": "ratata-v4-windows-x64.zip",
                             "browser_download_url": "https://example.invalid/b.zip" }]
            }
        ]);
        let picked = pick_asset(&json).expect("an asset");
        assert!(picked.1.ends_with("b.zip"), "prerelease must be skipped");
    }

    #[test]
    fn tree_search_finds_nested_program() {
        let dir = std::env::temp_dir().join(format!("ting-engine-tree-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let nested = dir.join("a").join("b");
        std::fs::create_dir_all(&nested).unwrap();
        let exe = nested.join(engine_filename());
        std::fs::write(&exe, b"x").unwrap();
        let found = find_in_tree(&dir, engine_filename()).expect("nested program");
        assert_eq!(found, exe);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

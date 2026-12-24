//! Streaming/fetch integration: drives the ratata CLI as the download engine
//! and streams progress events into the UI.

use crate::app::App;
use ting_core::Track;

/// Catalogue metadata for a downloaded track: what the search row said
/// it was. The download itself is resolved by the engine, so the title,
/// artist, album and square cover are carried across from here.
#[derive(Clone, Debug, Default)]
pub struct FetchMeta {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub thumb: Option<String>,
}

pub enum FetchCommand {
    /// Fetch a URL (track or playlist) into the library fetch folder.
    /// `meta` carries the row's real identity when the fetch started from
    /// the live catalogue instead of a pasted link.
    Fetch {
        url: String,
        meta: Option<FetchMeta>,
    },
}

#[derive(Clone, Debug)]
pub enum FetchEvent {
    /// First-run engine setup: a visible progress line while the
    /// download tool installs itself (happens once per machine).
    Installing {
        pct: f32,
    },
    /// The engine is ready: the transient setup row retires.
    Installed,
    Started {
        url: String,
    },
    Progress {
        pct: f32,
    },
    Done {
        title: String,
        path: String,
    },
    Failed {
        url: String,
        error: String,
    },
}

pub async fn fetch_loop(
    mut rx: tokio::sync::mpsc::UnboundedReceiver<FetchCommand>,
    tx: tokio::sync::mpsc::UnboundedSender<FetchEvent>,
) {
    // One at a time: downloads that overlap could swap names and covers,
    // and the progress row can only tell the story of one of them.
    while let Some(cmd) = rx.recv().await {
        match cmd {
            FetchCommand::Fetch { url, meta } => run_fetch(url, meta, tx.clone()).await,
        }
    }
}

/// Generic source categories used by the quality picker. Names describe
/// the kind of link, never a particular service.
pub const SOURCES: &[&str] = &[
    "video",
    "audio",
    "shared link",
    "cloud",
    "mixes",
    "podcasts",
    "direct file",
];

pub fn source_for_url(url: &str) -> &'static str {
    let lower = url.to_lowercase();
    if lower.contains("video") || lower.contains("/watch") {
        "video"
    } else if lower.contains("podcast") {
        "podcasts"
    } else if lower.contains("cloud") || lower.contains("drive") {
        "cloud"
    } else if lower.contains("mix") || lower.contains("playlist") {
        "mixes"
    } else if lower.ends_with(".mp3") || lower.ends_with(".m4a") || lower.ends_with(".flac") {
        "direct file"
    } else if lower.contains("share") {
        "shared link"
    } else {
        "audio"
    }
}

pub fn quality_for_url(settings: &ting_core::Settings, url: &str) -> String {
    let source = source_for_url(url);
    settings
        .source_qualities
        .get(source)
        .cloned()
        .unwrap_or_else(|| settings.quality.clone())
}

async fn run_fetch(
    url: String,
    meta: Option<FetchMeta>,
    tx: tokio::sync::mpsc::UnboundedSender<FetchEvent>,
) {
    // H1: a fetch task must never be able to wound the UI. A panic in
    // any task trips the terminal's panic hook, which restores cooked
    // mode while the loop still lives — keys then echo as raw ^[[D and
    // the app looks frozen. The guard below converts a panicking fetch
    // into one Failed event instead. The preflight and the bounded
    // wait keep a missing engine from ever handing the OS a "did you
    // mean" stub that parks a console for half a minute.
    // Run the guarded body on its own spawned task and await its handle:
    // a panic inside becomes a JoinError we turn into one Failed event,
    // instead of unwinding through the terminal's panic hook.
    let handle = tokio::spawn(run_fetch_inner(url.clone(), meta, tx.clone()));
    if let Err(join_err) = handle.await {
        let _ = tx.send(FetchEvent::Failed {
            url,
            error: format!("could not run ratata: the fetch task failed ({join_err})"),
        });
    }
}

async fn run_fetch_inner(
    url: String,
    meta: Option<FetchMeta>,
    tx: tokio::sync::mpsc::UnboundedSender<FetchEvent>,
) {
    let _ = tx.send(FetchEvent::Started { url: url.clone() });
    // Preflight (H1): resolve the engine BEFORE spawning anything. On
    // Windows a missing name can resolve to an OS "suggestion" stub
    // that seizes the console for tens of seconds; a plain PATH lookup
    // fails instantly with no stub, no dialog, no freeze.
    // First run: install the engine once, with a visible progress row,
    // instead of failing the very first download (engine auto-install).
    let engine = match ensure_engine(&tx).await {
        Ok(p) => p,
        Err(e) => {
            let _ = tx.send(FetchEvent::Failed { url, error: e });
            return;
        }
    };
    let _ = tx.send(FetchEvent::Installed);
    let dir = ting_core::paths::ensure_ting_dir()
        .map(|d| d.join("downloads"))
        .unwrap_or_else(|_| std::path::PathBuf::from("ting-downloads"));
    // Each download lands in a folder of its own, so the file found there
    // afterwards can only be the one that was asked for.
    let incoming = Incoming::new(&dir);

    let settings = ting_core::Settings::load();
    let quality = quality_for_url(&settings, &url);
    // Spawn the RESOLVED path, never the bare name: a bare name goes
    // through the OS's own search (and its interactive "did you mean"
    // handling for absent apps), the resolved path cannot.
    let mut cmd = tokio::process::Command::new(&engine);
    cmd.arg("--mp3").arg("--no-tui");
    match quality.as_str() {
        "hi" => {
            cmd.arg("--quality").arg("hi");
        }
        "balanced" => {
            cmd.arg("--quality").arg("balanced");
        }
        _ => {}
    }
    cmd.arg("-o")
        .arg(&incoming.0)
        .arg(&url)
        .current_dir(&incoming.0);
    // The child is fully detached from the terminal (H1): nulled stdin,
    // captured pipes — it can neither scribble over the raw-mode UI nor
    // eat keystrokes through the console.
    cmd.stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW

    // Bounded wait: even a wedged engine cannot park the row forever;
    // the drop guard reaps what it started. Generous, because an hour-long
    // mix on a slow line is a perfectly healthy download.
    let outcome = tokio::time::timeout(std::time::Duration::from_secs(600), cmd.output()).await;
    let out = match outcome {
        Ok(Ok(out)) => out,
        Ok(Err(_e)) => {
            let _ = tx.send(FetchEvent::Failed {
                url,
                error: "could not run ratata: program not found".into(),
            });
            return;
        }
        Err(_elapsed) => {
            let _ = tx.send(FetchEvent::Failed {
                url,
                error: "the download tool stopped answering".into(),
            });
            return;
        }
    };
    match out.status.success() {
        true => match newest_mp3(&incoming.0).and_then(|p| settle(&p, &dir)) {
            Some(p) => {
                let p = dress(p, meta.as_ref()).await;
                let _ = tx.send(FetchEvent::Done {
                    title: p
                        .file_stem()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_default(),
                    path: p.to_string_lossy().to_string(),
                });
            }
            None => {
                let _ = tx.send(FetchEvent::Failed {
                    url,
                    error: "ratata finished but no file appeared".into(),
                });
            }
        },
        false => {
            let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
            let _ = tx.send(FetchEvent::Failed { url, error: msg });
        }
    }
}

/// A scratch folder for one download, removed when it is over.
struct Incoming(std::path::PathBuf);

impl Incoming {
    fn new(downloads: &std::path::Path) -> Self {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = downloads.join(format!(".incoming-{}-{stamp}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        Incoming(dir)
    }
}

impl Drop for Incoming {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Move a finished file into the downloads folder under a free name.
fn settle(file: &std::path::Path, downloads: &std::path::Path) -> Option<std::path::PathBuf> {
    let stem = file.file_stem()?.to_string_lossy().to_string();
    let ext = file.extension()?.to_string_lossy().to_string();
    let mut target = downloads.join(format!("{stem}.{ext}"));
    let mut n = 2;
    while target.exists() {
        target = downloads.join(format!("{stem} ({n}).{ext}"));
        n += 1;
    }
    std::fs::rename(file, &target).ok()?;
    Some(target)
}

/// Dress a finished download with the catalogue's own identity: name the
/// file `Artist - Title`, write title/artist/album tags, and swap the
/// embedded cover for the course's square album art (whatever the engine
/// embedded may be a video still).
async fn dress(path: std::path::PathBuf, meta: Option<&FetchMeta>) -> std::path::PathBuf {
    let Some(m) = meta else { return path };
    if m.title.trim().is_empty() {
        return path;
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("mp3")
        .to_string();
    let mut stem = if m.artist.trim().is_empty() {
        m.title.trim().to_string()
    } else {
        format!("{} - {}", m.artist.trim(), m.title.trim())
    };
    stem = sanitize_stem(&stem);
    let mut target = path.with_file_name(format!("{stem}.{ext}"));
    if target != path {
        let mut n = 2;
        while target.exists() {
            target = path.with_file_name(format!("{stem} ({n}).{ext}"));
            n += 1;
        }
        if std::fs::rename(&path, &target).is_err() {
            target = path;
        }
    }
    if let Err(err) = crate::tag_edit::write_tags_full(&target, &m.title, &m.artist, &m.album) {
        crate::log(&format!("tags: {err}"));
    }
    if let Some(url) = m.thumb.as_deref() {
        if let Some(bytes) = fetch_cover(url).await {
            if let Err(err) = crate::tag_edit::write_cover(&target, bytes) {
                crate::log(&format!("cover: {err}"));
            }
        }
    }
    target
}

/// File-name safe, bounded, never empty.
fn sanitize_stem(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        let bad = matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
            || c.is_control();
        out.push(if bad { ' ' } else { c });
    }
    let mut clean = String::with_capacity(out.len());
    let mut space = false;
    for c in out.chars() {
        if c == ' ' {
            if !space {
                clean.push(' ');
            }
            space = true;
        } else {
            clean.push(c);
            space = false;
        }
    }
    let trimmed = clean.trim().trim_matches('.').to_string();
    if trimmed.is_empty() {
        "track".to_string()
    } else {
        trimmed.chars().take(120).collect()
    }
}

/// Download the catalogue's square cover; refuses anything that is not a
/// raster image so a bad reply can never replace real art.
async fn fetch_cover(url: &str) -> Option<Vec<u8>> {
    let url = url.to_string();
    tokio::task::spawn_blocking(move || {
        let resp = ureq::get(&url)
            .set("User-Agent", "ting")
            .timeout(std::time::Duration::from_secs(20))
            .call()
            .ok()?;
        use std::io::Read;
        let mut bytes = Vec::new();
        resp.into_reader()
            .take(8 * 1024 * 1024)
            .read_to_end(&mut bytes)
            .ok()?;
        let looks_image = bytes.starts_with(&[0xFF, 0xD8, 0xFF])
            || bytes.starts_with(&[0x89, b'P', b'N', b'G'])
            || bytes.starts_with(b"GIF8");
        if looks_image {
            Some(bytes)
        } else {
            None
        }
    })
    .await
    .ok()
    .flatten()
}

/// Resolve the engine, installing it on first use. The download and
/// unpack run on a blocking task with progress flowing as Installing
/// events, so the UI never waits on the network.
async fn ensure_engine(
    tx: &tokio::sync::mpsc::UnboundedSender<FetchEvent>,
) -> Result<std::path::PathBuf, String> {
    // Test seams first: they pin the missing-engine story even on hosts
    // where a real engine is installed.
    let forced_missing = |name: &str| {
        std::env::var_os(name)
            .map(|v| v != "0")
            .unwrap_or(false)
    };
    if forced_missing("TING_SKIP_ENGINE_INSTALL") || forced_missing("TING_FORCE_NO_ENGINE") {
        return Err("could not run ratata: program not found".into());
    }
    if let Some(found) = crate::engine::find_engine() {
        return Ok(found);
    }
    let sender = tx.clone();
    let res = tokio::task::spawn_blocking(move || {
        let mut last_whole = -1.0f64;
        crate::engine::install(|pct| {
            // One event per whole percent: the row repaints smoothly
            // without flooding the channel.
            if pct >= last_whole + 1.0 || pct >= 99.9 {
                last_whole = pct;
                let _ = sender.send(FetchEvent::Installing { pct: pct as f32 });
            }
        })
    })
    .await;
    match res {
        Ok(Ok(p)) => Ok(p),
        Ok(Err(e)) => Err(format!("could not run ratata: {e}")),
        Err(_) => Err("could not run ratata: the engine installer stopped answering".into()),
    }
}

fn newest_mp3(dir: &std::path::Path) -> Option<std::path::PathBuf> {
    let mut best: Option<(std::time::SystemTime, std::path::PathBuf)> = None;
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let p = entry.path();
        let is_mp3 = p
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("mp3"))
            .unwrap_or(false);
        if is_mp3 {
            if let Ok(meta) = entry.metadata() {
                let t = meta
                    .modified()
                    .ok()
                    .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                if best.as_ref().map(|(bt, _)| t > *bt).unwrap_or(true) {
                    best = Some((t, p));
                }
            }
        }
    }
    best.map(|(_, p)| p)
}

/// Turn a tool/network error into a plain, kind message. Raw URLs and
/// tool diagnostic text are never shown to the user.
pub fn friendly_fetch_error(error: &str) -> String {
    let lower = error.to_lowercase();
    if lower.contains("could not run ratata") || lower.contains("not found") {
        "Couldn't set up the download tool — check your connection, then try again".to_string()
    } else if lower.contains("no file appeared") || error.trim().is_empty() {
        "That link didn't return any music — check the link, then press F to try again".to_string()
    } else {
        "Couldn't fetch that link — check the link or your connection, then press F to try again"
            .to_string()
    }
}

/// The catalogue id inside a watch link, when the URL carries one.
fn ytid_from_url(url: &str) -> Option<String> {
    let after = url.split_once("v=")?.1;
    let id: String = after
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if id.is_empty() {
        None
    } else {
        Some(id)
    }
}

pub fn on_fetch_event(app: &mut App, ev: FetchEvent) {
    match ev {
        FetchEvent::Installing { pct } => {
            // One setup row that breathes: it takes over the trailing
            // Started row (this fetch, still in preflight) instead of
            // stacking lines.
            if let Some(last) = app.fetch_log.last_mut() {
                if matches!(
                    last,
                    FetchEvent::Started { .. } | FetchEvent::Installing { .. }
                ) {
                    *last = FetchEvent::Installing { pct };
                    return;
                }
            }
            app.fetch_log.push(FetchEvent::Installing { pct });
            if app.fetch_log.len() > 50 {
                app.fetch_log.remove(0);
            }
            if pct < 1.0 {
                app.toast = Some((
                    "setting up the download tool — one moment, first run only".into(),
                    std::time::Instant::now(),
                ));
            }
        }
        FetchEvent::Installed => {
            // Setup is transient, not history: retire its row so this
            // fetch owns its own story again.
            while matches!(app.fetch_log.last(), Some(FetchEvent::Installing { .. })) {
                app.fetch_log.pop();
            }
        }
        FetchEvent::Started { ref url } => {
            app.live.current_url = Some(url.clone());
            if let Some(meta) = app.live.fetch_metas.remove(url) {
                app.live.fetch_meta = Some(meta);
            }
            app.fetch_log.push(ev);
            if app.fetch_log.len() > 50 {
                app.fetch_log.remove(0);
            }
            app.toast = Some((
                "fetching your music — it lands in your library when it's ready".into(),
                std::time::Instant::now(),
            ));
        }
        FetchEvent::Progress { pct } => {
            if let Some(id) = app.live.current_url.as_deref().and_then(ytid_from_url) {
                app.live.downloads.insert(id, pct);
            }
            app.toast = Some((
                format!("downloading… {pct:.0}% — Curl up, this won't take long"),
                std::time::Instant::now(),
            ));
        }
        FetchEvent::Done { title, path } => {
            // A fetch that started from a live row carries the row's real
            // identity; a pasted link falls back to the file name.
            let meta = app.live.fetch_meta.take();
            let picked = meta.is_some();
            let mut track = Track::local(std::path::PathBuf::from(&path));
            track.added = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            if let Some(m) = &meta {
                if !m.title.trim().is_empty() {
                    track.title = m.title.clone();
                }
                if !m.artist.trim().is_empty() {
                    track.artist = m.artist.clone();
                }
                if !m.album.trim().is_empty() {
                    track.album = m.album.clone();
                }
            } else {
                track.title = title.clone();
            }
            let label = if track.artist.trim().is_empty()
                || track.artist.eq_ignore_ascii_case("unknown artist")
            {
                track.title.clone()
            } else {
                format!("{} — {}", track.artist, track.title)
            };
            let mut lib = app.library.write();
            // One file, one row: a re-fetch (or a second Done for the same
            // file) updates the existing entry instead of appending a
            // duplicate next to it.
            let same_file = |t: &Track| {
                t.path
                    .as_ref()
                    .is_some_and(|p| p.to_string_lossy().eq_ignore_ascii_case(path.as_str()))
            };
            match lib.tracks.iter().position(&same_file) {
                Some(pos) => {
                    let t = &mut lib.tracks[pos];
                    t.title = track.title.clone();
                    t.artist = track.artist.clone();
                    t.album = track.album.clone();
                    t.path = Some(std::path::PathBuf::from(&path));
                    track = t.clone();
                }
                None => {
                    lib.tracks.push(track.clone());
                }
            }
            lib.bump();
            drop(lib);
            // The file was re-dressed on disk: drop the art cache so the
            // panel picks up the square cover instead of the old still.
            app.art_track_id = None;
            app.toast = Some((
                format!("“{label}” is in your library now — enjoy"),
                std::time::Instant::now(),
            ));
            if let Some(id) = app.live.current_url.take().and_then(|u| ytid_from_url(&u)) {
                app.live.downloads.remove(&id);
                app.live.downloaded.insert(id);
            }
            // Auto-play what just arrived when nothing is playing.
            // A song picked by name queues up behind the current one.
            let busy = app.audio_status.borrow().now_playing.is_some();
            if !busy {
                let _ = app.audio_cmd.send(crate::audio::AudioCommand::Play(track));
            } else if picked {
                let _ = app
                    .audio_cmd
                    .send(crate::audio::AudioCommand::AddToQueue(track));
            }
        }
        FetchEvent::Failed { ref url, ref error } => {
            if let Some(id) = ytid_from_url(url) {
                app.live.downloads.remove(&id);
            }
            app.live.current_url = None;
            // Its identity goes with it, or the next song would wear it.
            app.live.fetch_metas.remove(url);
            app.live.fetch_meta = None;
            // One fetch, one row (H1): a failure RETIRES the matching
            // Started row instead of stacking a second one on top.
            if let Some(pos) = app
                .fetch_log
                .iter()
                .position(|e| matches!(e, FetchEvent::Started { url: u } if u == url))
            {
                app.fetch_log[pos] = ev.clone();
            } else {
                app.fetch_log.push(ev.clone());
                if app.fetch_log.len() > 50 {
                    app.fetch_log.remove(0);
                }
            }
            app.toast = Some((friendly_fetch_error(error), std::time::Instant::now()));
        }
    }
}

#[cfg(test)]
mod quality_tests {
    use super::*;

    #[test]
    fn source_categories_are_generic() {
        assert_eq!(source_for_url("https://example.com/watch?v=1"), "video");
        assert_eq!(
            source_for_url("https://example.com/podcast/ep1"),
            "podcasts"
        );
        assert_eq!(
            source_for_url("https://example.com/song.mp3"),
            "direct file"
        );
        assert_eq!(source_for_url("https://example.com/track"), "audio");
    }

    #[test]
    fn per_source_quality_overrides_the_global_choice() {
        let mut settings = ting_core::Settings::default();
        settings.quality = "balanced".into();
        settings
            .source_qualities
            .insert("video".into(), "hi".into());
        assert_eq!(
            quality_for_url(&settings, "https://example.com/watch?v=1"),
            "hi"
        );
        assert_eq!(
            quality_for_url(&settings, "https://example.com/track"),
            "balanced"
        );
    }

    #[test]
    fn failed_fetch_messages_are_kind_and_plain() {
        let offline = friendly_fetch_error("could not run ratata: not found");
        assert!(offline.contains("download tool"), "{offline}");
        assert!(!offline.contains("ratata:"), "no tool diagnostics leak");
        let empty = friendly_fetch_error("ratata finished but no file appeared");
        assert!(empty.contains("didn't return any music"), "{empty}");
        assert!(!empty.contains("http"), "no raw link leaks");
    }
}

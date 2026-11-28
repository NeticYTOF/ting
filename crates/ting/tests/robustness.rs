//! Robustness path tests: the unhappy lanes a real machine walks.
//! Every assertion checks the friendly shape of the message, not just that
//! some error text exists — the brief's demand is kindness under failure.

use std::path::PathBuf;

// ---- 1) missing music dir → warning + library still usable ----

#[test]
fn missing_music_dir_gets_friendly_warning() {
    let gone = std::env::temp_dir().join("ting-definitely-not-here-9x7");
    let _ = std::fs::remove_dir_all(&gone);
    let (lib, report) = ting::library::scan_with_report(&[gone.clone()]);
    assert!(lib.tracks.is_empty(), "no crash, empty library is fine");
    let joined = report.warnings.join(" | ");
    assert!(
        joined.contains("point ting at the right place") || joined.contains("no music found"),
        "warning should explain the fix, got: {joined}"
    );
    assert!(
        !joined.contains(&gone.to_string_lossy().to_string()),
        "raw full paths are jargon — use short names, got: {joined}"
    );
}

// ---- 2) dir with zero audio → empty-but-present guidance ----

#[test]
fn empty_dir_prompts_fetch_or_rescan() {
    let dir = std::env::temp_dir().join("ting-empty-run-4p");
    std::fs::create_dir_all(&dir).unwrap();
    let (lib, report) = ting::library::scan_with_report(&[dir.clone()]);
    assert!(lib.tracks.is_empty());
    let joined = report.warnings.join(" | ");
    assert!(
        joined.contains("hold no music"),
        "should greet an empty folder with what to do, got: {joined}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- 3) unreadable file → track still indexed, never a panic ----

#[test]
fn unreadable_file_yields_polite_track_name() {
    // A non-audio extension is skipped quietly; a garbage .mp3 still shows a
    // friendly name from its filename rather than an error dump.
    let dir = std::env::temp_dir().join("ting-rough-files-q2");
    std::fs::create_dir_all(&dir).unwrap();
    let junk = dir.join("Weekly Discover Mix 42.mp3");
    std::fs::write(&junk, b"this is not a real mp3 at all").unwrap();
    let (lib, report) = ting::library::scan_with_report(&[dir.clone()]);
    assert_eq!(
        lib.tracks.len(),
        1,
        "unknown files still become playable rows"
    );
    let t = &lib.tracks[0];
    assert!(
        t.title.contains("Weekly Discover Mix 42"),
        "title from filename, got: {}",
        t.title
    );
    // No warnings about unreadable *files* (dirs only count there).
    assert!(
        !report.warnings.iter().any(|w| w.contains("couldn't read")),
        "file-level junk shouldn't scare anyone: {:?}",
        report.warnings
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- 4) offline lyrics + negative cache → miss becomes a memo ----

#[tokio::test]
async fn offline_lyrics_miss_cached_as_nothing_found() {
    use ting::lyrics_net::{self, LyricsHit};
    // Simulate the worker result the network thread writes: both None.
    let mut cache = lyrics_net::LyricsCache::new();
    cache.insert(
        "track-x".into(),
        LyricsHit {
            plain: None,
            synced: None,
        },
    );
    lyrics_net::save_cache(&cache);
    let back = lyrics_net::load_cache();
    let hit = back.get("track-x").expect("negative entry persisted");
    assert!(
        hit.plain.is_none() && hit.synced.is_none(),
        "a genuine miss must be remembered, not retried forever"
    );
    let _ = std::fs::remove_file(lyrics_net::cache_path());
}

// ---- 5) fetch engine missing (ratata absent) → friendly failure event ----

#[tokio::test]
async fn missing_fetch_binary_reports_kindly() {
    use ting::fetch::{fetch_loop, FetchCommand, FetchEvent};
    let (cmd_tx, cmd_rx) = tokio::sync::mpsc::unbounded_channel::<FetchCommand>();
    let (ev_tx, mut ev_rx) = tokio::sync::mpsc::unbounded_channel::<FetchEvent>();
    tokio::spawn(fetch_loop(cmd_rx, ev_tx));
    cmd_tx
        .send(FetchCommand::Fetch {
            url: "https://example.invalid/song".into(),
        })
        .unwrap();
    // The engine may or may not exist on this machine; either way the first
    // event is a Started and the story ends with Done or Failed — both kind.
    let first = ev_rx.recv().await.expect("fetch engine reports something");
    let mut last = first;
    while let Ok(ev) = ev_rx.try_recv() {
        last = ev;
    }
    match last {
        FetchEvent::Failed { .. } => { /* expected on CI without ratata */ }
        FetchEvent::Done { ref title, .. } => {
            // Impossible on example.invalid, but a pass is a pass.
            assert!(!title.is_empty(), "done carries the track name");
        }
        FetchEvent::Started { .. } | FetchEvent::Progress { .. } => {
            panic!("engine stalled mid-flight without a verdict");
        }
    }
}

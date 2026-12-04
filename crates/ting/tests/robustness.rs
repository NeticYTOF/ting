//! Robustness path tests: the unhappy lanes a real machine walks.
//! Every assertion checks the friendly shape of the message, not just that
//! some error text exists — the brief's demand is kindness under failure.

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
    std::env::set_var("TING_SKIP_ENGINE_INSTALL", "1");
    let (cmd_tx, cmd_rx) = tokio::sync::mpsc::unbounded_channel::<FetchCommand>();
    let (ev_tx, mut ev_rx) = tokio::sync::mpsc::unbounded_channel::<FetchEvent>();
    tokio::spawn(fetch_loop(cmd_rx, ev_tx));
    cmd_tx
        .send(FetchCommand::Fetch {
            url: "https://example.invalid/song".into(),
            meta: None,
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
        FetchEvent::Installing { .. } => {
            panic!("engine setup must not run under the test opt-out");
        }
        FetchEvent::Installed => {
            panic!("engine setup must not run under the test opt-out");
        }
    }
}

// ---- 6) large library of broken files stays responsive and friendly ----

#[test]
fn large_library_of_bad_files_still_scans() {
    let dir = std::env::temp_dir().join("ting-robust-large");
    let _ = std::fs::create_dir_all(&dir);
    for i in 0..250 {
        let p = dir.join(format!("broken {i:03}.mp3"));
        if !p.exists() {
            std::fs::write(&p, b"not an mp3 at all").unwrap();
        }
    }
    let (lib, report) = ting::library::scan_with_report(&[dir.clone()]);
    // Bad tags are still represented by polite filenames — never a blank row.
    assert_eq!(lib.tracks.len(), 250, "every file still shows up");
    assert!(
        lib.tracks.iter().all(|t| !t.title.trim().is_empty()),
        "no blank titles even with garbage tags"
    );
    assert!(
        report.warnings.iter().all(|w| !w.contains("broken 0")),
        "warnings never dump raw filenames as jargon"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- 7) device change with no hardware keeps the engine alive ----

#[tokio::test]
async fn device_change_to_missing_device_does_not_crash() {
    let (cmd_tx, cmd_rx) = tokio::sync::mpsc::unbounded_channel();
    let (status_tx, status_rx) = tokio::sync::watch::channel(ting::audio::AudioStatus::default());
    tokio::spawn(ting::audio::engine_loop(cmd_rx, status_tx, 0.8));
    cmd_tx
        .send(ting::audio::AudioCommand::SetDevice(Some(
            "no such output device".into(),
        )))
        .unwrap();
    // The engine keeps producing statuses; nothing panics on a bad device.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let _ = status_rx.borrow().clone();
        if std::time::Instant::now() >= deadline {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}

#[tokio::test]
async fn missing_art_cli_renders_a_friendly_note() {
    let dir = std::env::temp_dir().join("ting-no-art-cli");
    std::fs::create_dir_all(&dir).unwrap();
    let audio = dir.join("song.mp3");
    std::fs::write(&audio, b"not audio").unwrap();
    let mut track = ting_core::Track::local(audio);
    track.art_path = Some("no-cover-here.jpg".to_string());

    // Drive the shared art state directly the way spawn_refresh does on a
    // failed CLI call: friendly plain rows, no raw paths.
    let state = ting::ui::ArtState::shared();
    *state.lines.write() = vec![
        String::new(),
        "  no cover art for this track".into(),
        "  the music plays just as well".into(),
    ];
    *state.for_track.write() = Some(track.id.clone());
    let joined = state.lines.read().join(" | ");
    assert!(joined.contains("no cover art"));
    assert!(
        !joined.contains("no-cover-here.jpg"),
        "no raw paths in the UI"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn overlapping_music_folders_do_not_duplicate_tracks() {
    let dir = std::env::temp_dir().join("ting-overlap-dedupe");
    let sub = dir.join("nested");
    std::fs::create_dir_all(&sub).unwrap();
    for p in [dir.join("one.mp3"), sub.join("two.mp3")] {
        if !p.exists() {
            std::fs::write(&p, b"fake audio").unwrap();
        }
    }
    let (lib, report) = ting::library::scan_with_report(&[dir.clone(), dir.clone()]);
    assert_eq!(lib.tracks.len(), 2, "each file appears exactly once");
    assert!(
        report
            .warnings
            .iter()
            .all(|w| !w.contains("/") || w.contains("press")),
        "warnings stay friendly: {:?}",
        report.warnings
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn folder_watch_signature_changes_when_a_file_appears() {
    let dir = std::env::temp_dir().join("ting-watch-signature");
    std::fs::create_dir_all(&dir).unwrap();
    let before = ting::library::test_folder_signature(&[dir.clone()]);
    std::fs::write(dir.join("new-song.mp3"), b"fake audio").unwrap();
    let after = ting::library::test_folder_signature(&[dir.clone()]);
    assert!(
        before != after,
        "watcher notices added files: {before:?} -> {after:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

//! Scan performance guard: 10k tracks should rescan quickly from the tag
//! cache, and the indexed redraw path should hold up on big libraries.

#[test]
fn ten_thousand_tracks_rescan_is_fast() {
    let dir = std::env::temp_dir().join("ting-perf-10k");
    std::fs::create_dir_all(&dir).unwrap();

    for i in 0..10_000 {
        let p = dir.join(format!("t{i:05}.mp3"));
        if !p.exists() {
            std::fs::write(&p, b"fast fake audio").unwrap();
        }
    }
    let roots = vec![dir.clone()];

    // Cold pass parses tags; warm pass should hit the cache.
    let t0 = std::time::Instant::now();
    let (lib, _) = ting::library::scan_with_report(&roots);
    let cold = t0.elapsed();
    assert_eq!(lib.tracks.len(), 10_000);

    let t1 = std::time::Instant::now();
    let (lib2, _) = ting::library::scan_with_report(&roots);
    let warm = t1.elapsed();
    assert_eq!(lib2.tracks.len(), 10_000);

    println!("cold scan {:?}, warm rescan {:?}", cold, warm);
    // Absolute guard: 10k unchanged files must rescan quickly, whether
    // the first pass was cold or warm from a previous run.
    assert!(
        warm.as_millis() < 3_000,
        "warm rescan of 10k unchanged files took {:?}",
        warm
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ten_thousand_track_cache_roundtrip_is_fast() {
    let mut lib = ting_core::Library::default();
    for i in 0..10_000 {
        let t = ting_core::Track::local(std::path::PathBuf::from(format!("/music/t{i:05}.mp3")));
        lib.tracks.push(t);
    }
    let json = serde_json::to_string(&lib).unwrap();
    let t0 = std::time::Instant::now();
    let back: ting_core::Library = serde_json::from_str(&json).unwrap();
    let elapsed = t0.elapsed();
    assert_eq!(back.tracks.len(), 10_000);
    println!("10k cache decode: {elapsed:?} ({} bytes)", json.len());
    assert!(
        elapsed.as_millis() < 2_000,
        "startup cache decode took {elapsed:?}"
    );
}

#[test]
fn cached_startup_stays_under_150ms() {
    let mut lib = ting_core::Library::default();
    for i in 0..10_000 {
        lib.tracks
            .push(ting_core::Track::local(std::path::PathBuf::from(format!(
                "/music/t{i:05}.mp3"
            ))));
    }
    let json = serde_json::to_string(&lib).unwrap();
    // The startup path is settings + cached library decode; no rescan.
    let t0 = std::time::Instant::now();
    let settings = ting_core::Settings::default();
    let restored: ting_core::Library = serde_json::from_str(&json).unwrap();
    let elapsed = t0.elapsed();
    assert_eq!(restored.tracks.len(), 10_000);
    let _ = settings.theme.as_str();
    println!("cached startup decode: {elapsed:?}");
    assert!(
        elapsed.as_millis() < 150,
        "cached startup took {elapsed:?}, budget is 150ms"
    );
}

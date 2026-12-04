//! Live catalogue checks (network). Off by default so the suite stays
//! offline-fast; run with `TING_TEST_NETWORK=1 cargo test -p ting
//! --test search_live -- --nocapture` on a connected machine.

fn enabled() -> bool {
    std::env::var_os("TING_TEST_NETWORK")
        .map(|v| v != "0")
        .unwrap_or(false)
}

#[test]
fn catalogue_answers_a_typo_query_with_songs() {
    if !enabled() {
        return;
    }
    let songs = ting::search::ytmusic_search("kendric lamar dna").expect("search answers");
    assert!(!songs.is_empty(), "typo query still finds rows");
    let first = &songs[0];
    assert!(!first.ytid.is_empty());
    assert!(
        first.title.to_lowercase().contains("dna")
            || first.artist.to_lowercase().contains("kendrick"),
        "YouTube's own correction leads with the right song: {first:?}"
    );
    assert!(first.duration_secs.is_some(), "songs carry durations");
}

#[test]
fn popular_shelf_loads_and_caches() {
    if !enabled() {
        return;
    }
    let a = ting::search::popular_songs_cached().expect("popular loads");
    assert!(a.len() >= 20, "a shelf, not a crumb: {}", a.len());
    assert!(!a[0].title.is_empty() && !a[0].artist.is_empty());
    let b = ting::search::popular_songs_cached().expect("cached");
    assert_eq!(a.len(), b.len(), "session cache holds");
    assert_eq!(a[0].ytid, b[0].ytid);
}

#[test]
fn suggestions_answer_for_a_typo() {
    if !enabled() {
        return;
    }
    let s = ting::search::suggestions_for("blindng lights").unwrap_or_default();
    // The endpoint may legitimately answer empty for odd inputs; when it
    // answers, it must be useful text.
    if !s.is_empty() {
        assert!(s.to_lowercase().contains("blinding"), "suggestion: {s}");
    }
}

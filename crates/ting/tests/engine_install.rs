//! The first-run engine install, exercised for real (network, ~45 MB
//! package). Off by default so the suite stays offline-fast; run with
//! `TING_TEST_ENGINE_INSTALL=1 cargo test -p ting --test engine_install`
//! on a machine (or with a PATH) where ratata is not yet present.

#[test]
fn installs_the_engine_on_demand() {
    let enabled = std::env::var_os("TING_TEST_ENGINE_INSTALL")
        .map(|v| v != "0")
        .unwrap_or(false);
    if !enabled {
        return;
    }
    let mut ticks = Vec::new();
    let path = ting::engine::install(|pct| ticks.push(pct)).expect("engine installs");
    assert!(path.is_file(), "engine lands as a real file: {path:?}");
    assert!(
        ticks.iter().any(|p| *p > 0.0 && *p < 100.0),
        "progress reported while downloading: {ticks:?}"
    );
    assert_eq!(ticks.last().copied(), Some(100.0), "finishes at 100%");
    // A second call must find the installed engine instead of redownloading.
    let again = ting::engine::install(|_| {}).expect("locates the installed engine");
    assert_eq!(again, path);
}

//! H1 regression: a fetch that fails must cost ONE recent-fetches row and
//! must never hang the event stream — the UI loop drains with try_recv, so
//! a stalled engine would read as keys going raw and the app freezing.

use ting::app::*;
use ting::audio::RepeatMode;
use ting::fetch::{fetch_loop, FetchCommand, FetchEvent};
use ting::ui::ArtState;

fn test_app() -> App {
    let (audio_cmd_tx, _audio_cmd_rx) = tokio::sync::mpsc::unbounded_channel();
    let (_status_tx, status_rx) = tokio::sync::watch::channel(ting::audio::AudioStatus::default());
    let (_ft, fetch_event_rx) = tokio::sync::mpsc::unbounded_channel();
    let (fetch_cmd_tx, _frx) = tokio::sync::mpsc::unbounded_channel();
    let library = std::sync::Arc::new(parking_lot::RwLock::new(ting_core::Library::default()));
    App {
        should_quit: false,
        view_before_settings: None,
        view: View::Player,
        tab: Tab::NowPlaying,
        settings: ting_core::Settings::default(),
        library,
        audio_cmd: audio_cmd_tx,
        audio_status: status_rx,
        fetch_events: fetch_event_rx,
        watch_sig: (0, 0),
        watch_at: None,
        scan_reports: {
            let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
            drop(tx);
            rx
        },
        scan_note_tx: {
            let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
            drop(rx);
            tx
        },
        fetch_cmds: fetch_cmd_tx,
        toast: None,
        last_drawn_view: None,
        focused_list: FocusList::Sidebar,
        show_help: false,
        tour_step: None,
        tour_at: None,
        fetch_log: Vec::new(),
        artist_list_height: 0,
        selected_sidebar: SidebarSection::RecentlyPlayed,
        sidebar_rows: Vec::new(),
        recent: Vec::new(),
        last_track_id: None,
        selected_index: 0,
        show_fetch_prompt: false,
        fetch_prompt_text: String::new(),
        art_state: ArtState::shared(),
        peak_history: Vec::new(),
        show_visualizer: true,
        visualizer: ting::ui::VisualizerKind::default(),
        queue_sel: 0,
        palette_open: false,
        palette_query: String::new(),
        palette_sel: 0,
        search_open: false,
        search_query: String::new(),
        search_sel: 0,
        search_results: Vec::new(),
        muted: false,
        sort_mode: ting_core::SortMode::default(),
        filter_artist: None,
        filter_album: None,
        list_cache_key: (0, 0, 0),
        list_cache: Vec::new(),
        list_cache_artist: None,
        list_cache_album: None,
        art_cols: 0,
        art_rows: 0,
        wave_rect: None,
        tab_rects: Vec::new(),
        list_rect: None,
        viz_rect: None,
        viz_levels: Vec::new(),
        viz_peaks: Vec::new(),
        viz_rows: Vec::new(),
        search_rects: Vec::new(),
        search_kinds: Vec::new(),
        search_labels: Vec::new(),
        source_quality_sel: 0,
        stream_source: 0,
        repeat: RepeatMode::Off,
        seekbar_held: false,
        pill_index: 0,
        visible_tracks: Vec::new(),
        art_track_id: None,
        pill_mode: false,
        pill_expanded: false,
        pill_drag_dx: 0,
        viz_sidebar_sel: 0,
        visualizer_tab: 0,
        pill_drag_dy: 0,
        desktop_pill: std::sync::Arc::new(parking_lot::RwLock::new(
            ting::ui::desktop_pill::PillState {
                corner: ting::ui::desktop_pill::Corner::BottomRight,
                title: String::new(),
                artist: String::new(),
                playing: false,
                spectrum: [0.0; 32],
                art_rows: Vec::new(),
                audible: false,
            },
        )),
        desktop_pill_on: false,
        playlists: parking_lot::RwLock::new(ting_core::Playlists::default()),
        playlist_prompt: None,
        last_deleted_playlist: None,
        play_counts: std::collections::HashMap::new(),
        lyrics_shared: std::sync::Arc::new(parking_lot::RwLock::new(
            ting::lyrics_net::LyricsCache::new(),
        )),
        lyrics_pending: std::collections::HashSet::new(),
        lyrics_offset: 0,
        settings_sel: 0,
        settings_prompt: None,
        tag_edit: None,
        tag_undo: None,
        sleep_deadline: None,
        scrobbles: ting_core::ScrobbleLog::default(),
        device_list: Vec::new(),
        device_sel: 0,
        device_chooser_open: false,
        detail_focus: None,
        detail_tracks: Vec::new(),
        detail_sel: 0,
        scan_warnings: Vec::new(),
        lib_snapshot: (0, std::sync::Arc::new(Vec::new())),
    }
}

#[tokio::test]
async fn one_failed_fetch_leaves_one_row_not_two() {
    let mut app = test_app();
    // Started then Failed for the SAME url — what a missing engine emits.
    let url = "https://example.invalid/a".to_string();
    ting::fetch::on_fetch_event(&mut app, FetchEvent::Started { url: url.clone() });
    ting::fetch::on_fetch_event(
        &mut app,
        FetchEvent::Failed {
            url,
            error: "could not run ratata: program not found".into(),
        },
    );
    let rows = app.fetch_log.len();
    assert_eq!(rows, 1, "one fetch must cost one row, found {rows}");
    // And the surviving row tells the failure story, not a stale spinner.
    assert!(matches!(
        app.fetch_log.last(),
        Some(FetchEvent::Failed { .. })
    ));
}

#[tokio::test]
async fn started_row_is_kept_for_a_second_url() {
    let mut app = test_app();
    ting::fetch::on_fetch_event(
        &mut app,
        FetchEvent::Started {
            url: "https://example.invalid/keep".into(),
        },
    );
    ting::fetch::on_fetch_event(
        &mut app,
        FetchEvent::Failed {
            url: "https://example.invalid/gone".into(),
            error: "could not run ratata: program not found".into(),
        },
    );
    // The unrelated Started row survives; the Failed orphan still lands.
    assert_eq!(app.fetch_log.len(), 2);
}

#[tokio::test]
async fn fetch_failure_returns_control_promptly() {
    // Drive the real loop end to end with a URL that cannot succeed:
    // whatever the engine situation on this host, the story must reach a
    // terminal event quickly — not hang in an R-state child wait.
    let (cmd_tx, cmd_rx) = tokio::sync::mpsc::unbounded_channel::<FetchCommand>();
    let (ev_tx, mut ev_rx) = tokio::sync::mpsc::unbounded_channel::<FetchEvent>();
    tokio::spawn(fetch_loop(cmd_rx, ev_tx));
    cmd_tx
        .send(FetchCommand::Fetch {
            url: "https://127.0.0.1:9/none".into(),
        })
        .unwrap();
    let started = tokio::time::timeout(std::time::Duration::from_secs(5), ev_rx.recv()).await;
    assert!(started.is_ok(), "no Started within 5s");
    let done = tokio::time::timeout(std::time::Duration::from_secs(30), ev_rx.recv()).await;
    let terminal = match done {
        Ok(Some(ev @ FetchEvent::Done { .. })) | Ok(Some(ev @ FetchEvent::Failed { .. })) => ev,
        other => panic!("engine never finished: {other:?}"),
    };
    // When it failed, the toast stays the friendly line, not raw stderr.
    if let FetchEvent::Failed { error, .. } = &terminal {
        let mut app = test_app();
        let ev = FetchEvent::Failed {
            url: "https://127.0.0.1:9/none".into(),
            error: error.clone(),
        };
        ting::fetch::on_fetch_event(&mut app, ev);
        let (toast, _) = app.toast.expect("failed sets a toast");
        assert!(
            !toast.contains("ratata:"),
            "no tool diagnostics leak into the toast: {toast}"
        );
        assert_eq!(app.fetch_log.len(), 1);
    }
}

#[tokio::test]
async fn repeated_failures_do_not_grow_the_log() {
    let mut app = test_app();
    for i in 0..3 {
        let url = format!("https://example.invalid/x{i}");
        ting::fetch::on_fetch_event(&mut app, FetchEvent::Started { url: url.clone() });
        ting::fetch::on_fetch_event(
            &mut app,
            FetchEvent::Failed {
                url,
                error: "could not run ratata: program not found".into(),
            },
        );
    }
    assert_eq!(
        app.fetch_log.len(),
        3,
        "each fetch contributes exactly one row"
    );
}

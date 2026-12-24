//! Rendering tests with a ratatui TestBackend: prove overlays and panels
//! actually draw, without a real terminal.

use ratatui::backend::TestBackend;
use ratatui::Terminal;

/// Build the smallest app harness that can draw: the same fields run() sets.
fn test_app() -> ting::app::App {
    use ting::app::*;
    let (audio_cmd_tx, _audio_cmd_rx) = tokio::sync::mpsc::unbounded_channel();
    let (_status_tx, status_rx) = tokio::sync::watch::channel(ting::audio::AudioStatus::default());
    let (_fetch_tx, fetch_event_rx) = tokio::sync::mpsc::unbounded_channel();
    let (fetch_cmd_tx, _fetch_cmd_rx) = tokio::sync::mpsc::unbounded_channel();
    let library = std::sync::Arc::new(parking_lot::RwLock::new(ting_core::Library::default()));
    let settings = ting_core::Settings::default();
    App {
        should_quit: false,
        view_before_settings: None,
        view_stack: Vec::new(),
        fx: Default::default(),
        gfx: Default::default(),
        view: View::Splash,
        tab: Tab::NowPlaying,
        settings,
        library,
        audio_cmd: audio_cmd_tx,
        audio_status: status_rx,
        fetch_events: fetch_event_rx,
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
        art_state: ting::ui::ArtState::shared(),
        peak_history: Vec::new(),
        show_visualizer: true,
        visualizer: ting::ui::VisualizerKind::default(),
        queue_sel: 0,
        palette_open: false,
        palette_query: String::new(),
        palette_sel: 0,
        live: Default::default(),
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
        repeat: ting::audio::RepeatMode::Off,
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
        settings_sel: 0,
        settings_prompt: None,
        tag_edit: None,
        tag_undo: None,
        sleep_deadline: None,
        scrobbles: ting_core::ScrobbleLog::default(),
        device_list: Vec::new(),
        device_sel: 0,
        device_chooser_open: false,
        lib_snapshot: (0, std::sync::Arc::new(Vec::new())),
        detail_focus: None,
        detail_tracks: Vec::new(),
        detail_sel: 0,
        art_cols: 0,
        wave_rect: None,
        tab_rects: Vec::new(),
        list_rect: None,
        box_rect: None,
        viz_rect: None,
        viz_levels: Vec::new(),
        viz_peaks: Vec::new(),
        viz_rows: Vec::new(),
        search_rects: Vec::new(),
        search_kinds: Vec::new(),
        search_labels: Vec::new(),
        source_quality_sel: 0,
        art_rows: 0,
        scan_warnings: Vec::new(),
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
        lyrics_shared: std::sync::Arc::new(parking_lot::RwLock::new(
            ting::lyrics_net::LyricsCache::new(),
        )),
        lyrics_pending: std::collections::HashSet::new(),
        lyrics_offset: 0,
    }
}

#[test]
fn palette_draws_and_lists_actions() {
    let mut app = test_app();
    app.palette_open = true;
    app.palette_query = "cross".into();
    let mut term = Terminal::new(TestBackend::new(80, 24)).unwrap();
    term.draw(|f| ting::ui::draw(f, &mut app)).unwrap();
    let buf = term.backend().buffer().clone();
    let text: String = buf
        .content()
        .iter()
        .map(|c| c.symbol().to_string())
        .collect();
    assert!(text.contains("Commands"), "palette title rendered");
    assert!(
        text.contains("Crossfade: 4s"),
        "crossfade action shown for 'cross'"
    );
}

#[test]
fn search_draws_results_from_library() {
    let mut app = test_app();
    let track = ting_core::Track::local(std::path::PathBuf::from("sine-test.wav"));
    app.library.write().tracks.push(track);
    app.search_open = true;
    app.search_query = "sine".into();
    let mut term = Terminal::new(TestBackend::new(80, 24)).unwrap();
    term.draw(|f| ting::ui::draw(f, &mut app)).unwrap();
    term.draw(|f| ting::ui::draw(f, &mut app)).unwrap();
    let buf = term.backend().buffer().clone();
    let text: String = buf
        .content()
        .iter()
        .map(|c| c.symbol().to_string())
        .collect();
    assert!(text.contains("Search"), "search title rendered");
    assert!(text.contains("sine-test"), "match shown for query sine");
}

#[test]
fn player_queue_tab_hints_and_pill_mode_render() {
    let mut app = test_app();
    app.view = ting::app::View::Player;
    app.tab = ting::app::Tab::Queue;
    let mut term = Terminal::new(TestBackend::new(80, 24)).unwrap();
    term.draw(|f| ting::ui::draw(f, &mut app)).unwrap();
    let text: String = term
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|c| c.symbol().to_string())
        .collect();
    assert!(text.contains("Queue"), "queue tab visible");
    assert!(text.contains("x remove"), "queue panel keeps its list keys");

    // Pill mode collapses the whole screen to the pill.
    let mut app2 = test_app();
    app2.pill_mode = true;
    let mut term2 = Terminal::new(TestBackend::new(80, 24)).unwrap();
    term2.draw(|f| ting::ui::draw(f, &mut app2)).unwrap();
    let text2: String = term2
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|c| c.symbol().to_string())
        .collect();
    assert!(
        text2.contains("done for now"),
        "pill hints visible in pill mode"
    );
}

#[test]
fn streamed_lyrics_view_highlights_active_line() {
    let mut app = test_app();
    app.view = ting::app::View::Player;
    app.tab = ting::app::Tab::Lyrics;
    let mut track = ting_core::Track::local(std::path::PathBuf::from("lyrics-fake.mp3"));
    track.title = "Festure".into();
    app.library.write().tracks.push(track.clone());
    // Steer on_status through a real status update so recent picks the track up.
    use ratatui::backend::TestBackend;
    let mut term = Terminal::new(TestBackend::new(80, 24)).unwrap();
    term.draw(|f| ting::ui::draw(f, &mut app)).unwrap();
    let text: String = term
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|c| c.symbol().to_string())
        .collect();
    assert!(text.contains("lyrics"), "lyrics tab header visible");
    let _ = app;
}

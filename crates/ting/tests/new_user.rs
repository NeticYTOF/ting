//! New-user walkthrough: a brand-new config, empty library, adding a folder,
//! playing, searching, queueing, playlists, lyrics, themes and the pill.

use ratatui::backend::TestBackend;
use ratatui::Terminal;

fn test_app() -> ting::app::App {
    use ting::app::*;
    let (audio_cmd_tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let (status_tx, status_rx) = tokio::sync::watch::channel(playing_status());
    let (_ft, fetch_event_rx) = tokio::sync::mpsc::unbounded_channel();
    let (fetch_cmd_tx, _frx) = tokio::sync::mpsc::unbounded_channel();
    let library = std::sync::Arc::new(parking_lot::RwLock::new(ting_core::Library::default()));
    let t = ting_core::Track::local(std::path::PathBuf::from(
        "Midnight Station — the longest title we could reasonably ship.mp3",
    ));
    library.write().tracks.push(t);
    let settings = ting_core::Settings::default();
    let app = App {
        should_quit: false,
        view_before_settings: None,
        view_stack: Vec::new(),
        fx: Default::default(),
        gfx: Default::default(),
        view: View::Player,
        tab: Tab::NowPlaying,
        settings,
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
        art_cols: 0,
        art_rows: 0,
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
    };
    let _ = status_tx;
    app
}
fn playing_status() -> ting::audio::AudioStatus {
    let t = ting_core::Track::local(std::path::PathBuf::from(
        "Midnight Station — the longest title we could reasonably ship.mp3",
    ));
    let mut s = ting::audio::AudioStatus::default();
    s.now_playing = Some(t);
    s.playing = true;
    s.elapsed_secs = 45.0;
    s.total_secs = 181.0;
    s.volume = 0.65;
    s
}

fn screen(w: u16, h: u16, app: &mut ting::app::App) -> String {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| ting::ui::draw(f, app)).unwrap();
    let buf = term.backend().buffer().clone();
    (0..h)
        .map(|y| {
            let b = &buf;
            (0..w)
                .map(move |x| b[(x, y)].symbol().to_string())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn key(app: &mut ting::app::App, c: char) {
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
    futures::executor::block_on(ting::ui::on_key(
        app,
        KeyEvent {
            code: KeyCode::Char(c),
            modifiers: KeyModifiers::NONE,
            kind: KeyEventKind::Press,
            state: crossterm::event::KeyEventState::NONE,
        },
    ));
}

#[tokio::test]
async fn brand_new_user_walkthrough() {
    let mut app = test_app();
    app.tour_step = Some(0);
    let tour = screen(80, 24, &mut app);
    assert!(tour.contains("Welcome to ting") && tour.contains("Enter"));

    app.tour_step = None;
    app.view = ting::app::View::Player;
    let fresh = ting::audio::AudioStatus::default();
    app.audio_status = tokio::sync::watch::channel(fresh).1;
    app.library.write().tracks.clear();
    let empty = screen(80, 24, &mut app);
    assert!(empty.contains("press o to add"));

    let dir = std::env::temp_dir().join("ting-new-user-folder");
    std::fs::create_dir_all(&dir).unwrap();
    let audio = dir.join("first song.wav");
    if !audio.exists() {
        std::fs::write(&audio, b"fake audio").unwrap();
    }
    let (scanned, _) = ting::library::scan_with_report(&[dir.clone()]);
    assert_eq!(scanned.tracks.len(), 1);
    *app.library.write() = scanned.clone();
    app.visible_tracks = scanned.tracks.clone();
    app.selected_index = 0;
    let frame = screen(80, 24, &mut app);
    assert!(
        frame.contains("first song"),
        "library row visible: {frame:?}"
    );

    key(&mut app, ' ');
    key(&mut app, '/');
    assert!(app.search_open, "search opened");
    let search = screen(80, 24, &mut app);
    assert!(search.contains("Search") || search.contains("searches your music"));

    app.search_open = false;
    key(&mut app, 'a');
    key(&mut app, 'N');
    assert!(app.playlist_prompt.is_some(), "playlist prompt opens");
    for ch in "road trip".chars() {
        key(&mut app, ch);
    }
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
    futures::executor::block_on(ting::ui::on_key(
        &mut app,
        KeyEvent {
            code: KeyCode::Enter,
            modifiers: KeyModifiers::NONE,
            kind: KeyEventKind::Press,
            state: crossterm::event::KeyEventState::NONE,
        },
    ));
    assert!(
        app.playlists
            .read()
            .names()
            .iter()
            .any(|n| n == "road trip"),
        "playlist was actually created"
    );
    let with_playlist = screen(80, 24, &mut app);
    assert!(
        with_playlist.contains("road trip"),
        "playlist visible in sidebar"
    );

    app.playlist_prompt = None;
    app.tab = ting::app::Tab::Lyrics;
    let lyrics = screen(80, 24, &mut app);
    assert!(lyrics.contains("lyrics go here"), "empty lyrics copy");

    for _ in 0..8 {
        key(&mut app, 'T');
    }
    let _ = screen(80, 24, &mut app);

    key(&mut app, 'm');
    assert!(app.pill_mode, "pill toggled");
    assert!(!screen(80, 24, &mut app).trim().is_empty(), "pill renders");

    let _ = std::fs::remove_dir_all(&dir);
}

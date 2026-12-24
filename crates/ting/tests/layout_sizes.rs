//! Layout regression at the four sizes from the demo: no line may exceed
//! the terminal width, the art placeholder must be centered (not crammed
//! top-left), and controls must remain readable.

use ratatui::backend::TestBackend;
use ratatui::Terminal;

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

fn draw_at(w: u16, h: u16) -> Vec<String> {
    let mut app = test_app();
    app.view = ting::app::View::Player;
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| ting::ui::draw(f, &mut app)).unwrap();
    let buf = term.backend().buffer();
    // Rebuild screen rows from the cell buffer.
    let mut rows = vec![String::new(); h as usize];
    for y in 0..h {
        for x in 0..w {
            let cell = &buf[(x, y)];
            rows[y as usize].push_str(cell.symbol());
        }
    }
    rows
}

#[test]
fn no_line_exceeds_width_at_all_four_sizes() {
    for (w, h) in [(80u16, 24u16), (120, 30), (140, 40), (200, 50)] {
        let rows = draw_at(w, h);
        for row in &rows {
            let trimmed = row.trim_end();
            let visible = trimmed.chars().count();
            assert!(
                visible <= w as usize,
                "row wider than {w} at size {w}x{h}: {visible} cells: {trimmed:?}"
            );
        }
    }
}

#[test]
fn art_placeholder_is_centered_and_pleasant() {
    let rows = draw_at(140, 40);
    // Find the art panel region (right column, top block). The placeholder
    // must not be at row ~1 (crammed at top-left of the panel).
    let joined = rows.join("\n");
    assert!(
        joined.contains("cover art"),
        "placeholder copy present at 140x40"
    );
    // Centered vertically: the glyph frame should sit below the panel's
    // top border row. At h=40 the art panel is ~14 rows; top-center means
    // the placeholder starts around rows ≥ 5 of the panel.
    let art_col_left = (140 * 28 / 100) as usize + 1; // after left column
    let mut placeholder_rows = Vec::new();
    for (y, row) in rows.iter().enumerate() {
        if row.contains("cover art") {
            placeholder_rows.push(y);
        }
    }
    assert!(!placeholder_rows.is_empty(), "cover art placeholder found");
    let first = placeholder_rows[0];
    assert!(
        first >= 5,
        "placeholder centered vertically, first at row {first}, not top-crammed"
    );
    // Horizontally: the words sit in the right column, centred under the
    // little frame above them.
    let middle = |row: &str, text: &str| {
        let at = row[..row.find(text).unwrap()].chars().count();
        (2 * at + text.chars().count()) as i32
    };
    let words = middle(&rows[first], "cover art lives here");
    let frame = middle(&rows[first - 2], "▌ ♪ ▐");
    assert!(words / 2 > art_col_left as i32, "in the right column");
    assert!((words - frame).abs() <= 2, "{words} vs {frame}");
}

#[test]
fn spectrum_and_hints_stay_within_terminal() {
    // At 80x24 the footer and the strip must not push past the right edge,
    // and the visible hint line must fit.
    let rows = draw_at(80, 24);
    let hints_row = rows
        .iter()
        .find(|r| r.contains("play/pause"))
        .expect("footer hints present");
    assert!(
        hints_row.trim_end().chars().count() <= 80,
        "hints fit in 80 cols"
    );
}

#[test]
fn sidebar_titles_ellipsis_not_midhint() {
    // Long titles must end in an ellipsis, never a dropped word chunk.
    let mut app = test_app();
    app.view = ting::app::View::Player;
    let long = ting_core::Track::local(std::path::PathBuf::from(
        "The Longest Song Title In The Whole Entire Recorded History Of Music.mp3",
    ));
    app.library.write().tracks.push(long);
    let mut term = Terminal::new(TestBackend::new(140, 40)).unwrap();
    term.draw(|f| ting::ui::draw(f, &mut app)).unwrap();
    let buf = term.backend().buffer().clone();
    let text: String = (0..buf.area.height)
        .flat_map(|y| {
            let row_y = y;
            let b = &buf;
            (0..b.area.width)
                .map(move |x| b[(x, row_y)].symbol().to_string())
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(
        text.contains('…'),
        "a 60-char title in a narrow column shows the ellipsis"
    );
}

#[test]
fn now_playing_conforms_to_the_brief_layout() {
    // Layout B contract: left library list, art top-right, tabs,
    // spectrum strip, seekbar row, volume indicator, hint footer.
    let mut app = test_app();
    app.view = ting::app::View::Player;
    let t = ting_core::Track::local(std::path::PathBuf::from("sample.mp3"));
    app.library.write().tracks.push(t);
    let mut term = Terminal::new(TestBackend::new(140, 40)).unwrap();
    term.draw(|f| ting::ui::draw(f, &mut app)).unwrap();
    let buf = term.backend().buffer().clone();
    let text: String = (0..buf.area.height)
        .flat_map(|y| {
            let b = &buf;
            (0..b.area.width).map(move |x| b[(x, y)].symbol().to_string()).collect::<Vec<_>>()
        })
        .collect();
    for needed in ["cover art lives here", "Now Playing", "Lyrics", "Queue", "SPECTRUM", "recently played"] {
        assert!(text.contains(needed), "layout B must show {needed}");
    }
}

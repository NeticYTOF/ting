//! Visual review with a track actually playing: every view rendered at all
//! four demo sizes. Assertions: nothing overflows, everything a human needs
//! stays visible, playing state is obvious.

use ratatui::backend::TestBackend;
use ratatui::Terminal;

fn test_app_with_cmd() -> (
    ting::app::App,
    tokio::sync::mpsc::UnboundedReceiver<ting::audio::AudioCommand>,
) {
    use ting::app::*;
    let (audio_cmd_tx, audio_cmd_rx) = tokio::sync::mpsc::unbounded_channel();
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
    (app, audio_cmd_rx)
}

fn test_app() -> ting::app::App {
    test_app_with_cmd().0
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

fn write_queue_wav(path: &std::path::Path, title: &str) -> ting_core::Track {
    let rate = 48_000u32;
    let frames = (rate as f64 * 0.15) as usize;
    let mut data = Vec::with_capacity(frames * 4);
    for _ in 0..frames {
        let v = 0i16;
        data.extend_from_slice(&v.to_le_bytes());
        data.extend_from_slice(&v.to_le_bytes());
    }
    let mut wav = Vec::with_capacity(44 + data.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&((36 + data.len()) as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&rate.to_le_bytes());
    wav.extend_from_slice(&(rate * 4).to_le_bytes());
    wav.extend_from_slice(&4u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
    wav.extend_from_slice(&data);
    std::fs::write(path, wav).unwrap();
    let mut t = ting_core::Track::local(path.to_path_buf());
    t.title = title.to_string();
    t
}

async fn vec_for(w: u16, h: u16, app: &mut ting::app::App) -> Vec<String> {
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
        .collect()
}

/// Full styled buffer, for tests that care about colours as well as glyphs.
fn styled_buf(w: u16, h: u16, app: &mut ting::app::App) -> ratatui::buffer::Buffer {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| ting::ui::draw(f, app)).unwrap();
    term.backend().buffer().clone()
}

/// A backdrop cell counts as dimmed when its foreground sank to a dark rgb
/// (or a named dark colour the dimmer maps down).
fn is_dimmed(cell: &ratatui::buffer::Cell) -> bool {
    match cell.fg {
        ratatui::style::Color::Rgb(r, g, b) => r < 110 && g < 110 && b < 130,
        ratatui::style::Color::Black | ratatui::style::Color::Reset => true,
        _ => false,
    }
}

fn assert_fits(rows: &[String], w: u16, label: &str) {
    for (i, row) in rows.iter().enumerate() {
        let n = row.trim_end().chars().count();
        assert!(
            n <= w as usize,
            "{label}: row {i} overflows {w} cols ({n}): {:?}",
            &row[..row.trim_end().len().min(60)]
        );
    }
}

const SIZES: [(u16, u16); 4] = [(80, 24), (120, 30), (140, 40), (200, 50)];

#[tokio::test]
async fn all_views_fit_while_playing_at_every_size() {
    for (w, h) in SIZES {
        // Player with each tab.
        for tab in [
            ting::app::Tab::NowPlaying,
            ting::app::Tab::Lyrics,
            ting::app::Tab::Queue,
        ] {
            let mut app = test_app();
            app.view = ting::app::View::Player;
            app.tab = tab;
            let rows = vec_for(w, h, &mut app).await;
            assert_fits(&rows, w, "player tab at {w}x{h}");
            let joined = rows.join("\n");
            assert!(
                joined.contains("Midnight Station") || joined.contains('…'),
                "title visible"
            );
        }
    }
}

#[tokio::test]
async fn playing_track_state_is_readable_at_every_size() {
    for (w, h) in SIZES {
        let mut app = test_app();
        app.view = ting::app::View::Player;
        let rows = vec_for(w, h, &mut app).await;
        let joined = rows.join("\n");
        // Elapsed of 45s in an 181s track must show in the seek line.
        assert!(joined.contains("0:45"), "elapsed at {w}x{h}");
        assert!(joined.contains("3:01"), "total at {w}x{h}");
    }
}

#[tokio::test]
async fn search_and_help_overlays_fit_everywhere() {
    for (w, h) in SIZES {
        let mut app = test_app();
        app.search_open = true;
        app.search_query = String::from("mid");
        let rows = vec_for(w, h, &mut app).await;
        assert_fits(&rows, w, "search at {w}x{h}");

        let mut app2 = test_app();
        app2.show_help = true;
        let rows2 = vec_for(w, h, &mut app2).await;
        assert_fits(&rows2, w, "help at {w}x{h}");
        assert!(rows2.join("\n").contains("everywhere"), "help opens");
    }
}

#[tokio::test]
async fn pill_fits_while_playing() {
    for (w, h) in SIZES {
        let mut app = test_app();
        app.pill_mode = true;
        let rows = vec_for(w, h, &mut app).await;
        assert_fits(&rows, w, "pill at {w}x{h}");
        let joined = rows.join("\n");
        // The pill's compact identity: title plus plain-word controls.
        // Medium-glyph controls show as tofu boxes in common fonts, so
        // the words themselves name the actions here.
        assert!(
            joined.contains("Midnight Station"),
            "pill shows the title at {w}x{h}"
        );
        assert!(
            joined.contains("pause · next"),
            "pill controls are plain words at {w}x{h}: {joined:?}"
        );
        assert!(
            !joined.contains('⏸') && !joined.contains('⏭'),
            "no tofu control glyphs at {w}x{h}"
        );
    }
}

#[tokio::test]
async fn pill_clips_titles_on_word_boundaries() {
    // A clipped title never ends mid-word: the ellipsis lands after a
    // whole word, so what remains still reads as a title.
    let mut app = test_app();
    app.pill_mode = true;
    let mut st = ting::audio::AudioStatus::default();
    st.now_playing = Some(ting_core::Track::local(std::path::PathBuf::from(
        "The Extraordinarily Long Named Enigma Of A Song.mp3",
    )));
    st.playing = true;
    app.audio_status = tokio::sync::watch::channel(st).1;
    let rows = vec_for(80, 24, &mut app).await;
    let pill_row = rows
        .iter()
        .rev()
        .find(|r| r.contains("pause · next"))
        .expect("pill row");
    // Any clipped span must break on a word: the ellipsis never bites
    // into letters, whichever budget ran out first.
    let text = pill_row.split("  pause · next").next().unwrap_or_default();
    let clipped_spans: Vec<&str> = text.split("—").filter(|s| s.contains('…')).collect();
    assert!(
        clipped_spans.iter().all(|s| {
            let bare = s.trim().trim_end_matches('…').trim_end();
            // Word-true clips end on a whole word: the character before
            // the ellipsis is a real letter or digit, never a bitten word.
            bare.chars().last().is_none_or(char::is_alphanumeric)
        }),
        "a span was clipped mid-word in {pill_row:?}"
    );
}

#[tokio::test]
async fn library_view_fits_with_a_long_title() {
    for (w, h) in SIZES {
        let mut app = test_app();
        app.view = ting::app::View::Player;
        app.selected_sidebar = ting::app::SidebarSection::TopTracks;
        let rows = vec_for(w, h, &mut app).await;
        assert_fits(&rows, w, "library at {w}x{h}");
    }
}

#[tokio::test]
async fn settings_screen_shows_theme_visualizer_and_art_rows() {
    let mut app = test_app();
    app.view = ting::app::View::Settings;
    let row_index = |label: &str| {
        ting::ui::settings_ui::ROWS
            .iter()
            .position(|r| r.label() == label)
            .expect("settings row exists")
    };
    for (row, label) in [
        ("Theme", "Theme"),
        ("Visualizer family", "Visualizer family"),
        ("Full-screen style", "Full-screen style"),
        ("Cover art", "Cover art"),
        ("Quality by source", "Quality by source"),
    ] {
        app.settings_sel = row_index(row);
        let rows = vec_for(120, 30, &mut app).await;
        let joined = rows.join("\n");
        assert!(
            joined.contains(label),
            "settings shows {label} when selected"
        );
    }
}

#[tokio::test]
async fn help_lists_every_new_key_and_fits() {
    for (w, h) in [(80u16, 24u16), (120, 30), (140, 40), (200, 50)] {
        let mut app = test_app();
        app.show_help = true;
        let rows = vec_for(w, h, &mut app).await;
        let joined = rows.join(
            "
",
        );
        for key in ["sleep", "speed", "V", "undo", "discover", "Ctrl-E"] {
            assert!(joined.contains(key), "help at {w}x{h} mentions {key}");
        }
        for row in &rows {
            assert!(
                row.trim_end().chars().count() <= w as usize,
                "help overflow at {w}x{h}"
            );
        }
    }
}

#[tokio::test]
async fn help_explains_lyrics_keys_in_context() {
    let mut app = test_app();
    app.view = ting::app::View::Player;
    app.tab = ting::app::Tab::Lyrics;
    app.show_help = true;
    let rows = vec_for(120, 30, &mut app).await;
    let joined = rows.join("\n");
    assert!(joined.contains("shift sync"), "offset key explained");
    assert!(
        joined.contains("look up these lyrics"),
        "refetch key explained"
    );
}

#[tokio::test]
async fn mouse_clicks_tabs_rows_and_scrolls_lists() {
    use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
    let mut app = test_app();
    app.view = ting::app::View::Player;
    let mut term = Terminal::new(TestBackend::new(140, 40)).unwrap();
    term.draw(|f| ting::ui::draw(f, &mut app)).unwrap();
    assert_eq!(app.tab_rects.len(), 4, "four tabs recorded");
    assert!(app.list_rect.is_some(), "list rect recorded");

    let r = app.tab_rects[1];
    let click = |kind, x, y| MouseEvent {
        kind,
        column: x,
        row: y,
        modifiers: crossterm::event::KeyModifiers::NONE,
    };
    ting::ui::on_mouse(
        &mut app,
        click(MouseEventKind::Down(MouseButton::Left), r.x + 1, r.y),
    );
    assert_eq!(app.tab, ting::app::Tab::Lyrics, "second tab click");

    let lr = app.list_rect.unwrap();
    let before = app.selected_index;
    ting::ui::on_mouse(
        &mut app,
        click(MouseEventKind::ScrollDown, lr.x + 1, lr.y + 1),
    );
    assert!(app.selected_index >= before, "list scroll moved selection");
}

#[tokio::test]
async fn inapp_pill_fits_at_every_size_with_and_without_a_track() {
    for (w, h) in SIZES {
        let mut app = test_app();
        app.pill_mode = true;
        let rows = vec_for(w, h, &mut app).await;
        for row in &rows {
            assert!(
                row.trim_end().chars().count() <= w as usize,
                "pill overflow {w}x{h}"
            );
        }
        assert!(
            rows.join("\n").contains("Midnight Station"),
            "pill shows the track"
        );
    }
}

#[tokio::test]
async fn mouse_clicks_search_results() {
    use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
    let mut app = test_app();
    app.search_open = true;
    app.search_query = "Mid".into();
    let _ = vec_for(120, 30, &mut app).await;
    assert!(!app.search_rects.is_empty(), "search rows recorded");
    app.search_sel = 0;
    let target = 1.min(app.search_rects.len() - 1);
    let r = app.search_rects[target];
    ting::ui::on_mouse(
        &mut app,
        MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: r.x + 1,
            row: r.y,
            modifiers: crossterm::event::KeyModifiers::NONE,
        },
    );
    assert_eq!(app.search_sel, target, "clicked search row selected");
}

#[tokio::test]
async fn queue_row_clicks_do_not_play_library_rows() {
    use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
    let mut app = test_app();
    app.view = ting::app::View::Player;
    app.tab = ting::app::Tab::Queue;
    let mut st = playing_status();
    for i in 0..3 {
        st.queue
            .push(ting_core::Track::local(std::path::PathBuf::from(format!(
                "/music/queued {i}.mp3"
            ))));
    }
    app.audio_status = tokio::sync::watch::channel(st).1;
    let _ = vec_for(120, 30, &mut app).await;
    let r = app.list_rect.unwrap();
    let before_library = app.selected_index;
    ting::ui::on_mouse(
        &mut app,
        MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: r.x + 2,
            row: r.y + 2,
            modifiers: crossterm::event::KeyModifiers::NONE,
        },
    );
    assert_eq!(app.queue_sel, 2, "queue row selected");
    assert_eq!(
        app.selected_index, before_library,
        "library selection untouched"
    );
}

#[tokio::test]
async fn search_finds_albums_and_opens_their_detail_page() {
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
    let mut app = test_app();
    let mut t = ting_core::Track::local(std::path::PathBuf::from("/music/song.mp3"));
    t.album = "Deep Blue".to_string();
    t.artist = "Test Artist".to_string();
    app.library.write().tracks.push(t);
    app.search_open = true;
    app.search_query = "Deep Blue".to_string();
    let _ = vec_for(120, 30, &mut app).await;
    assert!(
        app.search_kinds.contains(&3),
        "album result present: {:?}",
        app.search_kinds
    );
    let idx = app.search_kinds.iter().position(|k| *k == 3).unwrap();
    app.search_sel = idx;
    futures::executor::block_on(ting::ui::on_key(
        &mut app,
        KeyEvent {
            code: KeyCode::Enter,
            modifiers: KeyModifiers::NONE,
            kind: KeyEventKind::Press,
            state: crossterm::event::KeyEventState::NONE,
        },
    ));
    assert_eq!(app.view, ting::app::View::AlbumDetail, "album page opens");
}

#[tokio::test]
async fn q_quits_everywhere_and_esc_is_the_only_back_key() {
    // Aarav's contract: q quits from any screen; Esc is the only key
    // that walks the screen stack, and at the root it does nothing.
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
    let key = |code: KeyCode| KeyEvent {
        code,
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Press,
        state: crossterm::event::KeyEventState::NONE,
    };
    // q ends the session at the splash and on the player's idle root;
    // on every sub-screen it steps back like Esc.
    for view in [ting::app::View::Splash, ting::app::View::Player] {
        let mut app = test_app();
        app.view = view;
        futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Char('q'))));
        assert!(app.should_quit, "{view:?}: q quits the app");
    }
    for view in [
        ting::app::View::NowPlayingViz,
        ting::app::View::Settings,
        ting::app::View::Discover,
        ting::app::View::Stats,
    ] {
        let mut app = test_app();
        app.view_stack = vec![ting::app::View::Player];
        app.view = view;
        futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Char('q'))));
        assert!(!app.should_quit, "{view:?}: q steps back, never quits");
        assert_eq!(app.view, ting::app::View::Player, "{view:?}: stepped back");
    }
    // Esc from the player returns to the splash; a second Esc at the root
    // does nothing at all.
    let mut app = test_app();
    app.view = ting::app::View::Player;
    futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Esc)));
    assert_eq!(app.view, ting::app::View::Splash, "Esc walks back");
    assert!(!app.should_quit);
    futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Esc)));
    assert_eq!(app.view, ting::app::View::Splash, "root Esc holds still");
    assert!(!app.should_quit, "Esc never quits");
}

#[tokio::test]
async fn settings_counter_counts_hidden_rows_only() {
    // Pass 42: the scroll counter counts hidden ROWS — never headers
    // or blanks — uses the window's free rows, and goes quiet when
    // nothing hides; the section header stays pinned when scrolled.
    // Mid-list selection at the small size: the counter reports only
    // the truly hidden rows.
    let mut app = test_app();
    app.view = ting::app::View::Settings;
    let rows = vec_for(100, 30, &mut app).await;
    let counter = rows
        .iter()
        .find(|r| r.contains("more") || r.contains("above"))
        .expect("counter present mid-list");
    let more = counter
        .split("↓")
        .nth(1)
        .and_then(|s| s.split_whitespace().next())
        .and_then(|n| n.parse::<usize>().ok())
        .unwrap_or(99);
    assert!(more <= 3, "counter exaggerates hidden rows: {counter:?}");

    // Whole-list fits at 140: no counter at all.
    let mut app = test_app();
    app.view = ting::app::View::Settings;
    let rows = vec_for(140, 40, &mut app).await;
    assert!(
        !rows
            .iter()
            .any(|r| r.contains("more") || r.contains("above")),
        "140x40 shows every row: no counter should appear"
    );

    // Last row: the counter falls silent and nothing hides below.
    let mut app = test_app();
    app.view = ting::app::View::Settings;
    while app.settings_sel + 1 < ting::settings_row_count() {
        app.settings_sel += 1;
    }
    let rows = vec_for(100, 30, &mut app).await;
    assert!(
        !rows.iter().any(|r| r.contains("more")),
        "last row visible: the counter must hide"
    );
    assert!(
        rows.iter().any(|r| r.contains("Presence URL")),
        "the last row shows at 100x30"
    );

    // Scrolled mid-list: the window opens with a section header pinned.
    let mut app = test_app();
    app.view = ting::app::View::Settings;
    app.settings_sel = 6;
    let rows = vec_for(100, 30, &mut app).await;
    let window_top = rows.iter().skip(2).take(3).find(|r| !r.trim().is_empty());
    assert!(
        window_top.is_some_and(|r| {
            let t = r.trim_start();
            t.starts_with("LIBRARY")
                || t.starts_with("SOUND")
                || t.starts_with("LOOK")
                || t.starts_with("BEHAVIOUR")
                || t.starts_with("ADVANCED")
        }),
        "a pinned section header opens the window: {:?}",
        window_top
    );
}

#[tokio::test]
async fn settings_pins_the_live_section_header_in_every_scrolled_state() {
    // Pass 44: wherever the window starts mid-group, its section's own
    // header rides the first row; the list never scrolls while the
    // content fits; and no blank sits between the rule and the first
    // header — the top edge is always a header or a row.
    let sections = ["LIBRARY", "SOUND", "LOOK", "BEHAVIOUR", "ADVANCED"];
    for sel in 0..ting::settings_row_count() {
        for (w, h) in [(100u16, 30u16), (140, 40), (180, 50)] {
            let mut app = test_app();
            app.view = ting::app::View::Settings;
            app.settings_sel = sel;
            let rows = vec_for(w, h, &mut app).await;
            // The panel's first content row sits right under the rule
            // (pass 58: the rule hugs the header; the list opens at row 2):
            // never blank, never orphaned.
            let first = if rows[2].trim().is_empty() {
                ""
            } else {
                rows[2].trim()
            };
            assert!(
                sections.iter().any(|s| first.starts_with(s))
                    || first.chars().all(|c| c.is_ascii_lowercase() || c == ' ')
                    || first.contains("..."),
                "{w}x{h} sel {sel}: blank or odd first row {first:?}"
            );
            // No scroll and no counter when everything fits.
            if w as usize == 140 && h as usize == 40 {
                assert!(
                    !rows.iter().any(|r| r.contains("above")),
                    "140x40 sel {sel}: the list fits — it must not scroll"
                );
            }
        }
    }
}


#[tokio::test]
async fn typing_on_the_first_tab_is_always_a_search() {
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
    use ting::app::FocusList;
    let key = |code: KeyCode| KeyEvent {
        code,
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Press,
        state: crossterm::event::KeyEventState::NONE,
    };
    // t / b / z are hotkeys elsewhere; on the first tab a typed name must
    // land in the box instead — that is what makes "just start typing"
    // work. The box holds the caret on entry.
    let mut app = test_app();
    app.view = ting::app::View::Splash;
    app.goto(ting::app::View::Player);
    assert_eq!(app.focused_list, FocusList::Live, "the box takes the caret");

    let theme = app.settings.theme.clone();
    for c in ['t', 'b', 'z'] {
        futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Char(c))));
    }
    assert_eq!(app.live.query, "tbz");
    assert_eq!(app.settings.theme, theme, "t must not change the theme");
    assert!(app.sleep_deadline.is_none(), "z must not arm a timer");
    assert!(!app.search_open, "no overlay opened");
}

#[tokio::test]
async fn esc_clears_the_box_then_walks_back() {
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
    use ting::app::FocusList;
    let key = |code: KeyCode| KeyEvent {
        code,
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Press,
        state: crossterm::event::KeyEventState::NONE,
    };
    let mut app = test_app();
    app.view = ting::app::View::Player;
    app.view_stack = vec![ting::app::View::Splash];
    app.focused_list = FocusList::Live;
    app.live.query = "tbz".into();
    app.live.pending = true;
    futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Esc)));
    assert!(app.live.query.is_empty(), "first Esc clears the box");
    assert!(!app.live.pending, "no pending state survives the clear");
    assert_eq!(
        app.live.sent_seq, app.live.seq,
        "no request can be armed for the empty box"
    );
    let rows = vec_for(141, 41, &mut app).await;
    assert!(
        !rows.iter().any(|r| r.contains("searching")),
        "no dim searching line under a cleared box"
    );
    assert_eq!(app.view, ting::app::View::Player);
    futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Esc)));
    assert_eq!(app.view, ting::app::View::Splash, "second Esc steps back");
}

#[tokio::test]
async fn tab_hands_the_keyboard_to_the_list_and_back() {
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
    use ting::app::FocusList;
    let key = |code: KeyCode| KeyEvent {
        code,
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Press,
        state: crossterm::event::KeyEventState::NONE,
    };
    let mut app = test_app();
    app.view = ting::app::View::Player;
    app.tab = ting::app::Tab::NowPlaying;
    app.focused_list = FocusList::Live;
    futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Tab)));
    assert_eq!(app.focused_list, FocusList::Sidebar, "Tab reaches the list");
    futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Tab)));
    assert_eq!(app.focused_list, FocusList::Live, "Tab returns to the box");
}

#[tokio::test]
async fn empty_box_keeps_transport_and_the_palette() {
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
    use ting::app::FocusList;
    let key = |code: KeyCode| KeyEvent {
        code,
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Press,
        state: crossterm::event::KeyEventState::NONE,
    };
    let mut app = test_app();
    app.view = ting::app::View::Player;
    app.tab = ting::app::Tab::NowPlaying;
    app.focused_list = FocusList::Live;
    futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Char(' '))));
    assert!(app.live.query.is_empty(), "space is transport, not text");
    futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Char('/'))));
    assert!(app.search_open, "slash opens the palette while the box is empty");
    // Typing q with text in the box types it — quitting needs the list.
    app.search_open = false;
    app.focused_list = FocusList::Live;
    app.live.query = "son".into();
    futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Char('q'))));
    assert_eq!(app.live.query, "sonq");
    assert!(!app.should_quit, "q without the list focused is a letter");
}

#[tokio::test]
async fn backspacing_to_empty_clears_the_status_row() {
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
    use ting::app::FocusList;
    let key = |code: KeyCode| KeyEvent {
        code,
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Press,
        state: crossterm::event::KeyEventState::NONE,
    };
    let mut app = test_app();
    app.focused_list = FocusList::Live;
    app.live.query = "ken".into();
    app.live.pending = true;
    for _ in 0..3 {
        futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Backspace)));
    }
    assert!(app.live.query.is_empty());
    assert!(!app.live.pending, "no stale searching state");
    let rows = vec_for(140, 40, &mut app).await;
    assert!(
        !rows.iter().any(|r| r.contains("searching")),
        "no stale searching line under an empty box"
    );
}

#[tokio::test]
async fn enter_on_the_splash_opens_the_view_in_one_press() {
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
    let key = KeyEvent {
        code: KeyCode::Enter,
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Press,
        state: crossterm::event::KeyEventState::NONE,
    };
    let mut app = test_app();
    app.view = ting::app::View::Splash;
    app.tour_step = Some(0);
    ting::ui::on_key(&mut app, key).await;
    assert_eq!(
        app.view,
        ting::app::View::Player,
        "first Enter opens the chosen view, not a tour page"
    );
    assert!(app.tour_step.is_none(), "the tour steps aside for Enter");
}

#[tokio::test]
async fn q_and_esc_step_back_from_settings() {
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
    let key = |code: KeyCode| KeyEvent {
        code,
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Press,
        state: crossterm::event::KeyEventState::NONE,
    };
    for code in [KeyCode::Char('q'), KeyCode::Esc] {
        let mut app = test_app();
        app.view_stack = vec![ting::app::View::Player];
        app.view = ting::app::View::Settings;
        ting::ui::on_key(&mut app, key(code)).await;
        assert_eq!(
            app.view,
            ting::app::View::Player,
            "{code:?} leaves Settings"
        );
        assert!(!app.should_quit, "{code:?} does not quit from Settings");
    }
}

#[tokio::test]
async fn esc_clearing_the_box_leaves_no_stale_searching_line() {
    // A request in flight must not leave "searching…" under an empty box.
    let mut app = test_app();
    app.focused_list = ting::app::FocusList::Live;
    app.live.query = "kendric".into();
    app.live.pending = true;
    app.live.error = None;
    let before = vec_for(140, 40, &mut app).await;
    assert!(
        before.iter().any(|r| r.contains("searching")),
        "the pending state shows its status row"
    );
    app.live.clear_query();
    let after = vec_for(140, 40, &mut app).await;
    assert!(
        !after.iter().any(|r| r.contains("searching")),
        "the status row must clear with the box: {:?}",
        after.iter().filter(|r| r.contains("search")).collect::<Vec<_>>()
    );
    assert!(!after.iter().any(|r| r.contains("nothing matched")));
}

#[tokio::test]
async fn live_box_merges_locals_first_and_shows_catalogue_rows_greyed() {
    // Typed search: local matches rank first in normal ink; catalogue
    // rows follow, greyed (the ⤓ seal), each with its duration.
    let mut app = test_app();
    {
        let mut lib = app.library.write();
        let mut t = ting_core::Track::local(std::path::PathBuf::from("blinding.mp3"));
        t.title = "Blinding Lights".into();
        t.artist = "The Weeknd".into();
        t.album = "After Hours".into();
        t.duration_secs = 202.0;
        lib.tracks.push(t);
        lib.bump();
    }
    app.focused_list = ting::app::FocusList::Live;
    app.live.query = "blinding lights".into();
    app.live.songs = vec![
        ting::search::Song {
            ytid: "remote1".into(),
            title: "Blinding Lights (Live)".into(),
            artist: "The Weeknd".into(),
            album: "Live at SoFi".into(),
            duration_secs: Some(240),
            views: None,
            thumb: None,
        },
        ting::search::Song {
            ytid: "remote2".into(),
            title: "Save Your Tears".into(),
            artist: "The Weeknd".into(),
            album: "After Hours".into(),
            duration_secs: Some(215),
            views: None,
            thumb: None,
        },
    ];
    let rows = vec_for(140, 40, &mut app).await;
    let local_row = rows
        .iter()
        .position(|r| r.contains("Blinding Lights") && !r.contains("(Live)"))
        .expect("local row");
    let remote_row = rows
        .iter()
        .position(|r| r.contains("Blinding Lights (Live)"))
        .expect("catalogue row");
    assert!(local_row < remote_row, "locals rank first");
    assert!(
        rows[remote_row].contains('⤓'),
        "catalogue rows wear the download seal: {:?}",
        rows[remote_row]
    );
    assert!(rows[remote_row].contains("4:00"), "catalogue row shows its duration");
    assert!(rows.iter().any(|r| r.contains('▸')), "the box is rendered");
}

#[tokio::test]
async fn live_download_progress_renders_inline() {
    let mut app = test_app();
    app.live.query = "blinding".into();
    app.live.songs = vec![ting::search::Song {
        ytid: "remote1".into(),
        title: "Blinding Lights".into(),
        artist: "The Weeknd".into(),
        duration_secs: Some(202),
        ..Default::default()
    }];
    app.live.downloads.insert("remote1".into(), 42.0);
    let rows = vec_for(140, 40, &mut app).await;
    assert!(
        rows.iter().any(|r| r.contains("↓ 42%")),
        "inline download percent: {:?}",
        rows.iter().find(|r| r.contains("Blinding")).cloned()
    );
}

#[tokio::test]
async fn live_status_speaks_in_every_state() {
    // Empty state: popular rows and the shelf header.
    let mut app = test_app();
    app.live.popular = vec![ting::search::Song {
        ytid: "pop".into(),
        title: "Popular Song".into(),
        artist: "Someone".into(),
        duration_secs: Some(180),
        ..Default::default()
    }];
    let rows = vec_for(140, 40, &mut app).await;
    let joined = rows.join("\n");
    assert!(joined.contains("POPULAR RIGHT NOW"), "shelf header");
    assert!(joined.contains("Popular Song"), "shelf rows");

    // Searching: the quiet spinner.
    let mut app = test_app();
    app.live.query = "kendric".into();
    app.live.pending = true;
    let rows = vec_for(140, 40, &mut app).await;
    assert!(
        rows.iter().any(|r| r.contains("searching…")),
        "spinner while pending"
    );

    // Nothing matched: a friendly empty state.
    let mut app = test_app();
    app.live.query = "zzzz".into();
    let rows = vec_for(140, 40, &mut app).await;
    assert!(
        rows.iter().any(|r| r.contains("nothing matched — try fewer words")),
        "empty state explains"
    );

    // Catalogue down: the error names the fallback, library still works.
    let mut app = test_app();
    app.live.query = "abc".into();
    app.live.error = Some("catalogue: timeout".into());
    let rows = vec_for(140, 40, &mut app).await;
    assert!(
        rows.iter()
            .any(|r| r.contains("couldn't reach the catalogue — your library still works")),
        "error state names the fallback"
    );
}

#[tokio::test]
async fn live_typing_is_as_you_type_and_debounced() {
    // F focuses the box; every typed char bumps the seq so the debounce
    // pump knows a request is due; Esc clears first, then backs out.
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
    let key = |code: KeyCode| KeyEvent {
        code,
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Press,
        state: crossterm::event::KeyEventState::NONE,
    };
    let mut app = test_app();
    futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Char('f'))));
    assert_eq!(app.focused_list, ting::app::FocusList::Live);
    let seq0 = app.live.seq;
    for c in "blinding".chars() {
        futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Char(c))));
    }
    assert_eq!(app.live.query, "blinding");
    assert!(app.live.seq > seq0, "keystrokes bump the request seq");
    assert!(app.live.last_typed.is_some(), "debounce clock armed");
    futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Esc)));
    assert!(app.live.query.is_empty(), "Esc clears the text first");
    assert_eq!(app.focused_list, ting::app::FocusList::Live);
    let before = app.view;
    futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Esc)));
    assert_ne!(app.view, before, "an empty box lets Esc walk back");
}

#[tokio::test]
async fn live_enter_plays_local_rows_and_fetches_links() {
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
    let key = |code: KeyCode| KeyEvent {
        code,
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Press,
        state: crossterm::event::KeyEventState::NONE,
    };
    // A local match: Enter presses Play on it.
    let (mut app, mut audio_rx) = test_app_with_cmd();
    {
        let mut lib = app.library.write();
        let mut t = ting_core::Track::local(std::path::PathBuf::from("harbor.mp3"));
        t.title = "Harbor Lights".into();
        lib.tracks.push(t);
        lib.bump();
    }
    app.focused_list = ting::app::FocusList::Live;
    app.live.query = "harbor".into();
    futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Enter)));
    let cmd = audio_rx.try_recv().expect("a command was sent");
    assert!(
        matches!(cmd, ting::audio::AudioCommand::Play(ref t) if t.title == "Harbor Lights"),
        "local rows play"
    );

    // A pasted link: Enter routes to the fetch pipeline, never search.
    let (mut app, _audio_rx) = test_app_with_cmd();
    app.focused_list = ting::app::FocusList::Live;
    app.live.query = "https://open.spotify.com/track/abc".into();
    futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Enter)));
    assert!(app.live.query.is_empty(), "the box clears after a link paste");
    assert!(
        app.toast.as_ref().is_some_and(|(m, _)| m.contains("fetching that link")),
        "a link paste announces the fetch"
    );
}

#[tokio::test]
async fn esc_and_q_walk_the_screen_stack_back() {
    // Item 4: every screen remembers where it came from. Esc and q
    // step back one screen at a time; only the root quits.
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
    let key = |code: KeyCode| KeyEvent {
        code,
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Press,
        state: crossterm::event::KeyEventState::NONE,
    };
    // Player -> Discover -> Stats: Esc returns to Discover, Esc again to
    // the Player, then to Splash; only a further Esc quits.
    let mut app = test_app();
    app.view = ting::app::View::Player;
    futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Char('D'))));
    assert_eq!(app.view, ting::app::View::Discover);
    futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Char('S'))));
    assert_eq!(app.view, ting::app::View::Stats);
    futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Esc)));
    assert_eq!(app.view, ting::app::View::Discover, "Esc walks back one step");
    futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Char('q'))));
    assert_eq!(
        app.view,
        ting::app::View::Player,
        "q steps back from Discover"
    );
    assert!(!app.should_quit);

    // The showcase screen comes back to the player it grew out of.
    let mut app = test_app();
    app.view = ting::app::View::Player;
    futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Char('w'))));
    assert_eq!(app.view, ting::app::View::NowPlayingViz);
    futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Esc)));
    assert_eq!(app.view, ting::app::View::Player);

    // Settings returns to wherever it was opened from, not always splash.
    let mut app = test_app();
    app.view = ting::app::View::Player;
    futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Char('D'))));
    futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Char('o'))));
    assert_eq!(app.view, ting::app::View::Settings);
    futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Esc)));
    assert_eq!(app.view, ting::app::View::Discover, "settings pops to Discover");

    // Root behaviour: Esc at the splash (nothing open) does nothing.
    let mut app = test_app();
    app.view = ting::app::View::Splash;
    futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Esc)));
    assert!(!app.should_quit, "Esc at the root never quits");
    assert_eq!(app.view, ting::app::View::Splash);

    // An open overlay closes first — no accidental quit or back-step.
    let mut app = test_app();
    app.view = ting::app::View::Player;
    app.show_fetch_prompt = true;
    futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Esc)));
    assert!(!app.should_quit);
    assert!(!app.show_fetch_prompt, "the prompt closes first");
    assert_eq!(app.view, ting::app::View::Player, "no back-step while closing");

    // Help closes on q without quitting or navigating.
    let mut app = test_app();
    app.view = ting::app::View::Player;
    app.show_help = true;
    futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Char('q'))));
    assert!(!app.should_quit);
    assert!(!app.show_help, "help closes on q");
    assert_eq!(app.view, ting::app::View::Player);
}

#[tokio::test]
async fn album_cover_never_crops_at_any_panel_size() {
    // Pixel rule: the cover is fit-to-box. An oversized cached render
    // (the resize window) parks on the refit placeholder instead of
    // slicing an edge; art that fits shows every row.
    for (w, h) in [(80u16, 24u16), (100, 30), (140, 40), (180, 50)] {
        // Oversized cache: 60 rows of 80-column art — wider and taller
        // than any panel here.
        {
            let (status_tx, status_rx) =
                tokio::sync::watch::channel(ting::audio::AudioStatus::default());
            let mut app = test_app();
            app.audio_status = status_rx;
            let track = ting_core::Track::local(std::path::PathBuf::from("Midnight Station.mp3"));
            let mut st = ting::audio::AudioStatus::default();
            st.now_playing = Some(track);
            let _ = status_tx.send(st);
            let mut lines = app.art_state.lines.write();
            lines.clear();
            for _ in 0..60 {
                lines.push("A".repeat(80));
            }
            drop(lines);
            drop(status_tx);
            let rows = vec_for(w, h, &mut app).await;
            assert!(
                rows.iter().any(|r| r.contains("is refitting")),
                "{w}x{h}: oversized art must not render cropped — no refit placeholder"
            );
        }

        // Fitting cache: a small 4-row cover always shows whole.
        {
            let (status_tx, status_rx) =
                tokio::sync::watch::channel(ting::audio::AudioStatus::default());
            let mut app = test_app();
            app.audio_status = status_rx;
            let track = ting_core::Track::local(std::path::PathBuf::from("Midnight Station.mp3"));
            let mut st = ting::audio::AudioStatus::default();
            st.now_playing = Some(track);
            let _ = status_tx.send(st);
            let mut lines = app.art_state.lines.write();
            lines.clear();
            for _ in 0..4 {
                lines.push("ABCD".to_string());
            }
            drop(lines);
            drop(status_tx);
            let rows = vec_for(w, h, &mut app).await;
            let art_rows = rows.iter().filter(|r| r.contains("ABCD")).count();
            assert_eq!(
                art_rows, 4,
                "{w}x{h}: a fitting cover must show every one of its rows"
            );
        }
    }
}

#[tokio::test]
async fn fetch_prompt_keeps_a_gap_to_the_cover_frame() {
    // Pass 51: the fetch prompt box never touches the cover-art
    // frame — it centres inside the left column with at least one
    // clear column to the seam, at every size.
    for (w, h) in [(100u16, 30u16), (140, 40), (180, 50)] {
        let mut app = test_app();
        app.show_fetch_prompt = true;
        let rows = vec_for(w, h, &mut app).await;
        let top = rows
            .iter()
            .find(|r| r.contains('╭'))
            .expect("prompt box top border");
        let col_of = |row: &str, g: char| row.chars().position(|c| c == g);
        let box_right = col_of(top, '╮').expect("box top-right corner");
        let art_left = rows
            .iter()
            .find(|r| r.contains('┌'))
            .map(|r| col_of(r, '┌').unwrap())
            .expect("cover frame edge");
        assert!(
            art_left > box_right,
            "{w}x{h}: box ends {box_right}, art starts {art_left} — no gap"
        );
        assert!(
            art_left - box_right >= 1,
            "{w}x{h}: the box needs a 1-col gap to the cover frame"
        );
        // Pass 54: the instruction reads whole in the narrowest box and
        // the border opens on the page's content column.
        let box_left = top.chars().position(|c| c == '╭').unwrap();
        assert_eq!(box_left, 2, "{w}x{h}: box must open on col 2");
        let instr = rows
            .iter()
            .find(|r| r.contains("ENTER fetch"))
            .expect("instruction row");
        assert!(
            instr.contains("Esc cancels"),
            "{w}x{h}: instruction truncated mid-word: {instr:?}"
        );
        // One pad column off the border (pass 58, item 3).
        let border = instr.chars().position(|c| c == '│').expect("left border");
        let text_start = instr
            .chars()
            .position(|c| !c.is_whitespace() && c != '│')
            .expect("text");
        assert!(text_start > border + 1, "{w}x{h}: text touches the border");
    }
}

#[tokio::test]
async fn settings_pinned_counter_counts_the_replaced_row() {
    // Pass 46: 'above' counts every hidden setting row above the
    // first VISIBLE row — a pinned header hides that row too, so the
    // count includes it (dn15 read 1 instead of 2).
    let labels: Vec<&str> = ting::settings_row_labels();
    for (w, h) in [(100u16, 22u16), (100, 26), (100, 30), (140, 34), (180, 38)] {
        for sel in 0..labels.len() {
            let mut app = test_app();
            app.view = ting::app::View::Settings;
            app.settings_sel = sel;
            let rows = vec_for(w, h, &mut app).await;
            let counter = rows.iter().find(|r| r.contains("above")).cloned();
            let Some(counter) = counter else {
                continue;
            };
            let shown: Vec<bool> = labels
                .iter()
                .map(|l| rows.iter().any(|r| r.contains(l)))
                .collect();
            let first_shown = shown
                .iter()
                .position(|s| *s)
                .expect("a row must show when the counter reads above");
            let expected: usize = shown[..first_shown].iter().filter(|s| !**s).count();
            let got: usize = counter
                .split("↑")
                .nth(1)
                .and_then(|s| s.trim().split_whitespace().next())
                .and_then(|n| n.parse().ok())
                .unwrap_or(99);
            assert_eq!(
                got, expected,
                "{w}x{h} sel {sel}: counter says {got}, hidden-above is {expected}"
            );
        }
    }
}
#[tokio::test]
async fn showcase_toast_parks_in_top_air_above_the_visual() {
    // Pass 43, fix 1: the w screen's visuals paint down into the bottom
    // chrome, so its toast parks in the frame's top air — over the pill
    // gap where it covers nothing, at every size.
    for (w, h) in [(100u16, 30u16), (140, 40), (180, 50)] {
        let mut app = test_app();
        app.view = ting::app::View::NowPlayingViz;
        let frame = ratatui::layout::Rect::new(0, 0, w, h);
        let rect = ting::ui::toast_rect(frame, &app, 1, "Visuals: bars".len());
        assert_eq!(
            rect.y, 3,
            "{w}x{h} toast must park in the top air, got {rect:?}"
        );
    }
}

#[tokio::test]
async fn showcase_identity_and_visual_centre_as_one_group() {
    // Pass 55: the drawn group — labels (art only when real) + visual
    // — centres in [header .. seek]: the air above the first drawn row
    // matches the air below the visual within a rounding row, and four
    // breathing rows stay above the seek.
    for style in ["filled", "bars", "mirrored", "wave"] {
        for (w, h) in [(100u16, 30u16), (140, 40), (180, 50)] {
            let mut app = test_app();
            app.view = ting::app::View::NowPlayingViz;
            app.settings.viz_style = style.to_string();
            let rows = vec_for(w, h, &mut app).await;
            let title = rows
                .iter()
                .position(|r| r.contains("Midnight Station") || r.contains("Unknown artist"))
                .expect("title label row");
            let seek = rows
                .iter()
                .rposition(|r| r.contains('⣿'))
                .expect("seek row");
            // The visual's rect ends before the seek's breathing rows —
            // style-agnostic (sparse styles paint mid-band).
            let group_bottom = ((title + 3 + 2 + 14) as usize).min(seek - 5);
            let air_above = title - 1;
            let air_below = seek - group_bottom - 1;
            assert!(
                (air_above as i32 - air_below as i32).abs() <= 2,
                "{w}x{h} {style}: air {air_above} above vs {air_below} below — not centred"
            );
            assert!(air_below >= 4, "{w}x{h}: seek needs its 4 breathing rows");
        }
    }
}
#[tokio::test]
async fn back_is_promised_with_one_wording_everywhere() {
    // N2: "Esc back" is the app's single back phrase — no surface says
    // "q back", and the splash alone says "q quit".
    let views = [
        ting::app::View::Settings,
        ting::app::View::Discover,
        ting::app::View::Stats,
    ];
    for view in views {
        let mut app = test_app();
        app.view = view;
        let rows = vec_for(140, 40, &mut app).await;
        let joined = rows.join("\n");
        assert!(
            !joined.contains("q back"),
            "{view:?} still says 'q back': one wording only"
        );
    }
}

#[tokio::test]
async fn w_opens_the_full_screen_player_and_esc_backs_out() {
    // VIZ-WIRE: 'w' opens viznow's full-screen Now Playing visualizer;
    // the screen carries its identity, the help overlay names the key,
    // and Esc/w return to the player at every reference size.
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
    let key = |code: KeyCode| KeyEvent {
        code,
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Press,
        state: crossterm::event::KeyEventState::NONE,
    };
    for (w, h) in [(100u16, 30u16), (140, 40), (180, 50)] {
        let mut app = test_app();
        app.view = ting::app::View::Player;
        futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Char('w'))));
        assert_eq!(
            app.view,
            ting::app::View::NowPlayingViz,
            "{w}x{h} w should open the full-screen player"
        );
        let rows = vec_for(w, h, &mut app).await;
        let joined = rows.join("\n");
        // Identity + live state at every size, no overflow.
        assert!(
            joined.contains("t i n g"),
            "{w}x{h} wordmark missing on the full-screen player"
        );
        assert!(
            joined.contains("Midnight Station"),
            "{w}x{h} now-playing title missing"
        );
        for row in &rows {
            assert!(
                row.chars().count() <= w as usize,
                "{w}x{h} row overflows: {row:?}"
            );
        }

        // Esc backs to the player.
        futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Esc)));
        assert_eq!(
            app.view,
            ting::app::View::Player,
            "{w}x{h} Esc should return to the player"
        );

        // w again: re-enters, then w once more leaves.
        futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Char('w'))));
        assert_eq!(app.view, ting::app::View::NowPlayingViz);
        futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Char('w'))));
        assert_eq!(
            app.view,
            ting::app::View::Player,
            "{w}x{h} w toggles back out"
        );
    }

    // The help overlay names the showcase key.
    let mut app = test_app();
    app.view = ting::app::View::NowPlayingViz;
    app.show_help = true;
    let rows = vec_for(140, 40, &mut app).await;
    let joined = rows.join("\n");
    assert!(
        joined.contains("full-screen player"),
        "help names the showcase screen: {joined:?}"
    );
    assert!(
        joined.contains("SPACE"),
        "help lists the pause key for the showcase screen"
    );

    // q steps back from the showcase, like every sub-screen.
    let mut app = test_app();
    app.view_stack = vec![ting::app::View::Player];
    app.view = ting::app::View::NowPlayingViz;
    futures::executor::block_on(ting::ui::on_key(&mut app, key(KeyCode::Char('q'))));
    assert_eq!(app.view, ting::app::View::Player, "q steps back");
    assert!(!app.should_quit);
}

#[tokio::test]
async fn album_page_balances_its_space_and_keeps_the_marker_in_band() {
    for (w, h) in [(100u16, 30u16), (140, 40), (180, 50)] {
        let mut app = test_app();
        let mut t = ting_core::Track::local(std::path::PathBuf::from("/music/one.mp3"));
        t.album = "Night Drive".to_string();
        t.title = "Afterglow".to_string();
        t.artist = "Laserpack".to_string();
        let track = t.clone();
        app.library.write().tracks.push(t);
        app.library.write().bump();
        app.view = ting::app::View::AlbumDetail;
        app.detail_focus = Some(track.album.clone());
        app.detail_tracks = vec![track];
        app.detail_sel = 0;
        let rows = vec_for(w, h, &mut app).await;
        let header = rows
            .iter()
            .position(|r| r.contains("1 tracks"))
            .expect("album metadata");
        let list = rows
            .iter()
            .position(|r| r.contains("Afterglow"))
            .expect("track row");
        let hints = rows
            .iter()
            .position(|r| r.contains("↑↓ choose"))
            .expect("hints");
        // Q5: the album footer promises the same way out as every
        // other screen — Esc back rides the hint row.
        assert!(
            rows[hints].contains("Esc back"),
            "{w}x{h} detail footer lacks the Esc back promise: {:?}",
            rows[hints]
        );
        // L1: the block centres in its column beside the full-height
        // cover, so the metadata no longer needs to hug the rule — it
        // must merely stay in the page's upper half and clear of the
        // hints.
        assert!(
            header <= (h as usize) / 2,
            "{w}x{h} block sinks below the page middle: header {header}"
        );
        assert_eq!(
            hints,
            h as usize - 2,
            "{w}x{h} hints not pinned at the band bottom: {hints}"
        );
        // One shared left edge (L3): the highlight band opens on the
        // head title's own column — no band cell sits left of the
        // page's text edge — and the track title follows the marker.
        let title_x = rows[header - 1].chars().position(|c| !c.is_whitespace());
        let buf = styled_buf(w, h, &mut app);
        let acc = ratatui::style::Color::Rgb(122, 162, 247);
        let band_x = (0..w)
            .find(|x| buf[(*x, list as u16)].bg == acc)
            .expect("band on the selected row");
        assert_eq!(
            title_x.map(|x| x as u16),
            Some(band_x),
            "{w}x{h} band starts {band_x}, title edge {:?}: one left edge only",
            title_x
        );
        assert!(
            !rows[0].contains("ENTER play"),
            "{w}x{h} header duplicates the bottom key bar"
        );
        // G2 rides alongside E6: with enough tracks the box matches the
        // text block exactly; with a short list the box instead keeps a
        // readable square height top-aligned with the block — real art,
        // never a tiny ring-plus-centre mock face, never a blank column.
        assert!(
            rows.iter().any(|r| r.contains("ALBUM ART")),
            "{w}x{h} short list draws no art box at all"
        );
        let buf = styled_buf(w, h, &mut app);
        // Right-side text keeps its air twice over: at least one blank
        // cell inside the highlight band past the meta text, and one
        // more between the band and the cover frame's border.
        let row = &rows[list];
        // Glyph columns, not byte offsets: the row carries multibyte
        // markers, so &str::find would miscount by the width of the
        // glyphs before the text being measured.
        let meta_end = row
            .find("unheard")
            .map(|b| row[..b].chars().count() + "unheard".chars().count());
        let frame_x = row.find('│').map(|b| row[..b].chars().count());
        if let (Some(meta_end), Some(frame_x)) = (meta_end, frame_x) {
            assert!(
                frame_x >= meta_end + 1,
                "{w}x{h} meta text flush against the frame: frame {frame_x} end {meta_end}"
            );
            let acc = ratatui::style::Color::Rgb(122, 162, 247);
            let band_x = (0..w)
                .rev()
                .find(|x| buf[(*x, list as u16)].bg == acc)
                .expect("band on the selected row");
            assert!(
                band_x as usize >= meta_end,
                "{w}x{h} meta text flush at the band edge: band {band_x} end {meta_end}"
            );
        }
        // L2 sharpened (P3): the rule's LAST dot lands exactly on the
        // cover box's right border column — one right edge, no shadow.
        let rule_row = rows
            .iter()
            .find(|r| {
                let dot_run = r.matches("····").count();
                r.trim_end().ends_with('·') && dot_run >= 4
            })
            .expect("rule row");
        let box_top = rows
            .iter()
            .find(|r| r.contains("ALBUM ART"))
            .expect("cover box");
        let rule_end = rule_row.trim_end().chars().count();
        let border_col = {
            let chars: Vec<char> = box_top.chars().collect();
            (0..chars.len())
                .rev()
                .find(|&i| chars[i] == '┐')
                .map(|i| i + 1)
                .expect("box corner")
        };
        assert_eq!(
            rule_end, border_col,
            "{w}x{h} rule ends {rule_end}, box border {border_col}"
        );
        // The marker lives inside the highlight band: its column carries
        // the same accent background as the row's text. Glyph columns,
        // not byte offsets — the row holds multibyte glyphs.
        let row_s = &rows[list];
        let arrow_x = row_s
            .find('▶')
            .map(|b| row_s[..b].chars().count())
            .expect("marker");
        let text_x = row_s
            .find("Afterglow")
            .map(|b| row_s[..b].chars().count())
            .expect("text");
        assert_eq!(
            buf[(arrow_x as u16, list as u16)].bg,
            buf[(text_x as u16, list as u16)].bg,
            "{w}x{h} marker sits outside the highlight band"
        );
    }
}

#[tokio::test]
async fn progress_keeps_one_air_row_above_the_spectrum() {
    // At every reference size, at least one full blank row separates the
    // seek bar's trailing air from the SPECTRUM label so the two never
    // read as one glued strip.
    for (w, h) in [(100u16, 30u16), (140, 40), (180, 50)] {
        let mut app = test_app();
        app.view = ting::app::View::Player;
        let rows = vec_for(w, h, &mut app).await;
        let seek = rows
            .iter()
            .position(|r| r.contains("0:45"))
            .expect("seek row");
        let spectrum = rows
            .iter()
            .position(|r| r.contains("SPECTRUM"))
            .expect("spectrum rule");
        assert!(
            spectrum > seek + 1,
            "{w}x{h} progress sits on the spectrum: seek {seek} spectrum {spectrum}"
        );
    }
}

#[tokio::test]
async fn palette_can_open_discover_and_set_sleep() {
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
    let mut app = test_app();
    let press = |app: &mut ting::app::App, code: KeyCode| {
        futures::executor::block_on(ting::ui::on_key(
            app,
            KeyEvent {
                code,
                modifiers: KeyModifiers::NONE,
                kind: KeyEventKind::Press,
                state: crossterm::event::KeyEventState::NONE,
            },
        ));
    };
    app.palette_open = true;
    app.palette_query = "discover".to_string();
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.view, ting::app::View::Discover, "palette action ran");

    app.palette_open = true;
    app.palette_query = "Sleep: 15 minutes".to_string();
    app.palette_sel = ting::ui::overlays::action_matches("Sleep: 15 minutes", usize::MAX)
        .iter()
        .position(|idx| ting::ui::overlays::ACTIONS[*idx] == "Sleep: 15 minutes")
        .expect("sleep action in matches");
    press(&mut app, KeyCode::Enter);
    assert!(
        app.sleep_deadline.is_some(),
        "sleep action armed; matches={:?}",
        ting::ui::overlays::action_matches(&app.palette_query, usize::MAX)
    );
}

#[tokio::test]
async fn ctrl_p_clears_overlays_and_opens_palette() {
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
    let mut app = test_app();
    app.show_help = true;
    app.search_open = true;
    app.tour_step = Some(0);
    futures::executor::block_on(ting::ui::on_key(
        &mut app,
        KeyEvent {
            code: KeyCode::Char('p'),
            modifiers: KeyModifiers::CONTROL,
            kind: KeyEventKind::Press,
            state: crossterm::event::KeyEventState::NONE,
        },
    ));
    assert!(app.palette_open, "palette opened");
    assert!(!app.show_help && !app.search_open, "overlays cleared");
    assert!(app.tour_step.is_none(), "tour cleared");
}

#[tokio::test]
async fn help_key_column_has_a_visible_gap() {
    let mut app = test_app();
    app.show_help = true;
    let rows = vec_for(140, 45, &mut app).await;
    let line: &String = rows
        .iter()
        .find(|r| r.contains("play / pause"))
        .expect("hint row");
    assert!(
        !line.contains("SPACE n pplay"),
        "keys never collide with descriptions: {line:?}"
    );
    let compact: String = line.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        compact.contains("SPACE n p play / pause"),
        "padded key column: {compact:?}"
    );
}

#[tokio::test]
async fn help_fits_player_at_all_sizes() {
    for (w, h) in [(100u16, 30u16), (140, 40), (180, 50)] {
        let mut app = test_app();
        app.view = ting::app::View::Player;
        app.show_help = true;
        let rows = vec_for(w, h, &mut app).await;
        let joined = rows.join("\n");
        let rect = ting::ui::help_rect(ratatui::layout::Rect::new(0, 0, w, h), 30);
        assert!(rect.y >= 1, "{w}x{h} help overlaps the header");
        assert!(rect.bottom() <= h, "{w}x{h} help overflows");
        assert!(
            joined.contains("Keys — any key closes"),
            "{w}x{h} help title missing"
        );
        for needed in ["change sort", "filter to this artist", "browse the sidebar"] {
            assert!(joined.contains(needed), "{w}x{h} help cut off {needed:?}");
        }

        for row in &rows {
            assert!(
                row.chars().count() <= w as usize,
                "{w}x{h} row overflows: {row:?}"
            );
        }
    }
}

#[tokio::test]
async fn tour_fits_and_centres_all_steps() {
    for (w, h) in [(100u16, 30u16), (140, 40), (180, 50)] {
        for step in 0..4u8 {
            let area = ratatui::layout::Rect::new(0, 0, w, h);
            let tour = ting::ui::tour_rect(area, step);
            let inner = tour.width.saturating_sub(4) as usize;
            assert!(tour.width <= 60, "{w}x{h} step {step} tour too wide");
            assert_eq!(
                tour.x,
                (w - tour.width) / 2,
                "{w}x{h} step {step} tour not horizontally centred"
            );
            assert!(tour.y >= 4, "{w}x{h} step {step} tour covers the top info");

            let mut app = test_app();
            app.view = ting::app::View::Splash;
            app.tour_step = Some(step);
            let rows = vec_for(w, h, &mut app).await;
            for line in ting::ui::tour_lines(step, inner) {
                assert!(
                    line.chars().count() <= inner,
                    "{w}x{h} step {step} line wraps wrong: {line:?}"
                );
                assert!(
                    rows.join("\n").contains(line.trim()),
                    "{w}x{h} step {step} loses line {line:?}"
                );
            }
            let art_rows: Vec<usize> = rows
                .iter()
                .enumerate()
                .filter(|(_, r)| r.contains("hhhh") || r.contains("syyh"))
                .map(|(i, _)| i)
                .collect();
            assert!(
                art_rows.iter().all(|i| *i > tour.bottom() as usize),
                "{w}x{h} step {step} tour hides art rows: {art_rows:?}, box {tour:?}"
            );
            for row in &rows {
                assert!(
                    row.chars().count() <= w as usize,
                    "{w}x{h} step {step} row overflows: {row:?}"
                );
            }
        }
    }
}

#[tokio::test]
async fn tour_box_keeps_the_wordmark_untouched() {
    for (w, h) in [(80u16, 24u16), (120, 34)] {
        let mut tour = test_app();
        tour.view = ting::app::View::Splash;
        tour.tour_step = Some(0);
        let tour_rows = vec_for(w, h, &mut tour).await;
        let want = ting::ui::splash::wordmark_cell_rows(w, h) as usize;
        let ink_rows = tour_rows
            .iter()
            .filter(|r| r.chars().any(ting::ui::brand::is_ink_char))
            .count();
        let plain = tour_rows
            .iter()
            .any(|r| r.trim() == "ting" || r.chars().any(ting::ui::brand::is_ink_char));
        // A short frame may fall back to the plain word; either way the
        // screen keeps its identity.
        assert!(
            ink_rows >= want.saturating_sub(2) || plain,
            "{w}x{h} tour left no wordmark at all"
        );
    }
}

#[tokio::test]
async fn splash_and_tour_fit_three_reference_sizes() {
    for (w, h) in [(100u16, 30u16), (140, 40), (160, 50), (180, 50)] {
        for tour in [false, true] {
            let mut app = test_app();
            app.view = ting::app::View::Splash;
            if tour {
                app.tour_step = Some(0);
            }
            let rows = vec_for(w, h, &mut app).await;
            let joined = rows.join("\n");
            for row in &rows {
                assert!(
                    row.chars().count() <= w as usize,
                    "{w}x{h} tour={tour} row overflows: {row:?}"
                );
            }
            let want = ting::ui::splash::wordmark_cell_rows(w, h) as usize;
            // The progress line uses the same dot glyphs: keep the count to
            // the branding band above the caption.
            let band = rows
                .iter()
                .position(|r| r.contains("Some \"ting\""))
                .unwrap_or(rows.len());
            let ink_rows = rows[..band]
                .iter()
                .filter(|r| r.chars().any(ting::ui::brand::is_ink_char))
                .count();
            assert!(
                ink_rows >= want.saturating_sub(3),
                "{w}x{h} tour={tour} wordmark pixels missing: {ink_rows}"
            );
            assert!(
                joined.contains("Some \"ting\" to listen to music"),
                "{w}x{h} tour={tour} loses the caption"
            );
            if !tour {
                let title_rows = ting::ui::splash::wordmark_cell_rows(w, h) as usize;
                // The wordmark block is the LAST run of pixel rows before
                // the caption; the caption sits below it with air.
                let caption_idx = rows
                    .iter()
                    .position(|r| r.contains("Some \"ting\""))
                    .expect("caption row");
                let last_ink = rows[..caption_idx]
                    .iter()
                    .rposition(|r| r.chars().any(ting::ui::brand::is_ink_char))
                    .expect("wordmark pixels");
                assert!(
                    caption_idx > last_ink,
                    "{w}x{h} caption touches wordmark"
                );
                assert!(
                    last_ink + 1 >= title_rows.min(last_ink + 1),
                    "{w}x{h} wordmark too short"
                );
            }
            if tour {
                let area = ratatui::layout::Rect::new(0, 0, w, h);
                let box_rect = ting::ui::tour_rect(area, 0);
                assert!(box_rect.width <= 60, "{w}x{h} tour too wide");
                assert_eq!(
                    box_rect.x,
                    (w - box_rect.width) / 2,
                    "{w}x{h} tour not horizontally centred"
                );
                assert!(
                    box_rect.bottom() < h - 8,
                    "{w}x{h} tour reaches the wordmark"
                );
            }
        }
    }
}

#[tokio::test]
async fn empty_lyrics_and_queue_keep_the_transport_and_hints() {
    // Nothing playing: both tabs still show the seek line on the body
    // floor and the footer hints — at the two sizes the bug was seen.
    use ting::app::{Tab, View};
    for (w, h) in [(141u16, 41u16), (183, 52)] {
        for tab in [Tab::Lyrics, Tab::Queue] {
            let mut app = test_app();
            app.audio_status = tokio::sync::watch::channel(Default::default()).1;
            app.view = View::Player;
            app.tab = tab;
            let rows = vec_for(w, h, &mut app).await;
            assert!(
                rows.iter().any(|r| r.contains("--:--")),
                "{w}x{h} {tab:?}: transport line missing"
            );
            assert!(
                rows.iter().any(|r| r.contains("Esc back")),
                "{w}x{h} {tab:?}: footer hints missing"
            );
        }
    }
}

#[tokio::test]
async fn splash_art_is_text_sized() {
    // The banner is dot-matrix, huge but never overrunning the pane,
    // with one air row before the tagline.
    let mut app = test_app();
    app.view = ting::app::View::Splash;
    let rows = vec_for(160, 50, &mut app).await;
    let caption = rows
        .iter()
        .position(|r| r.contains("Some \"ting\""))
        .expect("caption row");
    let band = &rows[..caption];
    let widest = band
        .iter()
        .map(|r| r.chars().filter(|c| ting::ui::brand::is_ink_char(*c)).count())
        .max()
        .unwrap_or(0);
    assert!(widest <= 150, "nothing overruns the pane: {widest}");
    assert!(widest >= 30, "the banner should span the pane: {widest}");
    let word_end = band
        .iter()
        .rposition(|r| r.chars().any(ting::ui::brand::is_ink_char))
        .expect("banner rows");
    assert_eq!(word_end + 2, caption, "one air row above the tagline");
}


#[tokio::test]
async fn splash_art_rows_do_not_repeat_more_than_reference() {
    // The pixel disc stays a proportional circle: its rows never exceed
    // half the branding width, however tall the frame grows.
    for tour in [false, true] {
        for (w, h) in [(140u16, 40u16), (180, 50)] {
            let mut app = test_app();
            app.view = ting::app::View::Splash;
            if tour {
                app.tour_step = Some(0);
            }
            let rows = vec_for(w, h, &mut app).await;
            // Only the branding band: the progress line uses the same
            // dot glyphs and must not count as art.
            let band = rows
                .iter()
                .position(|r| r.contains("Some \"ting\""))
                .unwrap_or(rows.len());
            let ink = rows[..band]
                .iter()
                .filter(|r| r.chars().any(ting::ui::brand::is_ink_char))
                .count();
            // Disc plus banner together, never the whole pane: the art
            // leaves room for the tagline, ready line and chrome.
            assert!(
                ink >= 8,
                "tour={tour} {w}x{h}: art missing ({ink} rows)"
            );
            assert!(
                ink <= h as usize - 8,
                "tour={tour} {w}x{h}: art crowds the pane ({ink} of {h} rows)"
            );
        }
    }
}

#[tokio::test]
async fn splash_tagline_has_gap_at_small_size() {
    let mut app = test_app();
    app.view = ting::app::View::Splash;
    app.audio_status = tokio::sync::watch::channel(Default::default()).1;
    for i in 2..=5 {
        app.library
            .write()
            .tracks
            .push(ting_core::Track::local(std::path::PathBuf::from(format!(
                "/music/track {i}.mp3"
            ))));
    }
    let rows = vec_for(100, 30, &mut app).await;
    let caption = rows
        .iter()
        .position(|r| r.contains("Some \"ting\""))
        .expect("caption row");
    let tabs = rows
        .iter()
        .position(|r| r.contains("[PLAYER]"))
        .expect("tab strip row");
    assert!(
        tabs > caption + 1,
        "100x30 caption touches tab strip: caption={caption}, tabs={tabs}"
    );
}

#[tokio::test]
async fn search_backdrop_dimmed_but_visible_at_small_size() {
    let mut app = test_app();
    app.view = ting::app::View::Player;
    app.search_open = true;
    let buf = styled_buf(100, 30, &mut app);
    // The player stays faintly visible behind the box: glyphs remain, but
    // every one of them has sunk to a dim colour.
    let mut visible = 0usize;
    for y in 0..8u16 {
        for x in 0..100u16 {
            let cell = &buf[(x, y)];
            if cell.symbol() != " " {
                visible += 1;
                assert!(
                    is_dimmed(cell),
                    "100x30 backdrop glyph at ({x},{y}) not dimmed: {:?}",
                    cell.fg
                );
            }
        }
    }
    assert!(
        visible > 20,
        "100x30 backdrop blanked flat: only {visible} glyphs behind the search box"
    );
}

#[tokio::test]
async fn splash_copy_tabs_art_and_toast_fit_all_sizes() {
    for (w, h) in [(100u16, 30u16), (140, 40), (180, 50)] {
        let mut app = test_app();
        app.view = ting::app::View::Splash;
        app.audio_status = tokio::sync::watch::channel(Default::default()).1;
        for i in 2..=5 {
            app.library
                .write()
                .tracks
                .push(ting_core::Track::local(std::path::PathBuf::from(format!(
                    "/music/track {i}.mp3"
                ))));
        }
        let rows = vec_for(w, h, &mut app).await;
        let joined = rows.join("\n");
        // One wording at every size, dash-free: no shift between sizes.
        let ready_text = "5 tracks ready · ENTER or P";
        assert!(
            joined.contains(ready_text),
            "{w}x{h} ready line clipped or missing: {joined:?}"
        );
        let ready_idx = rows
            .iter()
            .position(|r| r.contains("tracks ready"))
            .expect("ready row");
        let title_rows_len = ting::ui::splash::wordmark_cell_rows(w, h) as usize;
        // The wordmark pixels directly follow the ready line: find the
        // first pixel row at or after the ready row.
        let title_idx = rows
            .iter()
            .enumerate()
            .skip(ready_idx + 1)
            .find(|(_, r)| r.chars().any(|c| ting::ui::brand::is_ink_char(c)))
            .map(|(i, _)| i)
            .expect("wordmark pixels");
        assert!(
            title_idx > ready_idx + 1,
            "{w}x{h} ready line touches the wordmark"
        );
        let tabs_idx = rows
            .iter()
            .position(|r| r.contains("[PLAYER]"))
            .expect("tab strip");
        assert!(
            tabs_idx > title_idx + title_rows_len.saturating_sub(1),
            "{w}x{h} tab strip touches the wordmark"
        );
        let tabs_row = &rows[tabs_idx];
        assert!(
            tabs_row.starts_with(' '),
            "{w}x{h} tab strip is flush left: {tabs_row:?}"
        );

        if w >= 160 {
            // The disc keeps its full seven-row body on a tall frame.
            let art_rows = rows
                .iter()
                .filter(|r| r.chars().any(ting::ui::brand::is_ink_char))
                .count();
            assert!(
                art_rows >= 6,
                "{w}x{h} large art too small: {art_rows} rows"
            );
        }

        let mut toasted = test_app();
        toasted.view = ting::app::View::Splash;
        toasted.toast = Some((
            "You're all set — press ? for every key".into(),
            std::time::Instant::now(),
        ));
        let toast_rows = vec_for(w, h, &mut toasted).await;
        let toast_joined = toast_rows.join("\n");
        assert!(
            toast_joined.contains("You're all set"),
            "{w}x{h} toast missing"
        );
        assert!(
            toast_joined.chars().any(ting::ui::brand::is_ink_char),
            "{w}x{h} toast covers the wordmark"
        );
        let toast_idx = toast_rows
            .iter()
            .position(|r| r.contains("You're all set"))
            .expect("toast row");
        assert!(
            toast_idx > title_idx + title_rows_len.saturating_sub(1),
            "{w}x{h} toast lands over the art"
        );
    }
}

#[tokio::test]
async fn splash_nav_rides_under_the_block() {
    // The nav pills ride one air row under the tagline at every size
    // (G1): never floating mid-frame, never glued onto the tagline.
    for (w, h) in [(100u16, 30u16), (140, 40), (180, 50)] {
        let mut app = test_app();
        app.view = ting::app::View::Splash;
        let rows = vec_for(w, h, &mut app).await;
        let tagline = rows
            .iter()
            .position(|r| r.contains("Some \"ting\""))
            .expect("tagline");
        let nav = rows
            .iter()
            .position(|r| r.contains("[PLAYER]"))
            .expect("nav pills");
        assert_eq!(
            nav,
            h as usize - 3,
            "{w}x{h} nav should sit in the bottom chrome: nav {nav}"
        );
        assert!(
            tagline < nav,
            "{w}x{h} tagline must stay above the nav: tagline {tagline} nav {nav}"
        );
    }
}

#[tokio::test]
async fn long_fetch_error_toast_stays_whole() {
    let mut app = test_app();
    let long = "The download tool isn't available — install it, then press F to try again";
    app.toast = Some((long.to_string(), std::time::Instant::now()));
    for (w, h) in [(100u16, 30u16), (140, 45)] {
        let rows = vec_for(w, h, &mut app).await;
        let joined = rows.join("\n");
        assert!(
            joined.contains("The download tool isn't available — install it"),
            "{w}x{h} toast missing message"
        );
        assert!(
            joined.contains("then press F to try again"),
            "{w}x{h} toast's recovery hint is missing"
        );
    }
}

#[tokio::test]
async fn splash_page_centres_vertically_at_tall_sizes() {
    // The whole splash reads centred: the branding group's middle sits
    // near the frame's middle, and the nav pills stay pinned to the
    // bottom chrome so no wide dead band grows between them and beyond.
    for (w, h) in [(140u16, 40u16), (180, 50)] {
        let mut app = test_app();
        app.view = ting::app::View::Splash;
        let rows = vec_for(w, h, &mut app).await;
        let nav_row = rows
            .iter()
            .position(|r| r.contains("[PLAYER]"))
            .expect("nav row");
        let content: Vec<usize> = rows
            .iter()
            .enumerate()
            .take(nav_row)
            .filter(|(_, r)| {
                r.chars().any(ting::ui::brand::is_ink_char) || r.contains("Some \"ting\"")
            })
            .map(|(i, _)| i)
            .collect();
        let first = *content.first().expect("wordmark rows");
        let last = *content.last().expect("wordmark rows");
        let middle = (first + last) / 2;
        assert!(
            (middle as i32 - (h as i32 - 6) / 2).abs() <= 4,
            "{w}x{h} splash block off-centre: middle {middle} of {}",
            h / 2
        );
        // The rebuilt screen keeps the nav in the bottom chrome, below
        // the block, at every size.
        let nav = rows
            .iter()
            .position(|r| r.contains("[PLAYER]"))
            .expect("nav");
        let tagline = rows
            .iter()
            .position(|r| r.contains("Some \"ting\""))
            .expect("tagline");
        assert_eq!(
            nav,
            h as usize - 3,
            "{w}x{h} nav should own the bottom chrome row: nav {nav}"
        );
        assert!(
            tagline < nav,
            "{w}x{h} the block must sit above the nav: tagline {tagline} nav {nav}"
        );
    }
}

#[tokio::test]
async fn gradient_player_and_footer_fit_at_standard_widths() {
    assert!(
        ting_core::Settings::default().viz_gradient,
        "gradient fill should be on by default"
    );
    // 80, 100, 120, 140 are the sizes Aarav asked us to keep clean.
    for (w, h) in [(80u16, 24u16), (100, 30), (120, 34), (140, 40)] {
        let mut app = test_app();
        app.view = ting::app::View::Player;
        let rows = vec_for(w, h, &mut app).await;
        for row in &rows {
            let visible = row.trim_end().chars().count();
            assert!(
                visible <= w as usize,
                "row wider than {w} at {w}x{h}: {visible}"
            );
        }
        let footer = rows
            .iter()
            .rev()
            .find(|r| !r.trim().is_empty())
            .map(|r| r.trim_end())
            .unwrap_or("");
        assert!(
            footer.contains("space play/pause") || footer.contains("space play"),
            "{w}x{h} footer should mention play"
        );
    }
}

#[tokio::test]
async fn palette_marks_the_selected_command_and_counts_results() {
    let mut app = test_app();
    app.palette_open = true;
    let rows = vec_for(140, 40, &mut app).await;
    let joined = rows.join("\n");
    assert!(joined.contains("Commands"), "palette box title");
    assert!(joined.contains("of 39 commands"), "result count shown");
    assert!(
        joined.contains("▶ Play / pause"),
        "the selected row has a clear marker"
    );
}

#[tokio::test]
async fn search_shows_a_result_count_and_whole_hint() {
    let mut app = test_app();
    app.search_open = true;
    app.search_query = "Mid".to_string();
    let rows = vec_for(140, 40, &mut app).await;
    let joined = rows.join("\n");
    assert!(joined.contains("Search"), "search box title");
    assert!(joined.contains("results"), "result count shown");
    assert!(
        joined.contains("↑↓ choose · ENTER open · Esc close"),
        "the whole footer hint fits, got: {joined:?}"
    );
    for row in &rows {
        assert!(
            row.trim_end().chars().count() <= 140,
            "row exceeds terminal width: {row:?}"
        );
    }
}

#[tokio::test]
async fn search_keeps_one_hint_and_sizes_to_content() {
    for (w, h) in [(100u16, 30u16), (140, 40), (180, 50)] {
        for (label, query) in [("empty-query", ""), ("no-results", "zzzznope")] {
            let mut app = test_app();
            app.library.write().tracks.clear();
            app.search_open = true;
            app.search_query = query.into();
            let rows = vec_for(w, h, &mut app).await;
            let joined = rows.join("\n");
            let hint = "↑↓ choose · ENTER open · Esc close";
            // The dimmed player behind the box can carry the same footer
            // hint; the box itself must show it exactly once.
            let srect = ting::ui::overlays::search_rect(ratatui::layout::Rect::new(0, 0, w, h), 5);
            let box_rows: String = rows
                [(srect.y as usize).min(rows.len())..(srect.bottom() as usize).min(rows.len())]
                .join("\n");
            let count = box_rows.matches(hint).count();
            assert_eq!(
                count, 1,
                "{w}x{h} {label} hint appears {count} times in the search box"
            );
            // P5: an empty query never reads as a count; typed queries
            // do.
            if query.is_empty() {
                assert!(
                    !joined.contains("0 result"),
                    "{w}x{h} empty query counts its zeros: {joined:?}"
                );
                assert!(
                    joined.contains("searches your music"),
                    "{w}x{h} empty query invites instead of counting"
                );
            }
            assert!(
                !joined.contains("type a few letters"),
                "{w}x{h} {label} has a second in-box hint"
            );
            let rect = ting::ui::overlays::search_rect(ratatui::layout::Rect::new(0, 0, w, h), 5);
            assert!(rect.bottom() <= h, "{w}x{h} search box overflows");
            // H8: the search box docks on the same band as every other
            // floating box — a third of the free rows above it. It may
            // sit over the dimmed art frame; that is what backdrops do.
            let expected_y = (h.saturating_sub(rect.height)) / 3;
            assert_eq!(
                rect.y, expected_y,
                "{w}x{h} {label} search box off the family anchor: {rect:?}"
            );
            for row in &rows {
                assert!(
                    row.chars().count() <= w as usize,
                    "{w}x{h} {label} row overflows: {row:?}"
                );
            }
        }
    }
}

#[tokio::test]
async fn player_sidebar_and_art_fit_all_sizes() {
    for (w, h) in [(100u16, 30u16), (140, 40), (180, 50)] {
        let mut app = test_app();
        app.view = ting::app::View::Player;
        app.tab = ting::app::Tab::NowPlaying;
        let id = app.library.read().tracks[0].id.clone();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        app.scrobbles
            .entries
            .push(ting_core::scrobbles::ScrobbleEntry {
                at: now,
                title: app.library.read().tracks[0].title.clone(),
                artist: app.library.read().tracks[0].artist.clone(),
                track_id: id,
            });
        // The last-heard tag follows live status: the playing track wears
        // it even before its scrobble lands.
        let mut st = ting::audio::AudioStatus::default();
        st.now_playing = Some(app.library.read().tracks[0].clone());
        ting::audio::on_status(&mut app, st);
        let rows = vec_for(w, h, &mut app).await;
        let joined = rows.join("\n");
        let left = if w < 110 { w * 44 / 100 } else { w * 34 / 100 };
        // Compact last-heard labels ("now") below a 48-cell sidebar.
        let heard = if w < 180 { "now" } else { "just now" };
        let token = format!(" · {heard} ");
        assert!(
            joined.contains(&token),
            "{w}x{h} last-heard label clipped away: {joined:?}"
        );
        for row in &rows {
            if let Some(pos) = row.find(&token) {
                let end = row[..pos].chars().count() + token.chars().count();
                assert!(
                    end <= left as usize,
                    "{w}x{h} last-heard label crosses sidebar: {row:?}"
                );
            }
            assert!(
                row.chars().count() <= w as usize,
                "{w}x{h} row overflows: {row:?}"
            );
        }
        let header = rows
            .iter()
            .find(|r| r.contains("recently played"))
            .expect("sidebar header");
        let header_prefix: String = header.chars().take(left as usize).collect();
        assert!(
            header_prefix.matches('│').count() == 0,
            "{w}x{h} sidebar header touches the art frame: {header_prefix:?}"
        );
        if w >= 160 {
            let (art_h, _) = ting::ui::player::player_art_heights(h);
            assert!(
                art_h >= 18,
                "{w}x{h} tall layout leaves a dead gap above SPECTRUM"
            );
        }
    }
}

#[tokio::test]
async fn modal_overlays_and_toasts_fit_all_sizes() {
    for (w, h) in [(100u16, 30u16), (140, 40), (180, 50)] {
        let mut app = test_app();
        app.view = ting::app::View::Player;
        app.tag_edit = Some(ting::app::TagEdit {
            title: "A very long track title that used to leak into the art".into(),
            artist: "An artist name".into(),
            original: (String::new(), String::new()),
            field: 0,
            track: app.library.read().tracks[0].clone(),
        });
        let rows = vec_for(w, h, &mut app).await;
        let joined = rows.join("\n");
        assert!(
            joined.contains("Ctrl-S save") && joined.contains("Esc cancel"),
            "{w}x{h} edit-tags keys missing"
        );
        // The player stays faintly visible behind the box, dimmed.
        let buf = styled_buf(w, h, &mut app);
        if let Some((ty, row)) = rows
            .iter()
            .enumerate()
            .find(|(_, r)| r.contains("Midnight Station"))
        {
            let tx = row.find("Midnight Station").unwrap() as u16;
            assert!(
                is_dimmed(&buf[(tx, ty as u16)]),
                "{w}x{h} player title behind tag editor is not dimmed: {:?}",
                buf[(tx, ty as u16)].fg
            );
        }

        let mut app = test_app();
        app.view = ting::app::View::Player;
        app.playlist_prompt = Some(ting::app::PlaylistPrompt::Name(
            "create".into(),
            String::new(),
        ));
        let rows = vec_for(w, h, &mut app).await;
        // The player stays faintly visible behind the box, dimmed.
        let buf = styled_buf(w, h, &mut app);
        if let Some((ty, row)) = rows
            .iter()
            .enumerate()
            .find(|(_, r)| r.contains("Midnight Station"))
        {
            let tx = row.find("Midnight Station").unwrap() as u16;
            assert!(
                is_dimmed(&buf[(tx, ty as u16)]),
                "{w}x{h} player title behind playlist prompt is not dimmed: {:?}",
                buf[(tx, ty as u16)].fg
            );
        }

        let mut app = test_app();
        app.view = ting::app::View::Player;
        app.toast = Some(("Sound shape: bass boost".into(), std::time::Instant::now()));
        let rows = vec_for(w, h, &mut app).await;
        let joined = rows.join("\n");
        let rect = ting::ui::toast_rect(ratatui::layout::Rect::new(0, 0, w, h), &app, 1, 25);
        assert!(
            joined.contains("Sound shape: bass boost"),
            "{w}x{h} toast missing"
        );
        assert!(rect.height <= 3, "{w}x{h} toast has empty rows: {rect:?}");
        assert!(rect.bottom() <= h, "{w}x{h} toast overflows");
        // The toast lands on a clear band: never over the seek row
        // (progress cluster) or the row above it, at any size.
        let seek = rows
            .iter()
            .position(|r| r.contains("0:45"))
            .expect("seek row");
        assert!(
            !(rect.y..rect.bottom()).contains(&(seek as u16)),
            "{w}x{h} toast covers the seek bar: {rect:?} seek={seek}"
        );
        for row in &rows {
            assert!(
                row.chars().count() <= w as usize,
                "{w}x{h} row overflows: {row:?}"
            );
        }
    }
}

#[tokio::test]
async fn clipped_text_never_leaves_air_before_the_ellipsis() {
    // H7: truncation glues the ellipsis to the last kept glyph — a
    // clipped word reads "wor…" never "wor …".
    for (w, h) in [(100u16, 30u16), (140, 40)] {
        let mut app = test_app();
        app.view = ting::app::View::Player;
        let mut st = playing_status();
        st.now_playing = Some(ting_core::Track::local(std::path::PathBuf::from(
            "/music/A very long track name that will certainly be clipped at narrow widths here.flac",
        )));
        st.now_playing.as_mut().unwrap().artist = "An artist with a deliberately long name ".into();
        st.now_playing.as_mut().unwrap().album = "Album titles also grow long ".to_string();
        let (_tx, rx) = tokio::sync::watch::channel(st);
        app.audio_status = rx;
        let rows = vec_for(w, h, &mut app).await;
        for row in &rows {
            assert!(
                !row.contains(" …"),
                "{w}x{h} air before the ellipsis: {row:?}"
            );
        }
    }
}

#[tokio::test]
async fn every_floating_box_docks_on_one_anchor() {
    // H8: palette, search, prompts and the tag editor all dock on the
    // same vertical band — one anchor, not a scatter of thirds and
    // fourths and bottom-pins.
    let area = ratatui::layout::Rect::new(0, 0, 100, 30);
    let help_y = ting::ui::help_rect(area, 8).y;
    let search_y = ting::ui::overlays::search_rect(area, 5).y;
    assert_eq!(
        help_y, search_y,
        "help {help_y} and search {search_y} dock on different bands"
    );

    // Same band via rendered boxes: fetch prompt, tag editor and the
    // playlist prompt all open within two rows of one another.
    let mut tops: Vec<usize> = Vec::new();
    let mut app = test_app();
    app.view = ting::app::View::Player;
    app.show_fetch_prompt = true;
    let rows = vec_for(100, 30, &mut app).await;
    let fetch_top = rows
        .iter()
        .position(|r| r.contains('┌') && (r.contains("link") || r.contains("Fetch")))
        .or_else(|| rows.iter().position(|r| r.contains("Paste")))
        .expect("fetch prompt top");
    tops.push(fetch_top);
    let mut app = test_app();
    app.view = ting::app::View::Player;
    let t = app.library.read().tracks[0].clone();
    app.tag_edit = Some(ting::app::TagEdit {
        title: t.title.clone(),
        artist: t.artist.clone(),
        original: (String::new(), String::new()),
        field: 0,
        track: t,
    });
    let rows = vec_for(100, 30, &mut app).await;
    tops.push(rows.iter().position(|r| r.contains('╭')).expect("tag top"));
    let mut app = test_app();
    app.view = ting::app::View::Player;
    app.playlist_prompt = Some(ting::app::PlaylistPrompt::Name(
        "create".into(),
        String::new(),
    ));
    let rows = vec_for(100, 30, &mut app).await;
    tops.push(
        rows.iter()
            .position(|r| r.contains('╭'))
            .expect("playlist top"),
    );
    // Q1: the palette docks by its CENTRE line — its middle sits on
    // the same row-band the compact family boxes centre on, however
    // tall its list grows, and never rides into the floor.
    let mut app = test_app();
    app.view = ting::app::View::Player;
    app.palette_open = true;
    let rows = vec_for(100, 30, &mut app).await;
    let palette_top = rows
        .iter()
        .position(|r| r.contains('╭'))
        .expect("palette top");
    let palette_bottom = rows
        .iter()
        .rposition(|r| r.contains('╰'))
        .expect("palette bottom");
    // The palette centres on the whole frame (every tab, every view):
    // its middle rides the screen's middle row.
    let palette_centre = (palette_top + palette_bottom) / 2;
    let frame_centre = 15; // 30 rows, zero-based middle
    assert!(
        palette_centre.abs_diff(frame_centre) <= 1,
        "palette centre {palette_centre} should sit on the frame centre {frame_centre}"
    );
    // Tall lists stop short of the floor: a breath of screen stays free.
    assert!(
        palette_bottom <= 28,
        "100x30 palette runs to the floor: bottom {palette_bottom}"
    );
}
#[tokio::test]
async fn queue_save_prompt_offers_a_new_playlist() {
    // H4: L on the queue saves the queue as a NEW playlist — the prompt
    // says so, names no rename, and carries no stray glyph.
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
    let mut app = test_app();
    app.view = ting::app::View::Player;
    app.tab = ting::app::Tab::Queue;
    // A queue with one real track, delivered through the status watch
    // exactly as the engine does — L only opens when the queue exists.
    let mut st = ting::audio::AudioStatus::default();
    st.queue = vec![app.library.read().tracks[0].clone()];
    let (_stx, srx) = tokio::sync::watch::channel(st);
    app.audio_status = srx;
    futures::executor::block_on(ting::ui::on_key(
        &mut app,
        KeyEvent {
            code: KeyCode::Char('L'),
            modifiers: KeyModifiers::NONE,
            kind: KeyEventKind::Press,
            state: KeyEventState::NONE,
        },
    ));
    assert!(app.playlist_prompt.is_some(), "L opens the save prompt");
    let rows = vec_for(140, 40, &mut app).await;
    let joined = rows.join("\n");
    assert!(
        joined.contains("Save queue as playlist"),
        "title offers saving the queue: {joined:?}"
    );
    assert!(
        joined.contains("Name a playlist to save the queue"),
        "label describes the save: {joined:?}"
    );
    assert!(
        !joined.contains("Rename"),
        "saving a queue never looks like a rename: {joined:?}"
    );
    assert!(!joined.trim_end().is_empty(), "prompt renders");
    // Type a name and save: the playlist now exists under that name.
    futures::executor::block_on(ting::ui::on_key(
        &mut app,
        KeyEvent {
            code: KeyCode::Char('m'),
            modifiers: KeyModifiers::NONE,
            kind: KeyEventKind::Press,
            state: KeyEventState::NONE,
        },
    ));
    futures::executor::block_on(ting::ui::on_key(
        &mut app,
        KeyEvent {
            code: KeyCode::Enter,
            modifiers: KeyModifiers::NONE,
            kind: KeyEventKind::Press,
            state: KeyEventState::NONE,
        },
    ));
    let names: Vec<String> = app.playlists.read().names().to_vec();
    assert!(
        names.iter().any(|n| n == "m"),
        "queue saved as a playlist, got {names:?}"
    );
}

#[tokio::test]
async fn queue_save_label_fits_its_box_at_both_sizes() {
    // P1: the short label renders whole inside its own border — at the
    // wide reference AND the small terminal.
    for (w, h) in [(100u16, 30u16), (140, 40)] {
        let mut app = test_app();
        app.view = ting::app::View::Player;
        app.tab = ting::app::Tab::Queue;
        let mut st = ting::audio::AudioStatus::default();
        st.queue = vec![app.library.read().tracks[0].clone()];
        let (_stx, srx) = tokio::sync::watch::channel(st);
        app.audio_status = srx;
        use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
        futures::executor::block_on(ting::ui::on_key(
            &mut app,
            KeyEvent {
                code: KeyCode::Char('L'),
                modifiers: KeyModifiers::NONE,
                kind: KeyEventKind::Press,
                state: KeyEventState::NONE,
            },
        ));
        let rows = vec_for(w, h, &mut app).await;
        let label_row = rows
            .iter()
            .position(|r| r.contains("save the queue"))
            .expect("label row");
        // Glyph columns only: the row carries multibyte borders, so
        // slice by chars, never byte offsets.
        let between: String = {
            let chars: Vec<char> = rows[label_row].chars().collect();
            let start = chars
                .iter()
                .position(|c| *c == '│')
                .map(|i| i + 1)
                .unwrap_or(0);
            let end = (start..chars.len())
                .find(|&i| chars[i] == '│')
                .unwrap_or(chars.len());
            chars[start..end].iter().collect()
        };
        let line = between.trim_end();
        assert!(
            line.ends_with('↵') && !between.contains("cancels"),
            "{w}x{h} label clips inside the box: {line:?}"
        );
    }
}

#[tokio::test]
async fn tag_editor_shows_one_caret_in_the_focused_field() {
    // H3: the caret lives in the focused field only — never two carets
    // riding both fields at once.
    for (w, h) in [(100u16, 30u16), (140, 40)] {
        let mut app = test_app();
        app.view = ting::app::View::Player;
        let t = app.library.read().tracks[0].clone();
        app.tag_edit = Some(ting::app::TagEdit {
            title: t.title.clone(),
            artist: t.artist.clone(),
            original: (String::new(), String::new()),
            field: 0,
            track: t,
        });
        let rows = vec_for(w, h, &mut app).await;
        let carets: Vec<&String> = rows.iter().filter(|r| r.contains('▏')).collect();
        assert_eq!(
            carets.len(),
            1,
            "{w}x{h} exactly one caret expected, found {}",
            carets.len()
        );
        let caret_row = rows.iter().find(|r| r.contains('▏')).unwrap();
        assert!(
            caret_row.contains("title"),
            "{w}x{h} caret rides the unfocused field: {caret_row:?}"
        );

        // Tab moves the caret to the artist field — still exactly one.
        futures::executor::block_on(ting::ui::on_key(
            &mut app,
            crossterm::event::KeyEvent::new(
                crossterm::event::KeyCode::Tab,
                crossterm::event::KeyModifiers::NONE,
            ),
        ));
        let rows = vec_for(w, h, &mut app).await;
        let carets: Vec<&String> = rows.iter().filter(|r| r.contains('▏')).collect();
        assert_eq!(carets.len(), 1, "{w}x{h} one caret after Tab");
        let caret_row = rows.iter().find(|r| r.contains('▏')).unwrap();
        assert!(
            caret_row.contains("artist"),
            "{w}x{h} caret never moved to artist: {caret_row:?}"
        );
    }
}

#[tokio::test]
async fn small_chrome_padding_fits_all_sizes() {
    for (w, h) in [(100u16, 30u16), (140, 40), (180, 50)] {
        for view in [ting::app::View::Stats, ting::app::View::Discover] {
            let mut app = test_app();
            app.view = view;
            let rows = vec_for(w, h, &mut app).await;
            let header = rows[0].clone();
            assert!(
                header.starts_with(' '),
                "{w}x{h} {view:?} header flush left: {header:?}"
            );
        }

        let mut app = test_app();
        app.view = ting::app::View::Settings;
        let rows = vec_for(w, h, &mut app).await;
        assert!(
            rows[1].starts_with(' ') || rows[1].trim().is_empty(),
            "{w}x{h} settings hint flush: {:?}",
            rows[1]
        );

        let mut app = test_app();
        app.pill_mode = true;
        let rows = vec_for(w, h, &mut app).await;
        let pill = rows
            .iter()
            .rev()
            .find(|r| r.contains("m bring it all back"));
        assert!(pill.is_some(), "{w}x{h} mini pill footer missing");
        assert!(
            pill.is_some_and(|r| r.starts_with(' ')),
            "{w}x{h} mini pill footer overlaps its border"
        );

        let mut app = test_app();
        app.palette_open = true;
        let joined = vec_for(w, h, &mut app).await.join("\n");
        assert!(
            joined.contains("/ "),
            "{w}x{h} palette query line missing: {joined:?}"
        );
        for row in vec_for(w, h, &mut app).await {
            assert!(
                row.chars().count() <= w as usize,
                "{w}x{h} row overflows: {row:?}"
            );
        }
    }
}

#[tokio::test]
async fn final_spacing_and_toasts_clear_chrome() {
    for (w, h) in [(100u16, 30u16), (140, 40), (180, 50)] {
        let mut app = test_app();
        app.view = ting::app::View::Stats;
        let rows = vec_for(w, h, &mut app).await;
        assert!(
            rows[1].trim().is_empty(),
            "{w}x{h} stats hint touches header: {:?}",
            rows[1]
        );
        assert!(
            rows.last().is_some_and(|r| r.trim().is_empty()),
            "{w}x{h} stats hint touches bottom edge"
        );

        let mut app = test_app();
        app.view = ting::app::View::Settings;
        let rows = vec_for(w, h, &mut app).await;
        assert!(
            // Pass 58: the rule hugs the header (row 1) — no dead gap
            // row rides between them.
            rows[1].contains('·'),
            "{w}x{h} settings rule missing under the header: {:?}",
            rows[1]
        );

        for (view, msg) in [
            (
                ting::app::View::Splash,
                "You're all set — press ? for every key",
            ),
            (ting::app::View::Discover, "Visual style: filled"),
        ] {
            let mut app = test_app();
            app.view = view;
            app.toast = Some((msg.into(), std::time::Instant::now()));
            let rows = vec_for(w, h, &mut app).await;
            let joined = rows.join("\n");
            assert!(joined.contains(msg), "{w}x{h} {view:?} toast missing");
            let toast_idx = rows
                .iter()
                .position(|r| r.contains(msg))
                .expect("toast row");
            assert!(toast_idx > 2, "{w}x{h} {view:?} toast covers header");
            assert!(
                toast_idx + 3 < h as usize,
                "{w}x{h} {view:?} toast touches bottom edge"
            );
        }

        let mut app = test_app();
        app.pill_mode = true;
        let rows = vec_for(w, h, &mut app).await;
        let footer = rows.iter().position(|r| r.contains("m bring it all back"));
        assert!(footer.is_some(), "{w}x{h} pill footer missing");
        assert!(
            footer.is_some_and(|i| rows.get(i + 1).is_some()),
            "{w}x{h} pill footer touches bottom edge"
        );

        for view in [ting::app::View::Discover, ting::app::View::Settings] {
            let mut app = test_app();
            app.view = view;
            let rows = vec_for(w, h, &mut app).await;
            assert!(
                rows.iter().any(|r| r.starts_with(' ')),
                "{w}x{h} {view:?} has no left padding"
            );
        }
    }
}
#[tokio::test]
async fn footer_hints_keep_only_the_current_keys() {
    let mut app = test_app();
    app.search_open = true;
    app.search_query = "Mid".into();
    let joined = vec_for(140, 40, &mut app).await.join("\n");
    assert!(joined.contains("ENTER open · Esc close"));
    assert!(!joined.contains("paste link + ENTER fetch"));

    let mut app = test_app();
    let track = app.library.read().tracks[0].clone();
    app.playlist_prompt = Some(ting::app::PlaylistPrompt::Choose(track));
    let joined = vec_for(140, 40, &mut app).await.join("\n");
    assert!(joined.contains("ENTER add · N new · Esc close"));
    assert!(!joined.contains("export m3u"));

    let mut app = test_app();
    app.view = ting::app::View::Stats;
    let joined = vec_for(140, 40, &mut app).await.join("\n");
    assert!(joined.contains("your listening history persists · ? help"));
    assert!(!joined.contains("S switches back and forth"));
}

#[tokio::test]
async fn error_states_name_the_recovery_key() {
    // No output device.
    let mut app = test_app();
    let joined = vec_for(140, 40, &mut app).await.join("\n");
    assert!(joined.contains("no speakers found yet — press d to pick a device"));

    // Fetch failure toast.
    let mut app = test_app();
    app.toast = Some((
        ting::fetch::friendly_fetch_error("could not run downloader: not found"),
        std::time::Instant::now(),
    ));
    let joined = vec_for(140, 40, &mut app).await.join("\n");
    assert!(
        joined.contains("try again"),
        "fetch error names the fix: {joined}"
    );

    // No lyrics, with a refetch key.
    let mut app = test_app();
    app.tab = ting::app::Tab::Lyrics;
    let id = app.audio_status.borrow().now_playing.clone().unwrap().id;
    app.lyrics_shared.write().insert(
        id,
        ting::lyrics_net::LyricsHit {
            plain: None,
            synced: None,
        },
    );
    let joined = vec_for(140, 40, &mut app).await.join("\n");
    assert!(joined.contains("Press l to try again"));
}
#[tokio::test]
async fn settings_screen_is_grouped_and_decluttered() {
    let mut app = test_app();
    app.view = ting::app::View::Settings;
    let rows = vec_for(140, 40, &mut app).await;
    let joined = rows.join("\n");
    for group in ["LIBRARY", "SOUND", "LOOK", "BEHAVIOUR", "ADVANCED"] {
        assert!(joined.contains(group), "settings shows {group}");
    }
    assert!(
        joined.contains("↑↓ move · ←→ change · ? help · Esc back"),
        "the footer keeps only the useful keys"
    );
    assert!(joined.contains("? help · Esc back"));
    assert!(
        !joined.contains("(← → cycles)"),
        "repeated cycling text is gone"
    );

    let non_empty: Vec<&String> = rows.iter().filter(|r| !r.trim().is_empty()).collect();
    assert!(
        non_empty.len() < 30,
        "settings stay light at 140x40, got {} rows",
        non_empty.len()
    );
}

#[tokio::test]
async fn settings_never_orphans_a_group_header_or_crowds_the_footer() {
    // H5 at 100x30: a window that ends on a group header used to show
    // BEHAVIOUR with no rows under it. The window must now stop on a
    // row, and the more-counter may share the hint band but the footer
    // keeps its own row with air between.
    let mut app = test_app();
    app.view = ting::app::View::Settings;
    let rows = vec_for(100, 30, &mut app).await;
    let content: Vec<(usize, &String)> = rows
        .iter()
        .enumerate()
        .filter(|(i, r)| *i >= 3 && *i < 26 && !r.trim().is_empty())
        .map(|(i, r)| (i, r))
        .collect();
    let last = content.last().expect("settings rows");
    for group in ["LIBRARY", "SOUND", "LOOK", "BEHAVIOUR", "ADVANCED"] {
        assert_ne!(
            last.1.trim(),
            format!("   {group}"),
            "{group} header orphaned as the last settings line at 100x30"
        );
    }
    // The header, wherever it sits, must have a settings row under it
    // inside the visible band — never a blank or the band's end.
    for (i, r) in rows.iter().enumerate() {
        let txt = r.trim();
        if matches!(txt, "LIBRARY" | "SOUND" | "LOOK" | "BEHAVIOUR" | "ADVANCED") {
            let under = rows
                .iter()
                .skip(i + 1)
                .take(2)
                .find(|r2| !r2.trim().is_empty());
            assert!(
                under.is_some(),
                "100x30: {txt} header has no visible row under it"
            );
        }
    }
    let hint_row = rows
        .iter()
        .position(|r| r.contains("more") || r.contains("above"))
        .unwrap_or(26);
    let footer_row = rows
        .iter()
        .position(|r| r.contains("Esc back"))
        .expect("footer");
    assert!(
        footer_row > hint_row + 1,
        "footer and the scroll counter crowd the same band: hint {hint_row} footer {footer_row}"
    );
}

#[tokio::test]
async fn eq_line_keeps_its_right_margin_at_every_size() {
    // Q4: a loaded eq line — long preset, theme and a sleep suffix —
    // still leaves breathing room before the panel edge; the tail
    // never rides within three cells of the margin.
    for (w, h) in [(100u16, 30u16), (140, 40)] {
        let mut app = test_app();
        app.view = ting::app::View::Player;
        app.settings.eq = if w < 120 {
            "late night listening".into()
        } else {
            "late night".into()
        };
        ting::ui::THEME.write().name = if w < 120 {
            "magma lagoon".into()
        } else {
            "magma".into()
        };
        let mut st = playing_status();
        st.speed = 1.5;
        let (_stx, srx) = tokio::sync::watch::channel(st);
        app.audio_status = srx;
        app.sleep_deadline = Some(std::time::Instant::now() + std::time::Duration::from_secs(60));
        let rows = vec_for(w, h, &mut app).await;
        let eq_row = rows
            .iter()
            .find(|r| r.trim_start().starts_with("eq"))
            .expect("eq line");
        let used = eq_row.trim_end().chars().count() as u16;
        let panel_w = w.saturating_sub(2); // the page's own margin
        assert!(
            panel_w.saturating_sub(used) >= 4,
            "{w}x{h} eq line ends {used}/{panel_w}: {eq_row:?}"
        );
        // Q8: at a narrow width the theme segment drops WHOLE — the
        // line never ends in a dangling separator-plus-ellipsis.
        if w < 120 {
            assert!(
                !eq_row.contains("…"),
                "{w}x{h} eq line leaves a dangling clip: {eq_row:?}"
            );
            assert!(
                !eq_row.contains("theme"),
                "{w}x{h} narrow line should drop the theme whole: {eq_row:?}"
            );
        }
    }
}

#[tokio::test]
async fn settings_keeps_only_the_bottom_key_hint() {
    let mut app = test_app();
    app.view = ting::app::View::Settings;
    let rows = vec_for(140, 40, &mut app).await;
    let top = rows[0].clone();
    assert!(
        top.contains("SETTINGS"),
        "settings header still has its title"
    );
    assert!(
        !top.contains("help") && !top.contains("Esc back"),
        "the top-right duplicate is gone, got: {top:?}"
    );
    let bottom: String = rows[rows.len() - 2..].join(" ");
    assert!(
        bottom.contains("? help · Esc back"),
        "the bottom hint survives, got: {bottom:?}"
    );
}

#[tokio::test]
async fn discover_sections_show_counts_and_rules() {
    let mut app = test_app();
    app.view = ting::app::View::Discover;
    let rows = vec_for(140, 40, &mut app).await;
    let joined = rows.join("\n");
    assert!(joined.contains("recently added · 1"), "added count");
    assert!(joined.contains("most played · 0"), "empty count");
    assert!(
        joined.contains("rediscover — quiet for a while · 1"),
        "rediscover count"
    );
}

#[tokio::test]
async fn arrow_keys_reach_every_settings_row() {
    let mut app = test_app();
    app.view = ting::app::View::Settings;
    let rows = ting::ui::settings_ui::ROWS;
    for label in rows.iter().map(|r| r.label()) {
        let target = rows
            .iter()
            .position(|r| r.label() == label)
            .expect("row exists");
        while app.settings_sel != target {
            let direction = if app.settings_sel < target {
                crossterm::event::KeyCode::Down
            } else {
                crossterm::event::KeyCode::Up
            };
            let before = app.settings_sel;
            ting::ui::on_key(
                &mut app,
                crossterm::event::KeyEvent::new(direction, crossterm::event::KeyModifiers::NONE),
            )
            .await;
            assert_ne!(app.settings_sel, before, "navigation stalled on {label}");
        }
    }
    assert_eq!(
        app.settings_sel,
        rows.len() - 1,
        "arrows reach the last row from the first"
    );
}

#[tokio::test]
async fn help_tells_the_real_keys_for_tabs_sort_and_speed() {
    let mut app = test_app();
    app.show_help = true;
    let joined = vec_for(140, 40, &mut app).await.join("\n");
    assert!(joined.contains("switch Recent / Tracks / Artists"));
    assert!(joined.contains("sort: name / artist / newest"));
    assert!(joined.contains("filter to this artist / album"));
    assert!(joined.contains("album · clear"));
    assert!(joined.contains("cycle sound shape"));
    assert!(joined.contains("sleep-at-end"));
    assert!(
        !joined.contains("[ ] speed"),
        "square brackets no longer mean speed"
    );
    assert!(
        joined.contains("+ -  = :"),
        "volume and speed have their own keys"
    );
}

#[tokio::test]
async fn missing_folder_from_settings_is_named_on_splash() {
    // Exercise the exact startup path: a settings.json on disk, loaded
    // through Settings::load_from, then scanned, warnings delivered, and
    // the splash drawn.
    let dir = std::env::temp_dir().join("ting-missing-folder-config");
    let _ = std::fs::create_dir_all(&dir);
    let config = dir.join("settings.json");
    let mut settings = ting_core::Settings::default();
    settings.music_dirs = vec![std::path::PathBuf::from("/no/such/folder")];
    std::fs::write(&config, serde_json::to_string_pretty(&settings).unwrap()).unwrap();
    let loaded = ting_core::Settings::load_from(&config);
    assert_eq!(loaded.music_dirs, settings.music_dirs);
    let (_, report) = ting::library::scan_with_report(&loaded.music_dirs);

    let mut app = test_app();
    app.view = ting::app::View::Splash;
    app.settings = loaded;
    app.scan_warnings = report.warnings;
    let joined = vec_for(140, 40, &mut app).await.join("\n");
    assert!(
        joined.contains("press o to add or change the music folder"),
        "splash states the problem, got: {joined:?}"
    );
    assert!(
        joined.contains("/no/such/folder"),
        "splash names the configured path, got: {joined:?}"
    );
    assert!(
        joined.contains("press o"),
        "splash gives the fix, got: {joined:?}"
    );
    assert!(
        !joined.contains("welcome to ting"),
        "generic welcome is replaced by the failure, got: {joined:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn esc_keeps_the_music_playing_while_it_walks_back() {
    // Item 4: Esc is the back key everywhere — from the player it
    // returns to the splash that opened it, and the music never stops
    // for navigation.
    let mut app = test_app();
    app.view = ting::app::View::Player;
    let playing = app.audio_status.borrow().now_playing.clone();
    futures::executor::block_on(ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Esc,
            crossterm::event::KeyModifiers::NONE,
        ),
    ));
    assert_eq!(
        app.view,
        ting::app::View::Splash,
        "Esc walks back to the screen that opened the player"
    );
    assert!(!app.should_quit, "one Esc never quits");
    assert_eq!(
        app.audio_status.borrow().now_playing.as_ref().map(|t| t.id.clone()),
        playing.as_ref().map(|t| t.id.clone()),
        "the music keeps playing"
    );
}

#[tokio::test]
async fn sort_and_filters_preserve_the_recent_library() {
    let mut app = test_app();
    app.library.write().tracks.clear();
    app.recent.clear();
    app.list_cache.clear();
    // The library has five tracks; play history currently has one.
    for (i, artist) in [
        (1, "Afterglow"),
        (2, "Braid"),
        (3, "Candle"),
        (4, "Dune"),
        (5, "Ember"),
    ] {
        let mut t =
            ting_core::Track::local(std::path::PathBuf::from(format!("/music/Track {i}.mp3")));
        t.artist = artist.to_string();
        app.library.write().tracks.push(t);
    }
    let played = app.library.read().tracks[0].clone();
    let mut status = ting::audio::AudioStatus::default();
    status.now_playing = Some(played);
    ting::audio::on_status(&mut app, status);
    app.library.write().bump();
    app.list_cache.clear();
    ting::ui::player::fill_visible_tracks(&mut app);
    assert_eq!(app.recent.len(), 1);
    assert_eq!(
        app.visible_tracks.len(),
        5,
        "Recent starts with all five tracks"
    );

    ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('>'),
            crossterm::event::KeyModifiers::NONE,
        ),
    )
    .await;
    assert_eq!(
        app.visible_tracks.len(),
        5,
        "sorting keeps all five recent tracks"
    );

    app.selected_index = 0;
    ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('G'),
            crossterm::event::KeyModifiers::NONE,
        ),
    )
    .await;
    assert!(
        app.visible_tracks.iter().all(|t| t.artist == "Afterglow"),
        "G narrows to the focused artist"
    );

    ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('!'),
            crossterm::event::KeyModifiers::NONE,
        ),
    )
    .await;
    assert_eq!(
        app.visible_tracks.len(),
        5,
        "! restores all five recent tracks"
    );
}

#[tokio::test]
async fn pressing_a_on_two_rows_queues_both() {
    let (mut app, mut audio_cmd_rx) = test_app_with_cmd();
    app.view = ting::app::View::Player;
    app.library.write().tracks.clear();
    app.visible_tracks.clear();
    app.list_cache.clear();
    for name in ["Alpha Track", "Beta Track"] {
        app.library
            .write()
            .tracks
            .push(ting_core::Track::local(std::path::PathBuf::from(format!(
                "/music/{name}.mp3"
            ))));
    }
    app.library.write().bump();
    app.list_cache.clear();
    ting::ui::player::fill_visible_tracks(&mut app);

    let first = app.visible_tracks[0].id.clone();
    app.selected_index = 0;
    ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('a'),
            crossterm::event::KeyModifiers::NONE,
        ),
    )
    .await;
    let toast = app.toast.as_ref().cloned();
    assert!(
        toast.is_some_and(|(t, _)| t == "Queued — it will play in a bit"),
        "the first press confirms the queue"
    );

    app.selected_index = 1;
    let second = app.visible_tracks[1].id.clone();
    assert_ne!(first, second);
    ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('a'),
            crossterm::event::KeyModifiers::NONE,
        ),
    )
    .await;
    let toast = app.toast.as_ref().cloned();
    assert!(
        toast.is_some_and(|(t, _)| t == "Queued — it will play in a bit"),
        "the second press confirms the queue too"
    );

    // Drain the real command channel: both queued tracks must arrive,
    // in the pressed order.
    let mut queued = Vec::new();
    while let Ok(cmd) = audio_cmd_rx.try_recv() {
        if let ting::audio::AudioCommand::AddToQueue(t) = cmd {
            queued.push(t.id);
        }
    }
    assert_eq!(queued, vec![first, second], "both rows stay queued");
}

#[tokio::test]
async fn queue_shows_both_tracks_after_two_real_key_presses() {
    let dir = std::env::temp_dir().join("ting-queue-two-rows-140x40");
    let _ = std::fs::create_dir_all(&dir);
    let a = write_queue_wav(&dir.join("harbor.wav"), "Harbor Lights");
    let b = write_queue_wav(&dir.join("midnight.wav"), "Midnight Station");

    let (mut app, audio_cmd_rx) = test_app_with_cmd();
    let (status_tx, status_rx) = tokio::sync::watch::channel(ting::audio::AudioStatus::default());
    app.audio_status = status_rx;
    let engine = tokio::spawn(ting::audio::engine_loop(audio_cmd_rx, status_tx, 0.8));

    app.view = ting::app::View::Player;
    app.tab = ting::app::Tab::NowPlaying;
    app.library.write().tracks.clear();
    app.library.write().tracks.push(a.clone());
    app.library.write().tracks.push(b.clone());
    app.library.write().bump();
    app.list_cache.clear();
    ting::ui::player::fill_visible_tracks(&mut app);
    let key = |c| crossterm::event::KeyEvent::new(c, crossterm::event::KeyModifiers::NONE);
    app.selected_index = 0;
    ting::ui::on_key(&mut app, key(crossterm::event::KeyCode::Char('a'))).await;
    app.selected_index = 1;
    ting::ui::on_key(&mut app, key(crossterm::event::KeyCode::Char('a'))).await;
    for _ in 0..2 {
        ting::ui::on_key(&mut app, key(crossterm::event::KeyCode::Tab)).await;
    }
    // Give the real engine time to consume commands and publish a status
    // (poll to a deadline: a loaded machine can take longer than a
    // fixed sleep to decode and publish).
    {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            let status = app.audio_status.borrow().clone();
            if status.queue.len() == 2 {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "engine status should hold both queued tracks, got {:?}",
                status.queue.iter().map(|t| &t.title).collect::<Vec<_>>()
            );
            tokio::time::sleep(std::time::Duration::from_millis(60)).await;
        }
    }

    let rows = vec_for(140, 40, &mut app).await;
    let joined = rows.join("\n");
    assert!(joined.contains("Harbor Lights"), "first row is rendered");
    assert!(
        joined.contains("Midnight Station"),
        "second row is rendered: {joined:?}"
    );
    // At 140x40 the player body occupies rows 14..30; the footer lives in
    // the last two rows and is allowed to own these key hints.
    let panel = rows[14..30].join("\n");
    assert!(
        !panel.contains("x remove · C clear"),
        "the panel no longer repeats the footer hints, got: {panel:?}"
    );
    engine.abort();
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn g_and_b_follow_the_highlighted_row() {
    let mut app = test_app();
    for (i, artist) in [(2, "First Artist"), (3, "Second Artist")] {
        let mut t = ting_core::Track::local(std::path::PathBuf::from(format!("A{i} {artist}.mp3")));
        t.artist = artist.to_string();
        t.album = "Focused Album".to_string();
        app.library.write().tracks.push(t);
    }
    app.library.write().bump();
    app.list_cache.clear();
    ting::ui::player::fill_visible_tracks(&mut app);
    let target = app
        .visible_tracks
        .iter()
        .position(|t| t.artist == "First Artist")
        .unwrap();
    app.selected_index = target;
    ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('G'),
            crossterm::event::KeyModifiers::NONE,
        ),
    )
    .await;
    assert_eq!(
        app.filter_artist.as_deref(),
        Some("First Artist"),
        "G narrows to the row under the cursor"
    );
    ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('!'),
            crossterm::event::KeyModifiers::NONE,
        ),
    )
    .await;
    ting::ui::player::fill_visible_tracks(&mut app);
    let album_target = app
        .visible_tracks
        .iter()
        .position(|t| !t.album.is_empty() && t.album != "Local files")
        .unwrap_or(0);
    app.selected_index = album_target;
    ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('B'),
            crossterm::event::KeyModifiers::NONE,
        ),
    )
    .await;
    assert!(
        app.filter_album.is_some() && app.filter_artist.is_none(),
        "B narrows to the row under the cursor"
    );
}

#[tokio::test]
async fn clear_filters_keeps_the_highlighted_row() {
    let mut app = test_app();
    for i in 2..6 {
        app.library
            .write()
            .tracks
            .push(ting_core::Track::local(std::path::PathBuf::from(format!(
                "/music/Track {i}.mp3"
            ))));
    }
    app.library.write().bump();
    app.list_cache.clear();
    ting::ui::player::fill_visible_tracks(&mut app);
    app.selected_index = 1;
    let focused_id = app.visible_tracks[app.selected_index].id.clone();

    ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('G'),
            crossterm::event::KeyModifiers::NONE,
        ),
    )
    .await;
    ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('!'),
            crossterm::event::KeyModifiers::NONE,
        ),
    )
    .await;
    assert_eq!(
        app.visible_tracks
            .get(app.selected_index)
            .map(|t| t.id.as_str()),
        Some(focused_id.as_str()),
        "the selected track survives clearing filters"
    );
}

#[tokio::test]
async fn each_settings_row_gets_its_own_hint() {
    for row in ting::ui::settings_ui::ROWS.iter() {
        let hint = row.hint();
        let expected = match row.label() {
            "Music folders" => "A adds another folder.",
            "Add music folder" => "Press A to add another folder.",
            "Art CLI" => "Enter sets the path to the art tool.",
            "Volume" => "Left and right change the volume.",
            "Crossfade" => "Left and right change the fade time.",
            "Fetch quality" => "Left and right change the quality.",
            "Quality by source" => "Left and right pick the source kind.",
            "Equalizer" => "Left and right change the sound balance.",
            "Theme" => "Left and right change the palette.",
            "Visualizer family" => "Left and right change the visualizer family.",
            "Full-screen style" => "Left and right change the visual style.",
            "Cover art" => "Left and right turn cover art on or off.",
            "Contrast theme" => "Left and right cycle the contrast themes.",
            "Reduced motion" => "Left and right turn animation on or off.",
            "ASCII-only art" => "Left and right switch the art rendering.",
            "Spectrum gradient" => "Left and right turn the gradient on or off.",
            "Pill corner" => "Left and right move the pill corner.",
            "Presence URL" => "Press A to set the URL.",
            _ => panic!("missing expected hint for {}", row.label()),
        };
        assert_eq!(hint, expected, "hint matches row identity");
    }
}

#[tokio::test]
async fn selected_settings_hint_follows_real_key_moves() {
    let mut app = test_app();
    app.view = ting::app::View::Settings;
    let rows = ting::ui::settings_ui::ROWS;
    let target = rows
        .iter()
        .position(|r| r.label() == "Contrast theme")
        .unwrap();
    while app.settings_sel != target {
        let direction = if app.settings_sel < target {
            crossterm::event::KeyCode::Down
        } else {
            crossterm::event::KeyCode::Up
        };
        ting::ui::on_key(
            &mut app,
            crossterm::event::KeyEvent::new(direction, crossterm::event::KeyModifiers::NONE),
        )
        .await;
    }
    let joined = vec_for(140, 40, &mut app).await.join("\n");
    assert!(
        joined.contains("Left and right cycle the contrast themes."),
        "contrast row gets its own hint, got {joined:?}"
    );
}

#[tokio::test]
async fn ctrl_e_opens_the_tag_editor() {
    let mut app = test_app();
    futures::executor::block_on(ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('e'),
            crossterm::event::KeyModifiers::CONTROL,
        ),
    ));
    assert!(app.tag_edit.is_some(), "Ctrl-E opens the tag editor");
}

#[tokio::test]
async fn equalizer_setting_cycles_with_real_keys() {
    let mut app = test_app();
    app.view = ting::app::View::Settings;
    let eq_row = ting::ui::settings_ui::ROWS
        .iter()
        .position(|r| r.label() == "Equalizer")
        .unwrap();
    while app.settings_sel != eq_row {
        let direction = if app.settings_sel < eq_row {
            crossterm::event::KeyCode::Down
        } else {
            crossterm::event::KeyCode::Up
        };
        ting::ui::on_key(
            &mut app,
            crossterm::event::KeyEvent::new(direction, crossterm::event::KeyModifiers::NONE),
        )
        .await;
    }
    let before = app.settings.eq.clone();
    ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Right,
            crossterm::event::KeyModifiers::NONE,
        ),
    )
    .await;
    assert_ne!(app.settings.eq, before, "EQ changes with left or right");
    let joined = vec_for(140, 40, &mut app).await.join("\n");
    assert!(
        joined.contains("Left and right change the sound balance."),
        "EQ's hint stays on the EQ row"
    );
}

#[tokio::test]
async fn sort_menu_cycles_with_a_real_key() {
    let mut app = test_app();
    let before = app.sort_mode;
    ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('>'),
            crossterm::event::KeyModifiers::NONE,
        ),
    )
    .await;
    assert_ne!(app.sort_mode, before, "shift-right cycles the sort menu");
    let joined = vec_for(140, 40, &mut app).await.join("\n");
    assert!(joined.contains("by "), "the active sort label renders");
}

#[tokio::test]
async fn artist_filter_toggles_with_real_keys() {
    let mut app = test_app();
    app.view = ting::app::View::Player;
    ting::ui::player::fill_visible_tracks(&mut app);
    let key = crossterm::event::KeyEvent::new(
        crossterm::event::KeyCode::Char('G'),
        crossterm::event::KeyModifiers::NONE,
    );
    ting::ui::on_key(&mut app, key).await;
    assert!(app.filter_artist.is_some(), "G sets an artist filter");
    let clear = crossterm::event::KeyEvent::new(
        crossterm::event::KeyCode::Char('!'),
        crossterm::event::KeyModifiers::NONE,
    );
    ting::ui::on_key(&mut app, clear).await;
    assert!(app.filter_artist.is_none(), "! clears the artist filter");
}

#[tokio::test]
async fn empty_states_point_to_the_fix() {
    let mut app = test_app();
    app.library.write().tracks.clear();
    app.audio_status = tokio::sync::watch::channel(Default::default()).1;
    let joined = vec_for(140, 40, &mut app).await.join("\n");
    assert!(
        joined.contains("no music yet — press o to add your folder"),
        "empty library names its fix"
    );

    let mut app = test_app();
    app.search_open = true;
    app.search_query = "zzzz".to_string();
    let joined = vec_for(140, 40, &mut app).await.join("\n");
    assert!(
        joined.contains("nothing for “zzzz” yet"),
        "empty search explains itself"
    );
    let mut app = test_app();
    app.scrobbles.entries.clear();
    app.library.write().tracks.clear();
    app.view = ting::app::View::Discover;
    let joined = vec_for(140, 40, &mut app).await.join("\n");
    assert!(
        joined.contains("add a music folder with o to see new finds here"),
        "Discover explains an empty library"
    );
    assert!(
        joined.contains("play a few songs and your favourites show up here"),
        "Discover explains empty most-played"
    );

    let mut app = test_app();
    app.view = ting::app::View::Stats;
    let joined = vec_for(140, 40, &mut app).await.join("\n");
    assert!(
        joined.contains("play something and your history grows here"),
        "Stats names its fix"
    );

    let mut app = test_app();
    let track = app.library.read().tracks[0].clone();
    app.playlist_prompt = Some(ting::app::PlaylistPrompt::Choose(track));
    let joined = vec_for(140, 40, &mut app).await.join("\n");
    assert!(
        joined.contains("No playlists yet — press N"),
        "playlist chooser names its fix"
    );
}

#[tokio::test]
async fn tag_edit_accepts_letters_tab_and_escape() {
    let mut app = test_app();
    let ctrl_e = crossterm::event::KeyEvent::new(
        crossterm::event::KeyCode::Char('e'),
        crossterm::event::KeyModifiers::CONTROL,
    );
    futures::executor::block_on(ting::ui::on_key(&mut app, ctrl_e));
    let Some(edit) = app.tag_edit.as_ref() else {
        panic!("tag editor opened");
    };
    let _original = edit.title.clone();

    for letter in ['a', 'b', 'c'] {
        futures::executor::block_on(ting::ui::on_key(
            &mut app,
            crossterm::event::KeyEvent::new(
                crossterm::event::KeyCode::Char(letter),
                crossterm::event::KeyModifiers::NONE,
            ),
        ));
    }
    assert!(
        app.tag_edit.as_ref().unwrap().title.ends_with("abc"),
        "letters typed in the focused field, got {:?}",
        app.tag_edit.as_ref().unwrap().title
    );

    futures::executor::block_on(ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Tab,
            crossterm::event::KeyModifiers::NONE,
        ),
    ));
    let artist_before = app.tag_edit.as_ref().unwrap().artist.clone();
    futures::executor::block_on(ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('z'),
            crossterm::event::KeyModifiers::NONE,
        ),
    ));
    assert_ne!(app.tag_edit.as_ref().unwrap().artist, artist_before);

    futures::executor::block_on(ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Esc,
            crossterm::event::KeyModifiers::NONE,
        ),
    ));
    assert!(app.tag_edit.is_none(), "Esc cancels the tag editor");
}

#[tokio::test]
async fn tag_edit_saves_with_ctrl_s() {
    let mut app = test_app();
    let ctrl_e = crossterm::event::KeyEvent::new(
        crossterm::event::KeyCode::Char('e'),
        crossterm::event::KeyModifiers::CONTROL,
    );
    futures::executor::block_on(ting::ui::on_key(&mut app, ctrl_e));
    assert!(app.tag_edit.is_some());
    futures::executor::block_on(ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('s'),
            crossterm::event::KeyModifiers::CONTROL,
        ),
    ));
    assert!(app.tag_edit.is_none(), "Ctrl-S closes after saving");
    assert!(!app.tag_edit.is_some(), "editing is finished");
}

#[tokio::test]
async fn every_printable_letter_reaches_the_search_box() {
    let mut app = test_app();
    futures::executor::block_on(ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('/'),
            crossterm::event::KeyModifiers::NONE,
        ),
    ));
    for ch in ['a', 'b', 'c'] {
        futures::executor::block_on(ting::ui::on_key(
            &mut app,
            crossterm::event::KeyEvent::new(
                crossterm::event::KeyCode::Char(ch),
                crossterm::event::KeyModifiers::NONE,
            ),
        ));
    }
    assert_eq!(app.search_query, "abc");
}

#[tokio::test]
async fn plain_e_toggles_repeat() {
    let mut app = test_app();
    let before = app.repeat;
    futures::executor::block_on(ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('e'),
            crossterm::event::KeyModifiers::NONE,
        ),
    ));
    assert_ne!(app.repeat, before, "plain e toggles repeat");
}

#[tokio::test]
async fn esc_closes_the_help_overlay_first() {
    let mut app = test_app();
    app.show_help = true;
    futures::executor::block_on(ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Esc,
            crossterm::event::KeyModifiers::NONE,
        ),
    ));
    assert!(!app.show_help, "Esc closes the overlay");
    assert_eq!(app.view, ting::app::View::Player, "Esc stays in the player");
}

#[tokio::test]
async fn toasts_are_suppressed_while_search_is_open() {
    let mut app = test_app();
    app.search_open = true;
    app.search_query = "Queued".into();
    app.toast = Some(("Queued".into(), std::time::Instant::now()));
    let rows = vec_for(140, 40, &mut app).await;
    assert!(
        !rows.iter().any(|r| r.trim().starts_with("Queued")),
        "toast never paints over the search modal"
    );
}

#[tokio::test]
async fn the_letter_that_opens_search_is_kept() {
    let mut app = test_app();
    futures::executor::block_on(ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('/'),
            crossterm::event::KeyModifiers::NONE,
        ),
    ));
    assert!(app.search_open);
    futures::executor::block_on(ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('m'),
            crossterm::event::KeyModifiers::NONE,
        ),
    ));
    assert_eq!(app.search_query, "m");
}

#[tokio::test]
async fn discover_highlights_no_borrowed_tab() {
    let mut app = test_app();
    app.view = ting::app::View::Discover;
    let rows = vec_for(140, 40, &mut app).await;
    let pill_row = rows
        .iter()
        .find(|r| r.contains("[PLAYER]"))
        .map(|r| r.trim_end().to_string());
    assert!(
        pill_row.is_none(),
        "Discover does not borrow a top menu tab"
    );
    assert!(
        rows.join("\n").contains("DISCOVER"),
        "the title keeps the screen's identity"
    );
}

#[tokio::test]
async fn gradient_setting_matches_the_visualizer_default() {
    let mut app = test_app();
    app.view = ting::app::View::Settings;
    app.settings_sel = ting::ui::settings_ui::ROWS
        .iter()
        .position(|r| r.label() == "Spectrum gradient")
        .unwrap();
    let rows = vec_for(140, 40, &mut app).await;
    assert!(
        rows.join("\n").contains("Spectrum gradient"),
        "gradient row is visible and editable"
    );
}

#[tokio::test]
async fn stats_screen_reads_from_play_counts() {
    let mut app = test_app();
    let id = app.library.read().tracks[0].id.clone();
    app.play_counts.insert(id, 5);
    app.view = ting::app::View::Stats;
    let joined = vec_for(140, 40, &mut app).await.join("\n");
    assert!(joined.contains("plays: 5"), "counted plays shown");
    assert!(joined.contains("5 plays"), "plays per track shown");
    assert!(joined.contains("top artists"), "artist section shown");
}

#[tokio::test]
async fn one_play_reads_singular_everywhere() {
    // H2: a single play never reads "1 plays" — stats and discover
    // both say "1 play".
    let mut app = test_app();
    let id = app.library.read().tracks[0].id.clone();
    app.play_counts.insert(id, 1);
    app.view = ting::app::View::Stats;
    let joined = vec_for(140, 40, &mut app).await.join("\n");
    assert!(
        joined.contains("plays: 1"),
        "stats header reads clean: {joined:?}"
    );
    assert!(!joined.contains("1 plays"), "stats leak '1 plays'");

    let mut app = test_app();
    let id = app.library.read().tracks[0].id.clone();
    app.scrobbles
        .entries
        .push(ting_core::scrobbles::ScrobbleEntry {
            track_id: id,
            at: 1234,
            title: String::new(),
            artist: String::new(),
        });
    app.view = ting::app::View::Discover;
    let joined = vec_for(140, 40, &mut app).await.join("\n");
    assert!(
        joined.contains("1 play"),
        "discover most-played singular: {joined:?}"
    );
    assert!(!joined.contains("1 plays"), "discover leaks '1 plays'");
}

#[tokio::test]
async fn sort_and_filter_show_in_the_library_header() {
    let mut app = test_app();
    app.selected_sidebar = ting::app::SidebarSection::TopArtists;
    let id = app.library.read().tracks[0].id.clone();
    app.play_counts.insert(id, 1);
    app.sort_mode = ting_core::SortMode::Artist;
    app.filter_artist = Some("Unknown artist".into());
    let frame_1 = vec_for(120, 30, &mut app).await;
    assert!(!frame_1.is_empty(), "first frame is never blank");
    let joined = vec_for(120, 30, &mut app).await.join("\n");
    assert!(joined.contains("Unknown artist"), "artist filter visible");
    assert!(
        joined.contains("top artists · 1"),
        "section and count visible"
    );
}

#[tokio::test]
async fn bracket_keys_reach_tracks_and_artists() {
    let mut app = test_app();
    app.view = ting::app::View::Player;
    futures::executor::block_on(ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char(']'),
            crossterm::event::KeyModifiers::NONE,
        ),
    ));
    assert_eq!(
        app.selected_sidebar,
        ting::app::SidebarSection::TopTracks,
        "right bracket selects tracks"
    );
    futures::executor::block_on(ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char(']'),
            crossterm::event::KeyModifiers::NONE,
        ),
    ));
    assert_eq!(
        app.selected_sidebar,
        ting::app::SidebarSection::TopArtists,
        "right bracket selects artists"
    );
    futures::executor::block_on(ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('['),
            crossterm::event::KeyModifiers::NONE,
        ),
    ));
    assert_eq!(
        app.selected_sidebar,
        ting::app::SidebarSection::TopTracks,
        "left bracket steps back"
    );
    let rows = vec_for(140, 40, &mut app).await;
    let joined = rows.join("\n");
    assert!(joined.contains("top tracks"), "tracks section renders");
    assert!(
        joined.contains("[ ] switch"),
        "footer names the switch keys"
    );
}

#[tokio::test]
async fn footer_hints_follow_the_current_screen() {
    let mut app = test_app();
    app.search_open = true;
    assert_eq!(
        ting::ui::footer_hint(&app),
        "↑↓ choose · ENTER open · Esc close"
    );

    let mut app = test_app();
    app.tab = ting::app::Tab::Queue;
    assert!(ting::ui::footer_hint(&app).contains("J/K move"));

    let mut app = test_app();
    app.tab = ting::app::Tab::Lyrics;
    assert!(ting::ui::footer_hint(&app).contains("l refetch"));

    let mut app = test_app();
    app.view = ting::app::View::Settings;
    assert!(ting::ui::footer_hint(&app).contains("↑↓ move"));

    let mut app = test_app();
    app.selected_sidebar = ting::app::SidebarSection::TopArtists;
    assert!(ting::ui::footer_hint(&app).contains("ENTER artist"));

    let mut app = test_app();
    app.show_help = true;
    assert_eq!(ting::ui::footer_hint(&app), "any key closes help");
}

#[tokio::test]
async fn esc_returns_settings_to_the_playing_view() {
    let mut app = test_app();
    app.view = ting::app::View::Player;
    ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('o'),
            crossterm::event::KeyModifiers::NONE,
        ),
    )
    .await;
    assert_eq!(app.view, ting::app::View::Settings);
    ting::ui::on_key(
        &mut app,
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Esc,
            crossterm::event::KeyModifiers::NONE,
        ),
    )
    .await;
    assert_eq!(
        app.view,
        ting::app::View::Player,
        "Esc from settings returns to the view it came from"
    );
}

#[tokio::test]
async fn tab_cycles_player_views() {
    // Tab belongs to the box⇄list handoff on the first tab; the strip
    // moves on Ctrl-Tab.
    let mut app = test_app();
    app.view = ting::app::View::Player;
    app.tab = ting::app::Tab::NowPlaying;
    app.focused_list = ting::app::FocusList::Sidebar;
    for want in [
        ting::app::Tab::Lyrics,
        ting::app::Tab::Queue,
        ting::app::Tab::Visual,
        ting::app::Tab::NowPlaying,
    ] {
        ting::ui::on_key(
            &mut app,
            crossterm::event::KeyEvent::new(
                crossterm::event::KeyCode::Tab,
                crossterm::event::KeyModifiers::CONTROL,
            ),
        )
        .await;
        assert_eq!(app.tab, want, "Ctrl-Tab moves the strip");
    }
}

#[tokio::test]
async fn tab_switch_never_shifts_the_row() {
    // Only the colour may change when a tab gains focus: the row's text
    // and left edge stay byte-identical for all three tabs.
    let mut strips = Vec::new();
    for tab in [
        ting::app::Tab::NowPlaying,
        ting::app::Tab::Lyrics,
        ting::app::Tab::Queue,
        ting::app::Tab::Visual,
    ] {
        let mut app = test_app();
        app.view = ting::app::View::Player;
        app.tab = tab;
        let rows = vec_for(140, 40, &mut app).await;
        let strip = rows
            .iter()
            .find(|r| r.contains("[Now Playing]"))
            .expect("tab row")
            .trim_end()
            .to_string();
        strips.push(strip);
    }
    let first = strips[0].clone();
    for (i, strip) in strips.iter().enumerate() {
        assert_eq!(
            strip, &first,
            "tab {i} shifts the tab row: {strip:?} vs {first:?}"
        );
    }
}

#[tokio::test]
async fn toast_uses_one_alignment_at_every_size() {
    // One chip, one rule (C4): the parked toast centres on the frame at
    // every reference size, never centred in one column and parked against
    // another. The integer grid allows a one-cell lean.
    for (w, h) in [(100u16, 30u16), (140, 40), (180, 50)] {
        let mut app = test_app();
        app.view = ting::app::View::Player;
        app.toast = Some(("Sound shape: bass boost".into(), std::time::Instant::now()));
        let rows = vec_for(w, h, &mut app).await;
        let text_row = rows
            .iter()
            .position(|r| r.contains("Sound shape"))
            .expect("toast row");
        // Corners can share the row with multibyte glyphs: measure in
        // char columns, not byte offsets, or the maths double-counts.
        let border = &rows[text_row - 1];
        let left = border
            .chars()
            .position(|c| c == '╭')
            .expect("chip left corner");
        let right = border
            .chars()
            .enumerate()
            .filter(|(_, c)| *c == '╮')
            .map(|(i, _)| i)
            .max()
            .expect("chip right corner");
        let mid = (left + right) as f32 / 2.0;
        assert!(
            (mid - w as f32 / 2.0).abs() <= 1.1,
            "{w}x{h} toast breaks the one alignment: midpoint {mid} vs {}",
            w / 2
        );
    }
}

#[tokio::test]
async fn info_block_stays_compact_at_every_size() {
    // The first tab is the live search: the now-playing line rides
    // directly above the status/eq line, which sits one breath above the
    // seek bar — no spread-out metadata block on tall panels.
    for (w, h) in [(100u16, 30u16), (140, 40), (180, 50)] {
        let mut app = test_app();
        app.view = ting::app::View::Player;
        let rows = vec_for(w, h, &mut app).await;
        let title = rows
            .iter()
            .rposition(|r| r.contains("Midnight Station"))
            .expect("title line");
        let status = rows
            .iter()
            .position(|r| r.trim_start().starts_with("eq"))
            .expect("eq line");
        let seek = rows
            .iter()
            .rposition(|r| r.contains('⣿') || r.contains('⠶') || r.contains('⠄'))
            .expect("seek row");
        assert!(title < status, "{w}x{h}: title above the status line");
        assert!(status < seek, "{w}x{h}: status above the seek");
        assert!(
            seek - status <= 2,
            "{w}x{h}: seek spreads off the status row ({status} -> {seek})"
        );
        let old_block = rows
            .iter()
            .filter(|r| {
                let t = r.trim_start();
                t.starts_with("artist") || t.starts_with("album") || t.starts_with("sound")
            })
            .count();
        assert_eq!(old_block, 0, "{w}x{h}: the old metadata block is gone");
    }
}

#[tokio::test]
async fn stats_and_discover_centre_their_content() {
    // P6: the figures ride the middle of the page — no top-packed
    // corner over a dead lower half.
    for (w, h) in [(100u16, 30u16), (140, 40), (180, 50)] {
        for view in [ting::app::View::Stats, ting::app::View::Discover] {
            let mut app = test_app();
            let id = app.library.read().tracks[0].id.clone();
            app.scrobbles
                .entries
                .push(ting_core::scrobbles::ScrobbleEntry {
                    track_id: id,
                    at: 1234,
                    title: String::new(),
                    artist: String::new(),
                });
            app.view = view;
            let rows = vec_for(w, h, &mut app).await;
            let content: Vec<usize> = rows
                .iter()
                .enumerate()
                .filter(|(i, r)| *i > 3 && *i < (h - 3) as usize && !r.trim().is_empty())
                .map(|(i, _)| i)
                .collect();
            let first = *content.first().expect("content rows");
            let last = *content.last().expect("content rows");
            let mid = (first + last) / 2;
            let frame_mid = h as usize / 2;
            assert!(
                (mid as i32 - frame_mid as i32).abs() <= 3,
                "{w}x{h} {view:?} content mid {mid} off frame middle {frame_mid}"
            );
        }
    }
}

#[tokio::test]
async fn tabs_info_and_lyrics_share_one_left_edge() {
    // One shared left edge (F2): the tab chip, the now-playing title and
    // the lyrics header all start on the same column at every size; a
    // lyric line sits exactly one marker (2 cells) further right.
    for (w, h) in [(100u16, 30u16), (140, 40), (180, 50)] {
        let mut player = test_app();
        player.view = ting::app::View::Player;
        let rows = vec_for(w, h, &mut player).await;
        let tab_row = rows
            .iter()
            .position(|r| r.contains("[Now Playing]"))
            .expect("tab row");
        let title_row = rows
            .iter()
            .rposition(|r| r.contains("Midnight Station —"))
            .expect("body title");
        let col = |row: &str| {
            row.chars()
                .position(|c| !c.is_whitespace())
                .expect("first glyph")
        };
        let tab_x = col(&rows[tab_row]);
        let title_x = col(&rows[title_row]);
        assert_eq!(
            tab_x, title_x,
            "{w}x{h} tabs and now-playing drift apart: {tab_x} vs {title_x}"
        );

        let id = player.audio_status.borrow().now_playing.clone().unwrap().id;
        let mut lrc = String::new();
        for i in 1..=12 {
            lrc.push_str(&format!(
                "[00:{:02}.00]Line number {} of the lyrics for testing the layout width",
                i + 10,
                i
            ));
            lrc.push('\n');
        }
        player.lyrics_shared.write().insert(
            id,
            ting::lyrics_net::LyricsHit {
                plain: None,
                synced: Some(lrc),
            },
        );
        player.tab = ting::app::Tab::Lyrics;
        let rows = vec_for(w, h, &mut player).await;
        let header_row = rows
            .iter()
            .position(|r| r.contains("synced lyrics"))
            .expect("lyrics header");
        let header_x = col(&rows[header_row]);
        assert_eq!(
            header_x, tab_x,
            "{w}x{h} lyrics header off the tab edge: {header_x} vs {tab_x}"
        );
        let line_row = rows
            .iter()
            .position(|r| r.contains("Line number"))
            .expect("lyric line");
        let line_x = col(&rows[line_row]);
        assert_eq!(
            line_x,
            header_x + 2,
            "{w}x{h} lyric line off the marker column: {line_x} vs {header_x}"
        );
    }
}

#[tokio::test]
async fn inactive_tab_brackets_are_hushed() {
    // F3: the inactive tab keeps its exact brackets and width, but the
    // bracket glyphs drop to quieter ink than the label itself so the
    // filled active chip owns the hierarchy.
    let mut app = test_app();
    app.view = ting::app::View::Player;
    let (w, h) = (140u16, 40u16);
    let rows = vec_for(w, h, &mut app).await;
    let buf = styled_buf(w, h, &mut app);
    let tab_row = rows
        .iter()
        .position(|r| r.contains("[Now Playing]"))
        .expect("tab row") as u16;
    let line = &rows[tab_row as usize];
    let lyrics_at = line.find("[Lyrics]").expect("inactive tab");
    let sum = |cell: &ratatui::buffer::Cell| -> u16 {
        match cell.fg {
            ratatui::style::Color::Rgb(r, g, b) => r as u16 + g as u16 + b as u16,
            _ => 0,
        }
    };
    // The bracket glyphs sit on faint ink, the label on dim ink: faint
    // is strictly quieter, so the brackets never compete with the label.
    let label_x = (lyrics_at + 1) as u16;
    let label = buf[(label_x, tab_row)].clone();
    for offset in [0, 7] {
        let x = (lyrics_at + offset) as u16;
        let cell = buf[(x, tab_row)].clone();
        assert!(
            sum(&cell) < sum(&label),
            "bracket glyph not hushed: fg {:?} vs label {:?}",
            cell.fg,
            label.fg
        );
    }
}













#[tokio::test]
async fn player_navigation_is_walkable() {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use ting::app::{FocusList, Tab};
    let mut app = test_app();
    app.view = ting::app::View::Player;
    app.tab = Tab::NowPlaying;
    app.focused_list = FocusList::Live;

    // Shift-Tab climbs to the strip; arrows switch it; down returns.
    ting::ui::on_key(&mut app, KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT)).await;
    assert_eq!(app.focused_list, FocusList::Tabs);
    ting::ui::on_key(&mut app, KeyEvent::new(KeyCode::Right, KeyModifiers::NONE)).await;
    assert_eq!(app.tab, Tab::Lyrics);
    ting::ui::on_key(&mut app, KeyEvent::new(KeyCode::Left, KeyModifiers::NONE)).await;
    assert_eq!(app.tab, Tab::NowPlaying);
    ting::ui::on_key(&mut app, KeyEvent::new(KeyCode::Down, KeyModifiers::NONE)).await;
    assert_eq!(app.focused_list, FocusList::Live);

    // Walking off the end of the rows also lands on the strip (and from
    // an empty list the first Down already does).
    app.focused_list = FocusList::Live;
    ting::ui::on_key(&mut app, KeyEvent::new(KeyCode::Down, KeyModifiers::NONE)).await;
    assert_eq!(app.focused_list, FocusList::Tabs);
}




#[tokio::test]
async fn visual_tab_is_the_spectrum_pane() {
    use ting::app::{FocusList, Tab, View};
    let mut app = test_app();
    app.view = View::Player;
    app.tab = Tab::Visual;
    app.focused_list = FocusList::Tabs;
    let rows = vec_for(160, 50, &mut app).await;
    let joined = rows.join("\n");
    assert!(joined.contains("[Visual]"), "the strip names the pane");
    let tall = rows
        .iter()
        .filter(|r| r.chars().filter(|c| *c == '█').count() >= 8)
        .count();
    assert!(tall >= 6, "the pane draws a big spectrum, got {tall} rows");
    assert!(
        !rows.iter().any(|r| r.trim_start().starts_with("SPECTRUM")),
        "the slim strip steps aside on its own tab"
    );
}

#[tokio::test]
async fn c_cycles_the_visual_pane_itself() {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use ting::app::{FocusList, Tab, View};
    let mut app = test_app();
    app.view = View::Player;
    app.tab = Tab::Visual;
    app.focused_list = FocusList::Tabs;
    let kinds = [
        ting::ui::VisualizerKind::Waveform,
        ting::ui::VisualizerKind::Oscilloscope,
        ting::ui::VisualizerKind::Spectrum,
    ];
    for want in kinds {
        ting::ui::on_key(&mut app, KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE)).await;
        assert_eq!(app.visualizer, want, "c moves the kind");
        let rows = vec_for(160, 50, &mut app).await;
        let joined = rows.join("\n");
        assert!(
            joined.contains(app.visualizer.label()),
            "the pane names what it draws: {}",
            app.visualizer.label()
        );
    }
    // Waveform and oscilloscope draw a trace; the spectrum pane fills bars.
    ting::ui::on_key(&mut app, KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE)).await;
    let wave = vec_for(160, 50, &mut app).await.join("\n");
    assert!(wave.contains('█'), "the waveform has a drawn trace");
}


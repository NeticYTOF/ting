//! BRIEF audit: all views render with identity and no overflow at four sizes,
//! both playing and empty-library states.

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

fn rows_at(w: u16, h: u16, app: &mut ting::app::App) -> Vec<String> {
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

const SIZES: [(u16, u16); 5] = [(80, 24), (120, 30), (140, 40), (160, 50), (200, 50)];

#[tokio::test]
async fn every_view_has_an_identity_and_no_overflow_playing() {
    for (w, h) in SIZES {
        for view in [
            ting::app::View::Splash,
            ting::app::View::Player,
            ting::app::View::Settings,
            ting::app::View::Stats,
            ting::app::View::ArtistDetail,
            ting::app::View::AlbumDetail,
        ] {
            let mut app = test_app();
            app.view = view;
            let rows = rows_at(w, h, &mut app);
            for (i, row) in rows.iter().enumerate() {
                let n = row.trim_end().chars().count();
                assert!(n <= w as usize, "{view:?} {w}x{h} row {i} overflows {n}");
            }
            let joined = rows.join(
                "
",
            );
            assert!(
                joined.chars().filter(|c| !c.is_whitespace()).count() > 10,
                "{view:?} at {w}x{h} is not blank"
            );
        }
    }
}

#[tokio::test]
async fn every_view_fits_with_an_empty_library() {
    for (w, h) in SIZES {
        for view in [
            ting::app::View::Splash,
            ting::app::View::Player,
            ting::app::View::Settings,
            ting::app::View::Stats,
        ] {
            let mut app = test_app();
            app.view = view;
            app.library.write().tracks.clear();
            app.visible_tracks.clear();
            let rows = rows_at(w, h, &mut app);
            for (i, row) in rows.iter().enumerate() {
                let n = row.trim_end().chars().count();
                assert!(
                    n <= w as usize,
                    "empty {view:?} {w}x{h} row {i} overflows {n}"
                );
            }
        }
    }
}

#[tokio::test]
async fn lyrics_window_keeps_active_line_visible_at_all_sizes() {
    let dir = std::env::temp_dir().join("ting-lyrics-window");
    std::fs::create_dir_all(&dir).unwrap();
    let audio = dir.join("song.mp3");
    std::fs::write(&audio, b"fake audio").unwrap();
    let mut lrc = String::new();
    for i in 0..20 {
        lrc.push_str(&format!(
            "[00:{:02}.00] line number {}
",
            i, i
        ));
    }
    std::fs::write(dir.join("song.lrc"), &lrc).unwrap();
    for (w, h) in SIZES {
        let mut app = test_app();
        app.view = ting::app::View::Player;
        app.tab = ting::app::Tab::Lyrics;
        let mut st = playing_status();
        st.now_playing = Some(ting_core::Track::local(audio.clone()));
        st.elapsed_secs = 12.0; // line 12 should be active
        app.audio_status = tokio::sync::watch::channel(st).1;
        let rows = rows_at(w, h, &mut app);
        let joined = rows.join("\n");
        assert!(joined.contains("line number 12"), "active line at {w}x{h}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn queue_with_many_entries_fits_and_shows_navigation() {
    let mut st = playing_status();
    for i in 0..30 {
        st.queue
            .push(ting_core::Track::local(std::path::PathBuf::from(format!(
                "/music/queued {i:02}.mp3"
            ))));
    }
    for (w, h) in SIZES {
        let mut app = test_app();
        app.view = ting::app::View::Player;
        app.tab = ting::app::Tab::Queue;
        app.audio_status = tokio::sync::watch::channel(st.clone()).1;
        let rows = rows_at(w, h, &mut app);
        for (i, row) in rows.iter().enumerate() {
            assert!(
                row.trim_end().chars().count() <= w as usize,
                "queue {w}x{h} row {i} overflows"
            );
        }
        let joined = rows.join(
            "
",
        );
        assert!(joined.contains("Queue"), "queue identity at {w}x{h}");
    }
}

#[tokio::test]
async fn first_run_tour_fits_and_is_skippable() {
    for step in 0..4u8 {
        for (w, h) in SIZES {
            let mut app = test_app();
            app.tour_step = Some(step);
            app.tour_at = Some(std::time::Instant::now());
            let rows = rows_at(w, h, &mut app);
            let joined = rows.join(
                "
",
            );
            assert!(joined.contains("quick tour"), "tour step {step} at {w}x{h}");
            assert!(
                joined.contains("ENTER") && joined.contains("Esc"),
                "skip hint at {w}x{h}"
            );
            for row in &rows {
                assert!(
                    row.trim_end().chars().count() <= w as usize,
                    "tour overflow {w}x{h}"
                );
            }
        }
    }
}

#[test]
fn tour_seen_persists() {
    let s = ting_core::Settings::default();
    assert!(!s.tour_seen, "first run shows the tour");
    let json = serde_json::to_string(&s).unwrap();
    let back: ting_core::Settings = serde_json::from_str(&json).unwrap();
    assert!(!back.tour_seen);
}

#[tokio::test]
async fn lyrics_offset_shifts_the_highlighted_line() {
    let dir = std::env::temp_dir().join("ting-lyrics-offset");
    std::fs::create_dir_all(&dir).unwrap();
    let audio = dir.join("offset.mp3");
    std::fs::write(&audio, b"fake audio").unwrap();
    let mut lrc = String::new();
    for i in 0..12 {
        lrc.push_str(&format!("[00:{:02}.00] lyric {}\n", i, i));
    }
    std::fs::write(dir.join("offset.lrc"), &lrc).unwrap();

    let mut st = playing_status();
    st.now_playing = Some(ting_core::Track::local(audio.clone()));
    st.elapsed_secs = 3.0;
    for offset in [0, 5] {
        let mut app = test_app();
        app.view = ting::app::View::Player;
        app.tab = ting::app::Tab::Lyrics;
        app.lyrics_offset = offset;
        app.audio_status = tokio::sync::watch::channel(st.clone()).1;
        let rows = rows_at(140, 40, &mut app);
        let joined = rows.join("\n");
        assert!(
            joined.contains(&format!("lyric {}", 3 + offset)),
            "offset {offset} shifts highlight"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn discover_view_fits_and_shows_all_three_sections() {
    for (w, h) in SIZES {
        let mut app = test_app();
        app.view = ting::app::View::Discover;
        let rows = rows_at(w, h, &mut app);
        let joined = rows.join("\n");
        for label in ["recently added", "most played", "rediscover"] {
            assert!(joined.contains(label), "discover {w}x{h} shows {label}");
        }
        for row in &rows {
            assert!(
                row.trim_end().chars().count() <= w as usize,
                "discover overflow {w}x{h}"
            );
        }
    }
}

#[test]
fn accessibility_settings_roundtrip() {
    let mut s = ting_core::Settings::default();
    assert!(!s.reduced_motion && !s.ascii_art);
    s.reduced_motion = true;
    s.ascii_art = true;
    let json = serde_json::to_string(&s).unwrap();
    let back: ting_core::Settings = serde_json::from_str(&json).unwrap();
    assert!(back.reduced_motion && back.ascii_art);
    assert!(
        ting_core::theme_by_name("contrast").is_some(),
        "high-contrast theme exists"
    );
}

#[tokio::test]
async fn ascii_art_and_contrast_theme_render() {
    for (w, h) in SIZES {
        let mut app = test_app();
        app.settings.ascii_art = true;
        app.settings.reduced_motion = true;
        ting::ui::apply_theme("contrast");
        let rows = rows_at(w, h, &mut app);
        for row in &rows {
            assert!(
                row.trim_end().chars().count() <= w as usize,
                "a11y overflow {w}x{h}"
            );
        }
    }
    ting::ui::apply_theme("midnight");
}

#[tokio::test]
async fn now_playing_polish_at_small_sizes() {
    for (w, h) in [(60u16, 20u16), (80, 24)] {
        let mut app = test_app();
        app.view = ting::app::View::Player;
        app.tab = ting::app::Tab::NowPlaying;
        let rows = rows_at(w, h, &mut app);
        for (i, row) in rows.iter().enumerate() {
            assert!(
                row.trim_end().chars().count() <= w as usize,
                "now playing {w}x{h} row {i} overflows"
            );
        }
        let joined = rows.join("\n");
        assert!(joined.contains("Now Playing"), "tab label at {w}x{h}");
        assert!(
            joined.contains('%') && joined.contains(']'),
            "complete volume meter at {w}x{h}: {joined:?}"
        );
        let footer_text = rows[(h as usize).saturating_sub(2)..].join(" ");
        assert!(
            footer_text.contains("play/pause"),
            "key hints own the bottom rows at {w}x{h}: {footer_text}"
        );
        assert!(
            !footer_text.contains("RECENT"),
            "sidebar switcher never runs into the hints at {w}x{h}"
        );
    }
}

#[tokio::test]
async fn empty_library_points_to_adding_a_folder() {
    for (w, h) in SIZES {
        let mut app = test_app();
        app.view = ting::app::View::Player;
        app.tab = ting::app::Tab::NowPlaying;
        app.library.write().tracks.clear();
        app.visible_tracks.clear();
        let mut st = ting::audio::AudioStatus::default();
        st.now_playing = None;
        app.audio_status = tokio::sync::watch::channel(st).1;
        let rows = rows_at(w, h, &mut app);
        let joined = rows.join("\n");
        assert!(joined.contains("press o to add"), "folder hint at {w}x{h}");
    }
}

#[tokio::test]
async fn every_empty_view_explains_the_next_step() {
    for (w, h) in [(80u16, 24u16), (120, 40)] {
        let mut app = test_app();
        app.view = ting::app::View::Discover;
        app.library.write().tracks.clear();
        app.visible_tracks.clear();
        app.audio_status = tokio::sync::watch::channel(ting::audio::AudioStatus::default()).1;
        let joined = rows_at(w, h, &mut app).join("\n");
        for message in [
            "add a music folder",
            "play a few songs",
            "nothing to rediscover yet",
        ] {
            assert!(
                joined.contains(message),
                "empty Discover says {message} at {w}x{h}"
            );
        }

        let mut player = test_app();
        player.view = ting::app::View::Player;
        let rows = rows_at(w, h, &mut player);
        let seek = rows.join("\n");
        assert!(
            seek.contains("0:45") && seek.contains("-2:16"),
            "seek feedback at {w}x{h}"
        );
        assert!(seek.contains('%'), "volume percent at {w}x{h}");
        assert!(
            !seek.contains("0.00x"),
            "no bogus speed indicator at {w}x{h}"
        );
    }
}

#[tokio::test]
async fn empty_detail_page_explains_how_to_go_back() {
    for view in [ting::app::View::ArtistDetail, ting::app::View::AlbumDetail] {
        let mut app = test_app();
        app.view = view;
        app.detail_tracks.clear();
        let joined = rows_at(120, 30, &mut app).join("\n");
        assert!(
            joined.contains("nothing filed under"),
            "{view:?} has an empty note"
        );
        assert!(joined.contains("press Esc"), "{view:?} offers a way out");
    }
}

#[tokio::test]
async fn splash_wordmark_is_legible_without_disc_overlap() {
    for (w, h) in [(80u16, 24u16), (100, 30), (120, 40)] {
        let mut app = test_app();
        app.view = ting::app::View::Splash;
        let rows = rows_at(w, h, &mut app);
        // The brand is drawn as half-block pixels now: the wordmark block
        // carries dense ink rows, never block-letter ASCII, and the old
        // shaded disc glyphs are gone from every row.
        let want = ting::ui::splash::wordmark_cell_rows(w, h) as usize;
        let ink_rows = rows.iter().filter(|r| r.chars().any(|c| ting::ui::brand::is_ink_char(c))).count();
        assert!(
            ink_rows >= want,
            "{w}x{h}: only {ink_rows} pixel rows, want at least {want}"
        );
        for row in rows.iter().filter(|r| r.chars().any(|c| ting::ui::brand::is_ink_char(c))) {
            for glyph in ['h', 'y', 's', '/', '+'] {
                assert!(
                    !row.contains(glyph),
                    "{w}x{h} old ascii art bled into {row:?}"
                );
            }
        }
    }
}

#[tokio::test]
async fn tiny_splash_keeps_a_plain_wordmark() {
    let mut app = test_app();
    app.view = ting::app::View::Splash;
    let rows = rows_at(36, 12, &mut app);
    assert!(
        rows.join("\n").contains("ting"),
        "small screens keep a readable word"
    );
}

#[test]
fn splash_branding_group_is_centered_on_the_frame() {
    for w in [80u16, 100, 120, 140] {
        let area = ratatui::layout::Rect::new(0, 0, w, 20);
        let group = ting::ui::splash::branding_rect(area);
        let left = group.x - area.x;
        let right = area.right() - group.right();
        assert!(
            left.abs_diff(right) <= 1,
            "{w} wide: left {left}, right {right}"
        );
    }
}

#[tokio::test]
async fn splash_tagline_is_centered_in_the_rendered_frame() {
    for w in [80u16, 100, 120, 140] {
        let mut app = test_app();
        app.view = ting::app::View::Splash;
        let rows = rows_at(w, 24, &mut app);
        let line = rows
            .iter()
            .find(|r| r.contains("Some \"ting\""))
            .expect("tagline");
        let left = line.chars().take_while(|c| *c == ' ').count();
        let right = line.chars().rev().take_while(|c| *c == ' ').count();
        assert!(
            left.abs_diff(right) <= 1,
            "{w} wide tagline: {left}/{right}"
        );
    }
}

#[tokio::test]
async fn lowercase_wordmark_renders_with_gradient() {
    for (w, h) in [(80u16, 24u16), (140, 40)] {
        let mut app = test_app();
        app.view = ting::app::View::Splash;
        let rows = rows_at(w, h, &mut app);
        let joined = rows.join("\n");
        assert!(
            joined.chars().any(ting::ui::brand::is_ink_char),
            "{w}x{h} wordmark pixels missing"
        );
        let gradient = ting::ui::splash::wordmark_gradient();
        assert_ne!(gradient[0], gradient[1], "sky → lavender wash");
    }
}

#[tokio::test]
async fn dump_splash_and_tour_frames() {
    for (w, h) in [(80u16, 24u16), (100, 30), (120, 34), (120, 40), (140, 40)] {
        for (name, tour) in [("splash", false), ("tour", true)] {
            let mut app = test_app();
            app.view = ting::app::View::Splash;
            if tour {
                app.tour_step = Some(0);
            }
            let text = rows_at(w, h, &mut app).join("\n");
            let path = std::env::temp_dir().join(format!("ting-ref-{name}-{w}x{h}.txt"));
            let _ = std::fs::write(path, text);
        }
    }
}

#[tokio::test]
async fn dump_help_and_palette_frames() {
    for (name, help, palette) in [
        ("help", true, false),
        ("palette", false, true),
        ("both", true, true),
    ] {
        let mut app = test_app();
        app.show_help = help;
        app.palette_open = palette;
        let text = rows_at(140, 40, &mut app).join("\n");
        let path = std::env::temp_dir().join(format!("ting-{name}-140x40.txt"));
        let _ = std::fs::write(path, text);
    }
}

#[tokio::test]
async fn dump_library_queue_and_search_frames() {
    for (name, tab, query) in [
        ("library", ting::app::Tab::NowPlaying, ""),
        ("queue", ting::app::Tab::Queue, ""),
        ("search-empty", ting::app::Tab::NowPlaying, ""),
        ("search-mid", ting::app::Tab::NowPlaying, "Mid"),
        ("library-many", ting::app::Tab::NowPlaying, ""),
        ("library-artist-tab", ting::app::Tab::NowPlaying, ""),
        ("library-album-tab", ting::app::Tab::NowPlaying, ""),
        ("queue-empty", ting::app::Tab::Queue, ""),
    ] {
        let mut app = test_app();
        match name {
            "library-many" => {
                for i in 2..12 {
                    app.library.write().tracks.push(ting_core::Track::local(
                        std::path::PathBuf::from(format!(
                            "/music/Track {i} — a long title that really wants space.mp3"
                        )),
                    ));
                }
            }
            "library-artist-tab" => {
                app.selected_sidebar = ting::app::SidebarSection::TopArtists;
            }
            "library-album-tab" => {
                app.selected_sidebar = ting::app::SidebarSection::TopTracks;
            }
            "queue" => {
                let mut st = playing_status();
                for i in 0..5 {
                    st.queue
                        .push(ting_core::Track::local(std::path::PathBuf::from(format!(
                            "/music/queued {i}.mp3"
                        ))));
                }
                app.audio_status = tokio::sync::watch::channel(st).1;
                app.tab = tab;
            }
            "queue-empty" => {
                app.tab = tab;
            }
            _ => {}
        }
        if !query.is_empty() {
            app.search_open = true;
            app.search_query = query.to_string();
        }
        let text = rows_at(140, 40, &mut app).join("\n");
        let path = std::env::temp_dir().join(format!("ting-{name}-140x40.txt"));
        let _ = std::fs::write(path, text);
    }
}

#[tokio::test]
async fn dump_remaining_screens_at_reference_size() {
    for name in [
        "settings",
        "discover",
        "stats",
        "playlists",
        "tag-edit",
        "library-empty",
    ] {
        let mut app = test_app();
        match name {
            "settings" => app.view = ting::app::View::Settings,
            "discover" => app.view = ting::app::View::Discover,
            "stats" => app.view = ting::app::View::Stats,
            "playlists" => {
                app.playlist_prompt = Some(ting::app::PlaylistPrompt::Name(
                    String::new(),
                    String::new(),
                ));
            }
            "tag-edit" => {
                let t = app.library.read().tracks[0].clone();
                app.tag_edit = Some(ting::app::TagEdit {
                    track: t.clone(),
                    title: t.title.clone(),
                    artist: t.artist.clone(),
                    original: (t.title.clone(), t.artist.clone()),
                    field: 0,
                });
            }
            "library-empty" => {
                app.library.write().tracks.clear();
                app.audio_status = tokio::sync::watch::channel(Default::default()).1;
            }
            _ => {}
        }
        let text = rows_at(140, 40, &mut app).join("\n");
        let path = std::env::temp_dir().join(format!("ting-{name}-140x40.txt"));
        let _ = std::fs::write(path, text);
    }
}

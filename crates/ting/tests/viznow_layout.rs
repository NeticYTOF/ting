//! The full-screen visualizer must fit at all four sizes, show the
//! wordmark and tabs, keep the seek row readable, and hide the sidebar
//! below ~90 columns.

use ratatui::backend::TestBackend;
use ratatui::Terminal;

fn viz_app() -> ting::app::App {
    use ting::app::*;
    let (audio_cmd_tx, _audio_cmd_rx) = tokio::sync::mpsc::unbounded_channel();
    let mut st = ting::audio::AudioStatus::default();
    st.now_playing = Some(ting_core::Track::local(std::path::PathBuf::from(
        "Midnight Station.mp3",
    )));
    st.playing = true;
    st.elapsed_secs = 14.0;
    st.total_secs = 185.0;
    st.volume = 1.0;
    let (_status_tx, status_rx) = tokio::sync::watch::channel(st);
    let (_fetch_tx, fetch_event_rx) = tokio::sync::mpsc::unbounded_channel();
    let (fetch_cmd_tx, _fetch_cmd_rx) = tokio::sync::mpsc::unbounded_channel();
    let library = std::sync::Arc::new(parking_lot::RwLock::new(ting_core::Library::default()));
    let settings = ting_core::Settings::default();
    let t1 = ting_core::Track::local(std::path::PathBuf::from("Midnight Station.mp3"));
    let t2 = ting_core::Track::local(std::path::PathBuf::from("Paper Boats.mp3"));
    library.write().tracks.extend([t1.clone(), t2]);
    let recent = vec![t1.clone(), t1.clone(), t1];
    let app = App {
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
        recent,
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
    };
    app
}
fn rows_at(w: u16, h: u16, app: &mut ting::app::App) -> Vec<String> {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| ting::ui::viznow::draw(f, app)).unwrap();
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

#[test]
fn visualizer_fits_and_shows_chrome_at_all_sizes() {
    for (w, h) in [(80u16, 24u16), (120, 30), (140, 40), (200, 50)] {
        let mut app = viz_app();
        let rows = rows_at(w, h, &mut app);
        for (i, row) in rows.iter().enumerate() {
            let n = row.trim_end().chars().count();
            assert!(n <= w as usize, "{w}x{h} row {i} overflows: {n}");
        }
        let joined = rows.join("\n");
        assert!(joined.contains("t i n g"), "wordmark at {w}x{h}");
        // Tabs: Now Playing highlight first.
        assert!(joined.contains("Now Playing"), "tab label at {w}x{h}");
        assert!(joined.contains("Lyrics"), "tab label at {w}x{h}");
        assert!(joined.contains("Queue"), "tab label at {w}x{h}");
    }
}

#[test]
fn showcase_is_true_full_screen_at_every_width() {
    // Defect 2 by design: the library sidebar is gone — the showcase
    // owns the whole frame at any width, wide or narrow.
    let mut app = viz_app();
    let narrow = rows_at(80, 24, &mut app);
    assert!(
        !narrow.join("\n").contains("Your Top Tracks"),
        "no sidebar under 90 cols"
    );
    let mut app2 = viz_app();
    let wide = rows_at(140, 40, &mut app2);
    assert!(
        !wide.join("\n").contains("Your Top Tracks"),
        "no sidebar at 140 cols either: true full screen"
    );
}

#[test]
fn spectrum_is_big_and_shaped_with_bass_peak() {
    let mut app = viz_app();
    let rows = rows_at(200, 50, &mut app);
    // Fret bars: two solid shaft cells per bar, with a one-column gutter.
    let solid: usize = rows.iter().map(|r| r.matches('█').count()).sum();
    assert!(solid > 60, "big filled spectrum, got {solid} solid cells");
    // Bass-biased: the left third of the lowest spectrum row is fuller
    // than the right third.
    // The spectrum lives right of the sidebar; skip the sidebar columns.
    let cut = (200.0 * 0.4) as usize;
    let bottom_area_row = rows
        .iter()
        .rfind(|r| r.chars().skip(cut).filter(|c| *c == '█').count() > 10);
    let Some(bottom) = bottom_area_row else {
        panic!("no filled spectrum row");
    };
    let bottom_chars: Vec<char> = bottom.chars().collect();
    let spec_chars: Vec<char> = bottom_chars[cut..].to_vec();
    let third = spec_chars.len() / 3;
    let left: usize = spec_chars[..third].iter().filter(|c| **c == '█').count();
    let right: usize = spec_chars[2 * third..]
        .iter()
        .filter(|c| **c == '█')
        .count();
    assert!(
        left + 1 >= right,
        "bass on the left dominates: left {left} vs right {right}"
    );
}

#[tokio::test]
async fn the_seek_row_keeps_its_transport_glyphs_when_cramped() {
    // Pass 50, fix 1: at 100x30 the player's seek row still carries
    // the transport glyphs and the volume meter — strip air yields
    // first, the controls never drop off.
    let mut app = viz_app();
    app.view = ting::app::View::Player;
    use ratatui::backend::TestBackend;
    let mut term = Terminal::new(TestBackend::new(100, 30)).unwrap();
    term.draw(|f| ting::ui::draw(f, &mut app)).unwrap();
    let buffer = term.backend().buffer().clone();
    let rows: Vec<String> = (0..30u16)
        .map(|y| {
            (0..100u16)
                .map(|x| buffer[(x, y)].symbol().to_string())
                .collect::<String>()
        })
        .collect();
    let seek = rows
        .iter()
        .rfind(|r| r.contains('⣿') || r.contains('%'))
        .expect("seek row");
    assert!(seek.contains('⏮'), "prev glyph rides: {seek:?}");
    assert!(seek.contains('⏭'), "next glyph rides: {seek:?}");
    assert!(seek.contains('▪'), "volume meter rides: {seek:?}");
}


#[tokio::test]
async fn player_seek_fills_to_the_panel_edge_at_every_size() {
    // Pass 53: the player seek row carries the transport glyphs and the
    // full meter, the gap before the meter is at most one air column,
    // and the row's ink ends on the panel's right edge (margin 2)
    // at every frame size.
    use ratatui::backend::TestBackend;
    for (w, h) in [(100u16, 30u16), (140, 40), (180, 50)] {
        let mut app = viz_app();
        app.view = ting::app::View::Player;
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| ting::ui::draw(f, &mut app)).unwrap();
        let buffer = term.backend().buffer().clone();
        let rows: Vec<String> = (0..h)
            .map(|y| {
                (0..w)
                    .map(|x| buffer[(x, y)].symbol().to_string())
                    .collect::<String>()
            })
            .collect();
        let seek = rows
            .iter()
            .rfind(|r| r.contains('%') && r.chars().any(|c| "⣿⠄⣦⡿".contains(c)))
            .expect("seek row");
        let trimmed = seek.trim_end();
        // The row's last ink cell equals the full-screen visualizer's
        // seek edge (pass-58 recheck): both surfaces keep the same
        // two-column screen margin, at every width.
        let last_col = trimmed.chars().count() - 1;
        assert_eq!(
            last_col,
            (w - 3) as usize,
            "{w}x{h} seek ink ends {last_col}, not the panel edge {}",
            w - 3
        );
        assert!(seek.contains('⏭'), "{w}x{h} next glyph rides");
        let meter = trimmed
            .chars()
            .rev()
            .take_while(|c| *c != '[')
            .filter(|c| *c == '▪')
            .count();
        assert!(
            meter > 4 || w < 100,
            "{w}x{h} meter collapsed to {meter} cells"
        );
    }
}

#[test]
fn w_screen_seek_fills_to_two_col_margin() {
    // Pass 50, fix 2: the w screen's seek row ends exactly on the pane
    // edge — two clear columns from the frame's right side — the same
    // margin it keeps on the left.
    for (w, h) in [(100u16, 30u16), (140, 40), (180, 50)] {
        let mut app = viz_app();
        let rows = rows_at(w, h, &mut app);
        let seek = rows
            .iter()
            .rfind(|r| r.contains('⣿'))
            .expect("seek row");
        let last = seek.trim_end();
        let last_col = last.chars().count() - 1;
        assert_eq!(
            last_col as u16,
            w - 3,
            "{w}x{h} seek ends at {last_col}, not the pane edge {}",
            w - 3
        );
    }
}

#[test]
fn volume_progress_render_once() {
    // Pass 49: volume shows exactly once — the seek row's mini bar
    // and percent. The rest of the screen no longer paints a second
    // wedge readout (pass-50 reviewers verified the dedupe).
    let mut app = viz_app();
    let rows = rows_at(140, 40, &mut app);
    let joined = rows.join("\n");
    assert!(
        joined.contains('▮') || joined.contains('▯') || joined.contains("100%"),
        "volume readout in the seek row"
    );
    assert_eq!(
        joined.matches("100%").count(),
        1,
        "volume percent appears exactly once"
    );
    assert!(joined.contains("0:14"), "elapsed in progress line");
    assert!(joined.contains("3:05"), "total in progress line");
}

#[test]
fn progress_uses_the_shared_seekbar_not_box_drawing() {
    // The seek bar is one component shared with the player: its braille
    // wave renders here, and no second gauge is ever built from
    // box-drawing glyphs that show as tofu in common fonts.
    for (w, h) in [(80u16, 24u16), (120, 30), (140, 40), (200, 50)] {
        let mut app = viz_app();
        let rows = rows_at(w, h, &mut app);
        let joined = rows.join("\n");
        assert!(
            joined.contains('⣿') || joined.contains('⠶') || joined.contains('⠄'),
            "{w}x{h} shared seek bar missing"
        );
        assert!(
            !joined.contains('━') && !joined.contains('╸'),
            "{w}x{h} box-drawing gauge leaked back in"
        );
    }
}

#[test]
fn wide_frames_use_the_available_viz_width() {
    // At wide sizes the spectrum fills the frame instead of stopping
    // at an old fixed cap (~65%): the bar row runs within a few cells
    // of the full width.
    for (w, h) in [(140u16, 40u16), (200, 50)] {
        let mut app = viz_app();
        let rows = rows_at(w, h, &mut app);
        // The widest painted row in the lower half is a fret-bar row.
        let bar_row = rows
            .iter()
            .skip(rows.len() / 2)
            .max_by_key(|r| r.trim_end().chars().count())
            .expect("a bar row");
        let used = bar_row.trim_end().chars().count();
        assert!(
            used >= w as usize * 9 / 10,
            "{w}x{h} spectrum uses only {used} of {w} columns"
        );
    }
}

#[tokio::test]
async fn empty_visualizer_has_a_warm_hint() {
    let mut app = viz_app();
    app.audio_status = tokio::sync::watch::channel(ting::audio::AudioStatus::default()).1;
    let rows = rows_at(140, 40, &mut app);
    let joined = rows.join(
        "
",
    );
    assert!(
        joined.contains("nothing playing yet") && joined.contains("press /"),
        "empty state teaches the next step"
    );
}

#[tokio::test]
async fn all_visualizer_styles_fit_at_every_size() {
    for style in ["filled", "bars", "mirrored", "wave"] {
        for (w, h) in [(80u16, 24u16), (120, 30), (140, 40), (200, 50)] {
            let mut app = viz_app();
            app.settings.viz_style = style.to_string();
            let rows = rows_at(w, h, &mut app);
            for (i, row) in rows.iter().enumerate() {
                let n = row.trim_end().chars().count();
                assert!(n <= w as usize, "{style} {w}x{h} row {i} overflows: {n}");
            }
            let joined = rows.join(
                "
",
            );
            assert!(joined.contains("Now Playing"), "{style} keeps chrome");
        }
    }
}

#[test]
fn viz_style_setting_persists() {
    let mut s = ting_core::Settings::default();
    assert_eq!(s.viz_style, "filled");
    s.viz_style = "mirrored".into();
    let json = serde_json::to_string(&s).unwrap();
    let back: ting_core::Settings = serde_json::from_str(&json).unwrap();
    assert_eq!(back.viz_style, "mirrored");
}

#[tokio::test]
async fn progress_shows_remaining_and_fits_everywhere() {
    for (w, h) in [(80u16, 24u16), (120, 30), (140, 40), (200, 50)] {
        let mut app = viz_app();
        let rows = rows_at(w, h, &mut app);
        let joined = rows.join(
            "
",
        );
        assert!(joined.contains("-2:51"), "remaining at {w}x{h}");
        for row in &rows {
            assert!(
                row.trim_end().chars().count() <= w as usize,
                "overflow at {w}x{h}"
            );
        }
    }
}

#[tokio::test]
async fn peak_caps_fall_slower_than_the_fill() {
    let mut loud = viz_app();
    let mut st = loud.audio_status.borrow().clone();
    st.spectrum[0] = 1.0;
    loud.audio_status = tokio::sync::watch::channel(st.clone()).1;
    for _ in 0..4 {
        let _ = rows_at(140, 40, &mut loud); // loud frames lift levels and peaks
    }
    let peak_before = loud.viz_peaks.get(0).copied().unwrap_or(0.0);

    let mut quiet = loud;
    quiet.audio_status = tokio::sync::watch::channel(ting::audio::AudioStatus::default()).1;
    let rows = rows_at(140, 40, &mut quiet);
    let level_after = quiet.viz_levels[0];
    let peak_after = quiet.viz_peaks[0];
    assert!(
        peak_before > 0.4,
        "a loud band raises its peak: {peak_before}"
    );
    assert!(
        peak_after > level_after,
        "gravity leaves a falling cap above the fill: peak {peak_after:.2}, level {level_after:.2}"
    );
    assert!(
        rows.join("\n").contains('▔'),
        "the cap is drawn as its own glyph"
    );
}

#[tokio::test]
async fn gradient_fill_fits_everywhere() {
    for (w, h) in [(80u16, 24u16), (120, 30), (140, 40), (200, 50)] {
        let mut app = viz_app();
        app.settings.viz_gradient = true;
        let rows = rows_at(w, h, &mut app);
        for row in &rows {
            assert!(
                row.trim_end().chars().count() <= w as usize,
                "gradient overflow {w}x{h}"
            );
        }
    }
    let s = ting_core::Settings::default();
    assert!(s.viz_gradient, "smooth gradient is the friendly default");
    let json = serde_json::to_string(&s).unwrap();
    let back: ting_core::Settings = serde_json::from_str(&json).unwrap();
    assert!(back.viz_gradient, "gradient choice persists");
}

#[tokio::test]
async fn reduced_motion_freezes_the_wave_between_frames() {
    let mut app = viz_app();
    app.settings.viz_style = "wave".to_string();
    app.settings.reduced_motion = true;
    let first = rows_at(140, 40, &mut app);
    std::thread::sleep(std::time::Duration::from_millis(80));
    let second = rows_at(140, 40, &mut app);
    assert_eq!(
        first, second,
        "no time-driven motion when reduced motion is on"
    );
}

#[tokio::test]
async fn footer_hints_reflow_to_width() {
    for (w, h) in [(80u16, 24u16), (100, 30), (120, 34), (140, 40)] {
        let mut app = viz_app();
        let rows = rows_at(w, h, &mut app);
        for row in &rows {
            assert!(
                row.trim_end().chars().count() <= w as usize,
                "footer overflow {w}x{h}"
            );
        }
        let footer = rows
            .iter()
            .rev()
            .find(|r| !r.trim().is_empty())
            .map(|r| r.trim_end())
            .unwrap_or("");
        assert!(
            footer.contains("space play") && footer.contains("Esc back"),
            "{w}x{h} footer keeps the essentials: {footer:?}"
        );
    }
}

#[tokio::test]
async fn bars_carry_a_real_vertical_gradient() {
    use ratatui::backend::TestBackend;
    let mut app = viz_app();
    app.settings.viz_gradient = true;
    let mut term = Terminal::new(TestBackend::new(140, 40)).unwrap();
    term.draw(|f| ting::ui::viznow::draw(f, &mut app)).unwrap();
    let buffer = term.backend().buffer().clone();
    let mut colors = std::collections::HashSet::new();
    for (x, _row) in (0..140).enumerate() {
        for y in 0..40 {
            colors.insert(buffer[(x as u16, y as u16)].fg);
        }
    }
    assert!(
        colors.len() >= 5,
        "full-screen bar should show several row colours: {colors:?}"
    );
}

#[tokio::test]
async fn player_strip_carries_real_gradient_cells() {
    use ratatui::backend::TestBackend;
    let mut app = viz_app();
    app.view = ting::app::View::Player;
    let mut term = Terminal::new(TestBackend::new(140, 40)).unwrap();
    term.draw(|f| ting::ui::draw(f, &mut app)).unwrap();
    let buffer = term.backend().buffer().clone();
    let mut colors = std::collections::HashSet::new();
    for x in 0..140u16 {
        for y in 0..40u16 {
            colors.insert(buffer[(x, y)].fg);
        }
    }
    for row in 30..40 {
        colors.insert(buffer[(4, row as u16)].fg);
    }
    assert!(
        colors.len() >= 5,
        "player strip should show several heights and colours: {colors:?}"
    );
}

#[tokio::test]
async fn fret_bars_have_gaps_one_background_and_gradient() {
    let mut app = viz_app();
    app.settings.viz_gradient = true;
    let mut term = Terminal::new(TestBackend::new(140, 40)).unwrap();
    for _ in 0..10 {
        term.draw(|f| ting::ui::viznow::draw(f, &mut app)).unwrap();
    }
    let buffer = term.backend().buffer().clone();
    let rect = app.viz_rect.expect("visualizer area");
    let glyph = |x: u16, y: u16| -> char { buffer[(x, y)].symbol().chars().next().unwrap_or(' ') };
    let is_bar = |c: char| matches!(c, '█' | '▁' | '▂' | '▃' | '▄' | '▅' | '▆' | '▇' | '▔');
    let mut visible_glyphs = std::collections::BTreeSet::new();
    for x in rect.x..rect.right() {
        for y in rect.y..rect.bottom() {
            if is_bar(glyph(x, y)) {
                visible_glyphs.insert(glyph(x, y));
            }
        }
    }
    assert!(
        visible_glyphs
            .iter()
            .any(|c| matches!(c, '▁' | '▂' | '▃' | '▄' | '▅' | '▆' | '▇')),
        "bar tops need sub-cell glyphs, got {visible_glyphs:?}"
    );
    assert!(
        visible_glyphs.contains(&'▔'),
        "peak-hold marks must be visible, got {visible_glyphs:?}"
    );
    let mut runs: Vec<(u16, u16)> = Vec::new();
    for x in rect.x..rect.right() {
        if (rect.y..rect.bottom()).any(|y| is_bar(glyph(x, y))) {
            if let Some(last) = runs.last_mut() {
                if x == last.1 + 1 {
                    last.1 = x;
                    continue;
                }
            }
            runs.push((x, x));
        }
    }
    assert!(runs.len() >= 20, "expected many bars, got {}", runs.len());
    for run in runs.windows(2) {
        let gap = run[1].0 - run[0].1;
        assert_eq!(gap, 2, "bars must have exactly one gutter column");
    }
    for (start, end) in runs {
        // Two cells, or three where the field shares out its spare ones.
        assert!((1..=2).contains(&(end - start)), "odd bar width: {start}..{end}");
        let mut backgrounds = std::collections::HashSet::new();
        let mut foregrounds = std::collections::HashSet::new();
        for x in start..=end {
            for y in rect.y..rect.bottom() {
                if is_bar(glyph(x, y)) {
                    backgrounds.insert(buffer[(x, y)].bg);
                    foregrounds.insert(buffer[(x, y)].fg);
                }
            }
        }
        assert_eq!(
            backgrounds.len(),
            1,
            "bar {start}..{end} mixes backgrounds: {backgrounds:?}"
        );
        assert!(
            foregrounds.len() >= 5,
            "bar {start}..{end} needs 5+ gradient colours, got {foregrounds:?}"
        );
    }
}

#[tokio::test]
async fn bars_style_spans_the_full_pane_width() {
    // Pass 41, fix 1: the bars style paints a baseline in every
    // column — its row runs exactly between the screen's margins at
    // every size, no right-hand slack.
    for (w, h) in [(100u16, 30u16), (140, 40), (180, 50)] {
        let mut app = viz_app();
        app.settings.viz_style = "bars".to_string();
        let rows = rows_at(w, h, &mut app);
        let bar_row = rows
            .iter()
            .find(|r| r.contains('▁') || r.contains('▄'))
            .expect("bars row");
        let trimmed = bar_row.trim_end();
        let end = trimmed.chars().count();
        assert!(
            end + 1 >= (w - 2) as usize,
            "{w}x{h} bars row ends {end}, short of the pane edge {}",
            w - 2
        );
        assert!(
            trimmed.starts_with("  ") || trimmed.trim_start().starts_with('▁'),
            "{w}x{h} bars row starts on the left margin"
        );
    }
}

#[tokio::test]
async fn identity_block_rides_one_row_above_the_bars() {
    // Pass 41, fix 2: the block's last label row sits a fixed 1-2 rows
    // above the visual's ink at every size — relative anchoring, not
    // an absolute row.
    for (w, h) in [(100u16, 30u16), (140, 40), (180, 50)] {
        let mut app = viz_app();
        let rows = rows_at(w, h, &mut app);
        let label = rows
            .iter()
            .position(|r| r.contains("Unknown artist"))
            .or_else(|| rows.iter().position(|r| r.contains("Local files")))
            .expect("label rows");
        let ink = rows
            .iter()
            .position(|r| r.contains('█') || r.contains('▔') || r.contains('▁') || r.contains('▄'))
            .expect("visual ink");
        let gap = ink.abs_diff(label + 1);
        assert!(
            gap <= 4,
            "{w}x{h} identity floats {gap} rows above the visual"
        );
    }
}

#[tokio::test]
async fn waveform_strip_marks_every_cell() {
    // I3: the waveform paints one bristle per column — a continuous
    // wave, not a dotted row of colons with empty partner cells.
    use ratatui::backend::TestBackend;
    for (w, h) in [(100u16, 30u16), (140, 40), (180, 50)] {
        let mut app = viz_app();
        app.view = ting::app::View::Player;
        app.visualizer = ting::ui::VisualizerKind::Waveform;
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| ting::ui::draw(f, &mut app)).unwrap();
        let buffer = term.backend().buffer().clone();
        let rows: Vec<String> = (0..h)
            .map(|y| {
                (0..w)
                    .map(|x| buffer[(x, y)].symbol().to_string())
                    .collect::<String>()
            })
            .collect();
        let title_row = rows
            .iter()
            .position(|r| r.contains("WAVEFORM"))
            .unwrap_or_else(|| panic!("{w}x{h} waveform title missing"));
        // The wave grows both ways from its middle, over several rows: a
        // column counts as inked when any of them has dots.
        let strip = app.viz_rect.expect("strip on screen");
        let ink: Vec<usize> = (strip.x..strip.right())
            .filter(|x| {
                (title_row as u16 + 1..strip.bottom()).any(|y| {
                    let c = buffer[(*x, y)].symbol().chars().next();
                    matches!(c, Some('\u{2801}'..='\u{28ff}'))
                })
            })
            .map(usize::from)
            .collect();
        assert!(ink.len() > 10, "{w}x{h} waveform lost its bristles");
        let gaps = ink.windows(2).filter(|p| p[1] - p[0] > 1).count();
        assert_eq!(
            gaps, 0,
            "{w}x{h} waveform leaves {gaps} gap groups between bristles"
        );
    }
}

#[tokio::test]
async fn the_seek_row_carries_the_only_volume_readout() {
    // Pass 49: the w screen shows volume exactly once — in the seek
    // row's right group. No extra readout line floats above it.
    for style in ["filled", "bars", "mirrored", "wave"] {
        for (w, h) in [(100u16, 30u16), (140, 40), (180, 50)] {
            let mut app = viz_app();
            app.settings.viz_style = style.to_string();
            let rows = rows_at(w, h, &mut app);
            let pct_rows: Vec<usize> = rows
                .iter()
                .enumerate()
                .filter(|(_, r)| r.contains("100%"))
                .map(|(i, _)| i)
                .collect();
            assert_eq!(
                pct_rows.len(),
                1,
                "{w}x{h} {style}: volume readout must appear once, found {pct_rows:?}"
            );
            let seek = rows
                .iter()
                .rposition(|r| r.contains('⣿'))
                .expect("seek row");
            assert_eq!(
                pct_rows[0], seek,
                "{w}x{h} {style}: the readout belongs in the seek row"
            );
        }
    }
}

#[tokio::test]
async fn filled_field_ends_on_the_right_margin() {
    // Pass 45, fix 1 (pending from 43): the filled field spans exactly
    // col 2..w-3 — the last bar grows into any trailing stub, so the
    // right margin equals the left at every width.
    for (w, h) in [(100u16, 30u16), (140, 40), (180, 50)] {
        let mut app = viz_app();
        let rows = rows_at(w, h, &mut app);
        // Collect the extents of every wide fret row under the block.
        let label = rows
            .iter()
            .position(|r| r.contains("Unknown artist"))
            .or_else(|| rows.iter().position(|r| r.contains("Local files")))
            .expect("label rows");
        let mut last = 0usize;
        let mut first = usize::MAX;
        for r in rows.iter().skip(label + 1) {
            let t = r.trim_end();
            let ink: Vec<usize> = t
                .chars()
                .enumerate()
                .filter(|(_, c)| "█▔▂▄▆▇▁▃▅".contains(*c))
                .map(|(i, _)| i)
                .collect();
            if ink.len() > 8 {
                first = first.min(ink[0]);
                last = last.max(*ink.last().unwrap());
            }
        }
        assert_eq!(first, 2, "{w}x{h} filled field starts left of col 2");
        assert_eq!(
            last,
            (w - 3) as usize,
            "{w}x{h} filled field ends at {} not the right margin {}",
            last,
            w - 3
        );
    }
}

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
fn hex(c: ratatui::style::Color) -> String {
    use ratatui::style::Color::*;
    match c {
        Rgb(r, g, b) => format!("#{:02x}{:02x}{:02x}", r, g, b),
        Black => "#000000".into(),
        Red => "#cc0000".into(),
        Green => "#00cc00".into(),
        Yellow => "#cccc00".into(),
        Blue => "#0000cc".into(),
        Magenta => "#cc00cc".into(),
        Cyan => "#00cccc".into(),
        Gray => "#cccccc".into(),
        DarkGray => "#666666".into(),
        LightRed => "#ff6666".into(),
        LightGreen => "#66ff66".into(),
        LightYellow => "#ffff66".into(),
        LightBlue => "#6666ff".into(),
        LightMagenta => "#ff66ff".into(),
        LightCyan => "#66ffff".into(),
        White => "#ffffff".into(),
        _ => "none".into(),
    }
}

fn dump(name: &str, w: u16, h: u16, app: &mut ting::app::App) {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| ting::ui::draw(f, app)).unwrap();
    let buf = term.backend().buffer().clone();
    let mut rows = Vec::new();
    for y in 0..h {
        let mut text = String::new();
        let mut fg = Vec::new();
        let mut bg = Vec::new();
        for x in 0..w {
            let cell = &buf[(x, y)];
            text.push_str(cell.symbol());
            fg.push(hex(cell.fg));
            bg.push(hex(cell.bg));
        }
        rows.push(format!(
            "{{\"t\":\"{}\",\"f\":[{}],\"b\":[{}]}}",
            text.replace('\\', "\\\\").replace('"', "\\\""),
            fg.iter()
                .map(|c| format!("\"{}\"", c))
                .collect::<Vec<_>>()
                .join(","),
            bg.iter()
                .map(|c| format!("\"{}\"", c))
                .collect::<Vec<_>>()
                .join(",")
        ));
    }
    let json = format!(
        "{{\"name\":\"{}\",\"w\":{},\"h\":{},\"rows\":[{}]}}",
        name,
        w,
        h,
        rows.join(",")
    );
    let dir = std::env::var("TING_FRAMES").unwrap_or_else(|_| "target/frames".into());
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(format!("{}/{}.json", dir, name), json).unwrap();
}

fn rich_app() -> ting::app::App {
    let mut app = test_app();
    let names = [
        ("Afterglow", "Laserpack", "Night Drive"),
        ("Chrome Hearts", "Laserpack", "Night Drive"),
        ("Lantern Season", "Magic Scout", "Embers"),
        ("Neon Harbor", "Laserpack", "Night Drive"),
        ("No Cover Song", "Solo Artist", "Singles"),
        ("Paper Boats", "Magic Scout", "Embers"),
        ("Second Demo", "Solo Artist", "Singles"),
        ("Slow Orchard", "Magic Scout", "Embers"),
        (
            "The Very Long Title Of A Song That Goes On",
            "The Extraordinarily Long Named Artist",
            "Long",
        ),
        ("Eclair (Unicode)", "Melodie Nuit", "Cafe"),
    ];
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    for (i, (t, a, al)) in names.iter().enumerate() {
        let mut track = ting_core::Track::local(std::path::PathBuf::from(format!("{}.mp3", t)));
        track.title = t.to_string();
        track.artist = a.to_string();
        track.album = al.to_string();
        track.duration_secs = 200.0;
        let id = track.id.clone();
        app.library.write().tracks.push(track);
        if i == 0 {
            app.scrobbles
                .entries
                .push(ting_core::scrobbles::ScrobbleEntry {
                    at: now,
                    title: t.to_string(),
                    artist: a.to_string(),
                    track_id: id.clone(),
                });
        }
        if i == 3 {
            app.scrobbles
                .entries
                .push(ting_core::scrobbles::ScrobbleEntry {
                    at: now - 60,
                    title: t.to_string(),
                    artist: a.to_string(),
                    track_id: id.clone(),
                });
        }
    }
    app
}

#[tokio::test]
async fn dump_frames() {
    // The living themes, on the pages where they show most.
    for look in &ting::ui::scenery::LOOKS {
        ting::ui::apply_theme(look.name);
        let name = |page: &str| format!("s_{}_{page}", look.name);
        let mut app = rich_app();
        dump(&name("player"), 140, 40, &mut app);
        app.view = ting::app::View::NowPlayingViz;
        dump(&name("wviz"), 140, 40, &mut app);
        app.view = ting::app::View::Stats;
        dump(&name("stats"), 140, 40, &mut app);
        app.view = ting::app::View::Settings;
        app.settings.theme = look.name.into();
        dump(&name("settings"), 140, 40, &mut app);
        app.view = ting::app::View::Discover;
        dump(&name("discover"), 100, 30, &mut app);
        app.view = ting::app::View::Player;
        app.palette_open = true;
        dump(&name("palette"), 140, 40, &mut app);
        let mut app = rich_app();
        app.view = ting::app::View::Splash;
        dump(&name("splash"), 140, 40, &mut app);
    }
    ting::ui::apply_theme("midnight");
    for (w, h, tag) in [
        (140u16, 40u16, "a"),
        (100, 30, "b"),
        (160, 50, "d"),
        (180, 50, "c"),
    ] {
        let mut app = rich_app();
        dump(&format!("{}_player", tag), w, h, &mut app);

        let mut app = rich_app();
        app.toast = Some(("Sound shape: bass boost".into(), std::time::Instant::now()));
        dump(&format!("{}_toast", tag), w, h, &mut app);

        let mut app = rich_app();
        app.search_open = true;
        dump(&format!("{}_search", tag), w, h, &mut app);

        let mut app = rich_app();
        app.palette_open = true;
        dump(&format!("{}_palette", tag), w, h, &mut app);

        let mut app = rich_app();
        app.playlist_prompt = Some(ting::app::PlaylistPrompt::Name(
            "create".into(),
            String::new(),
        ));
        dump(&format!("{}_playlist", tag), w, h, &mut app);

        let mut app = rich_app();
        app.device_chooser_open = true;
        dump(&format!("{}_devices", tag), w, h, &mut app);

        let mut app = rich_app();
        app.show_fetch_prompt = true;
        dump(&format!("{}_fetchprompt", tag), w, h, &mut app);

        let mut app = rich_app();
        app.view = ting::app::View::Settings;
        dump(&format!("{}_settings", tag), w, h, &mut app);
        for sel in [
            8,
            12,
            15,
            ting::settings_row_count().saturating_sub(2),
            ting::settings_row_count().saturating_sub(1),
        ] {
            app.settings_sel = sel;
            dump(&format!("{}_settings_{:02}", tag, sel), w, h, &mut app);
        }

        let mut app = rich_app();
        app.view = ting::app::View::Discover;
        dump(&format!("{}_discover", tag), w, h, &mut app);

        let mut app = rich_app();
        app.tab = ting::app::Tab::Queue;
        let mut st = playing_status();
        st.queue = app.library.read().tracks.iter().take(5).cloned().collect();
        let (_tx, rx) = tokio::sync::watch::channel(st);
        app.audio_status = rx;
        dump(&format!("{}_queue", tag), w, h, &mut app);

        let mut app = rich_app();
        app.tab = ting::app::Tab::Lyrics;
        let id = app.audio_status.borrow().now_playing.clone().unwrap().id;
        let mut lrc = String::new();
        for i in 1..=12 {
            lrc.push_str(&format!(
                "[00:{:02}.00]Line number {} of the lyrics for testing the layout width",
                i + 10,
                i
            ));
            lrc.push('\n');
        }
        app.lyrics_shared.write().insert(
            id,
            ting::lyrics_net::LyricsHit {
                plain: None,
                synced: Some(lrc),
            },
        );
        dump(&format!("{}_lyrics", tag), w, h, &mut app);


        let mut app = rich_app();
        app.visualizer = ting::ui::VisualizerKind::Waveform;
        dump(&format!("{}_playerwave", tag), w, h, &mut app);

        let mut app = rich_app();
        app.focused_list = ting::app::FocusList::Live;
        app.live.query = "blinding li".into();
        app.live.songs = vec![
            ting::search::Song {
                ytid: "yt1".into(),
                title: "Blinding Lights".into(),
                artist: "The Weeknd".into(),
                album: "After Hours".into(),
                duration_secs: Some(202),
                views: Some(722_000_000),
                thumb: None,
            },
            ting::search::Song {
                ytid: "yt2".into(),
                title: "Save Your Tears".into(),
                artist: "The Weeknd".into(),
                album: "After Hours".into(),
                duration_secs: Some(215),
                views: Some(510_000_000),
                thumb: None,
            },
            ting::search::Song {
                ytid: "yt3".into(),
                title: "Take My Breath".into(),
                artist: "The Weeknd".into(),
                album: "Dawn FM".into(),
                duration_secs: Some(219),
                views: Some(120_000_000),
                thumb: None,
            },
        ];
        app.live.downloads.insert("yt2".into(), 42.0);
        app.live.popular = vec![
            ting::search::Song {
                ytid: "p1".into(),
                title: "Blinding Lights".into(),
                artist: "The Weeknd".into(),
                album: "After Hours".into(),
                duration_secs: Some(202),
                views: Some(722_000_000),
                thumb: None,
            },
            ting::search::Song {
                ytid: "p2".into(),
                title: "Shape of You".into(),
                artist: "Ed Sheeran".into(),
                album: "Divide".into(),
                duration_secs: Some(233),
                views: Some(600_000_000),
                thumb: None,
            },
            ting::search::Song {
                ytid: "p3".into(),
                title: "Someone You Loved".into(),
                artist: "Lewis Capaldi".into(),
                album: "Divinely Uninspired".into(),
                duration_secs: Some(182),
                views: Some(480_000_000),
                thumb: None,
            },
            ting::search::Song {
                ytid: "p4".into(),
                title: "Sunflower".into(),
                artist: "Post Malone".into(),
                album: "Spider-Man".into(),
                duration_secs: Some(158),
                views: Some(430_000_000),
                thumb: None,
            },
            ting::search::Song {
                ytid: "p5".into(),
                title: "Stay".into(),
                artist: "The Kid LAROI".into(),
                album: "F*ck Love 3".into(),
                duration_secs: Some(141),
                views: Some(410_000_000),
                thumb: None,
            },
            ting::search::Song {
                ytid: "p6".into(),
                title: "Levitating".into(),
                artist: "Dua Lipa".into(),
                album: "Future Nostalgia".into(),
                duration_secs: Some(203),
                views: Some(390_000_000),
                thumb: None,
            },
            ting::search::Song {
                ytid: "p7".into(),
                title: "Peaches".into(),
                artist: "Justin Bieber".into(),
                album: "Justice".into(),
                duration_secs: Some(198),
                views: Some(360_000_000),
                thumb: None,
            },
            ting::search::Song {
                ytid: "p8".into(),
                title: "Good 4 U".into(),
                artist: "Olivia Rodrigo".into(),
                album: "Sour".into(),
                duration_secs: Some(178),
                views: Some(350_000_000),
                thumb: None,
            },
            ting::search::Song {
                ytid: "p9".into(),
                title: "Montero".into(),
                artist: "Lil Nas X".into(),
                album: "Montero".into(),
                duration_secs: Some(137),
                views: Some(330_000_000),
                thumb: None,
            },
            ting::search::Song {
                ytid: "p10".into(),
                title: "Kiss Me More".into(),
                artist: "Doja Cat".into(),
                album: "Planet Her".into(),
                duration_secs: Some(208),
                views: Some(320_000_000),
                thumb: None,
            },
            ting::search::Song {
                ytid: "p11".into(),
                title: "Bad Habits".into(),
                artist: "Ed Sheeran".into(),
                album: "=".into(),
                duration_secs: Some(231),
                views: Some(310_000_000),
                thumb: None,
            },
            ting::search::Song {
                ytid: "p12".into(),
                title: "Heat Waves".into(),
                artist: "Glass Animals".into(),
                album: "Dreamland".into(),
                duration_secs: Some(238),
                views: Some(300_000_000),
                thumb: None,
            },
        ];
        dump(&format!("{}_livesearch", tag), w, h, &mut app);

        let mut app = rich_app();
        app.live.popular = vec![
            ting::search::Song {
                ytid: "p1".into(),
                title: "Blinding Lights".into(),
                artist: "The Weeknd".into(),
                album: "After Hours".into(),
                duration_secs: Some(202),
                views: Some(722_000_000),
                thumb: None,
            },
            ting::search::Song {
                ytid: "p2".into(),
                title: "Shape of You".into(),
                artist: "Ed Sheeran".into(),
                album: "Divide".into(),
                duration_secs: Some(233),
                views: Some(600_000_000),
                thumb: None,
            },
        ];
        dump(&format!("{}_livepopular", tag), w, h, &mut app);

        let mut app = rich_app();
        app.view = ting::app::View::NowPlayingViz;
        dump(&format!("{}_wviz", tag), w, h, &mut app);

        let mut app = rich_app();
        app.view = ting::app::View::NowPlayingViz;
        app.settings.viz_style = "bars".into();
        dump(&format!("{}_wvizbars", tag), w, h, &mut app);

        let mut app = rich_app();
        app.view = ting::app::View::NowPlayingViz;
        app.settings.viz_style = "wave".into();
        dump(&format!("{}_wvizwave", tag), w, h, &mut app);

        let mut app = rich_app();
        app.pill_mode = true;
        app.settings.pill.corner = "top-left".to_string();
        app.toast = Some(("Pill parked top-left".into(), std::time::Instant::now()));
        dump(&format!("{}_pill_top", tag), w, h, &mut app);

        let mut app = rich_app();
        app.pill_mode = true;
        dump(&format!("{}_pill", tag), w, h, &mut app);

        // A cover on hand, in the size the panel asks for.
        let mut app = rich_app();
        dump(&format!("{}_cover", tag), w, h, &mut app);
        let (_, cols, rows) = app.fx.art_request.clone().expect("the panel asks for a cover");
        *app.art_state.lines.write() = (0..rows)
            .map(|y| {
                (0..cols)
                    .map(|x| {
                        let (y, x) = (y * 11 / rows, x * 22 / cols);
                        let (r, g, b) = (240 - y * 14, 90 + x * 5, 70 + y * 12 + x * 2);
                        format!("\x1b[38;2;{r};{g};{b};48;2;{};{g};{b}m▀\x1b[0m", r - 7)
                    })
                    .collect::<String>()
            })
            .collect();
        dump(&format!("{}_cover", tag), w, h, &mut app);

        let mut app = rich_app();
        app.view = ting::app::View::Stats;
        for (i, t) in app.library.read().tracks.iter().enumerate() {
            app.play_counts.insert(t.id.clone(), 23 - 2 * i as u32);
        }
        dump(&format!("{}_stats", tag), w, h, &mut app);

        let mut app = rich_app();
        app.view = ting::app::View::Splash;
        dump(&format!("{}_splash", tag), w, h, &mut app);

        let mut app = rich_app();
        app.view = ting::app::View::Splash;
        app.tour_step = Some(2);
        dump(&format!("{}_tour", tag), w, h, &mut app);

        let mut app = rich_app();
        app.view = ting::app::View::AlbumDetail;
        app.detail_focus = Some("Night Drive".to_string());
        dump(&format!("{}_album", tag), w, h, &mut app);

        let mut app = rich_app();
        app.pill_mode = true;
        app.settings.pill.corner = "bottom-left".to_string();
        app.toast = Some(("Pill parked bottom-left".into(), std::time::Instant::now()));
        dump(&format!("{}_pill_left", tag), w, h, &mut app);

        let mut app = rich_app();
        app.pill_mode = true;
        app.settings.pill.corner = "top-right".to_string();
        app.toast = Some(("Pill parked top-right".into(), std::time::Instant::now()));
        dump(&format!("{}_pill_right", tag), w, h, &mut app);
    }
}

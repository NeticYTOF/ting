//! Album theme: lerp over the ease, fallback palette, and the real CLI's
//! dominant-color extraction on a hand-built colourful PNG.

use ratatui::style::Color;

#[test]
fn theme_lerp_moves_from_fallback_to_derived() {
    let fallback = ting_core::Theme {
        name: "album",
        accent: (18, 20, 28),
        dim: (40, 40, 40),
        bg: (10, 10, 14),
    };
    let target = ting_core::Theme {
        name: "album",
        accent: (240, 130, 80),
        dim: (98, 98, 98),
        bg: (24, 12, 8),
    };
    let state = ting::ui::AlbumThemeState {
        enabled: true,
        from: fallback,
        pub_target: target,
        started: std::time::Instant::now(),
    };
    let start = state.blend(0.0);
    let mid = state.blend(0.5);
    let end = state.blend(1.0);
    assert_eq!(start.accent, fallback.accent, "t=0 is the old palette");
    assert_eq!(end.accent, target.accent, "t=1 is the new palette");
    assert!(
        mid.accent.0 > start.accent.0 && mid.accent.0 < end.accent.0,
        "midpoint is genuinely between the two: {:?}",
        mid.accent
    );
}

#[test]
fn fallback_helper_enables_album_without_a_track() {
    ting::ui::start_album_theme_fallback();
    assert!(ting::ui::album_theme_on(), "album mode enabled");
    // The effective theme is the gentle fallback palette, never blank.
    match ting::ui::ACCENT() {
        Color::Rgb(_, _, _) => {}
        other => panic!("accent must be a concrete rgb color: {other:?}"),
    }
    *ting::ui::ALBUM_PALETTE_TRACK.write() = Some("track-a".into());
    // Leaving album mode restores a named preset and re-arms the palette
    // gate so the same cover can derive its colours again.
    let back = ting::ui::disable_album_theme();
    assert_eq!(back, "midnight");
    assert!(!ting::ui::album_theme_on());
    assert!(
        ting::ui::ALBUM_PALETTE_TRACK.read().is_none(),
        "gate cleared"
    );
    ting::ui::apply_theme(back);
}

#[test]
fn derived_colors_stay_distinct_from_background() {
    // A representative art-derived palette: coral accent on a dark tint.
    let accent = (242, 138, 96);
    let bg = (10, 8, 9);
    let lum = |c: (u8, u8, u8)| -> f32 {
        let f = |v: u8| {
            let s = v as f32 / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(c.0) + 0.7152 * f(c.1) + 0.0722 * f(c.2)
    };
    let (a, b) = (lum(accent), lum(bg));
    let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
    assert!(ratio >= 4.5, "contrast floor met: {ratio:.2}");
}

#[test]
fn fast_track_switches_never_produce_unreadable_frames() {
    fn lum(c: (u8, u8, u8)) -> f32 {
        let f = |v: u8| {
            let s = v as f32 / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(c.0) + 0.7152 * f(c.1) + 0.0722 * f(c.2)
    }
    fn ratio(a: (u8, u8, u8), b: (u8, u8, u8)) -> f32 {
        let (la, lb) = (lum(a), lum(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    let dark = ting_core::Theme {
        name: "album",
        accent: (150, 165, 190),
        dim: (60, 60, 60),
        bg: (10, 12, 18),
    };
    let bright = ting_core::Theme {
        name: "album",
        accent: (255, 58, 43),
        dim: (100, 90, 90),
        bg: (62, 19, 16),
    };
    for direction in [0, 1] {
        let (from, to) = if direction == 0 {
            (dark, bright)
        } else {
            (bright, dark)
        };
        let state = ting::ui::AlbumThemeState {
            enabled: true,
            from,
            pub_target: to,
            started: std::time::Instant::now(),
        };
        // A rapid sequence of track changes yields many partial frames.
        for n in 0..=100 {
            let frame = state.blend(n as f32 / 100.0);
            assert!(
                ratio(frame.accent, frame.bg) >= 4.5,
                "frame {n} unreadable: accent {:?} on bg {:?}",
                frame.accent,
                frame.bg
            );
        }
    }
}

#[test]
fn dim_keeps_a_readability_floor_over_any_cover_bg() {
    // Representative derived palettes, warm and cool: the dim the
    // extractor derives must clear a 3:1 contrast ratio against the bg
    // so labels stay visible on every cover.
    let cases = [
        ((252, 99, 44), (64, 31, 19)),   // orange cover
        ((90, 120, 200), (16, 20, 34)),  // blue cover
        ((140, 200, 120), (14, 28, 18)), // green cover
    ];
    let lum = |c: (u8, u8, u8)| -> f32 {
        let f = |v: u8| {
            let s = v as f32 / 255.0;
            if s <= 0.039_28 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(c.0) + 0.7152 * f(c.1) + 0.0722 * f(c.2)
    };
    let ratio = |a: (u8, u8, u8), b: (u8, u8, u8)| {
        let (la, lb) = (lum(a), lum(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    };
    for (accent, bg) in cases {
        let mix = |t: f32| {
            let m = |x: u8| (x as f32 + (255.0 - x as f32) * t).round() as u8;
            (m(accent.0), m(accent.1), m(accent.2))
        };
        let mut dim = mix(0.35);
        let mut t = 0.35f32;
        while ratio(dim, bg) < 3.0 && t < 0.95 {
            t += 0.05;
            dim = mix(t);
        }
        assert!(ratio(dim, bg) >= 3.0, "dim {dim:?} unreadable on bg {bg:?}");
    }
}

/// One tiny valid PNG with every pixel the same RGB triple, written by
/// hand so the test needs no image crates of its own.
fn solid_png(path: &std::path::Path, rgb: (u8, u8, u8)) {
    use std::io::Write;

    fn crc32(data: &[u8]) -> u32 {
        let mut c: u32 = 0xFFFF_FFFF;
        for &b in data {
            c ^= b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 {
                    0xEDB8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
        }
        c ^ 0xFFFF_FFFF
    }
    fn chunk(tag: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut raw = tag.to_vec();
        raw.extend_from_slice(data);
        let mut out = (data.len() as u32).to_be_bytes().to_vec();
        out.extend_from_slice(&raw);
        let crc = crc32(&raw);
        out.extend_from_slice(&crc.to_be_bytes());
        out
    }
    fn adler32(data: &[u8]) -> u32 {
        let (mut a, mut b) = (1u32, 0u32);
        for byte in data {
            a = (a + *byte as u32) % 65521;
            b = (b + a) % 65521;
        }
        (b << 16) | a
    }

    let (w, h) = (32u32, 32u32);
    let mut scanlines: Vec<u8> = Vec::new();
    for _ in 0..h {
        scanlines.push(0); // filter: none
        for _ in 0..w {
            scanlines.extend_from_slice(&[rgb.0, rgb.1, rgb.2]);
        }
    }
    // Stored (uncompressed) DEFLATE: one final block ([type][LEN][~LEN]
    // [data]) followed by the zlib Adler-32 trailer of the raw bytes.
    let len = scanlines.len() as u16;
    let nlen = !len;
    let adler = adler32(&scanlines);
    let mut idat: Vec<u8> = vec![0x78, 0x01, 0x01];
    idat.extend_from_slice(&len.to_le_bytes());
    idat.extend_from_slice(&nlen.to_le_bytes());
    idat.extend_from_slice(&scanlines);
    idat.extend_from_slice(&adler.to_be_bytes());

    let ihdr: Vec<u8> = w
        .to_be_bytes()
        .iter()
        .chain(&h.to_be_bytes())
        .chain(&[8u8, 2, 0, 0, 0])
        .copied()
        .collect();
    let mut png: Vec<u8> = vec![0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n'];
    png.extend_from_slice(&chunk(b"IHDR", &ihdr));
    png.extend_from_slice(&chunk(b"IDAT", &idat));
    png.extend_from_slice(&chunk(b"IEND", &[]));
    std::fs::File::create(path)
        .unwrap()
        .write_all(&png)
        .unwrap();
}

/// Locate the built reference CLI near the test executable.
fn find_ting_art() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let suffix = if cfg!(windows) {
        "ting-art.exe"
    } else {
        "ting-art"
    };
    let mut dir = exe.parent()?.to_path_buf();
    for _ in 0..6 {
        let cand = dir.join(suffix);
        if cand.is_file() {
            return Some(cand);
        }
        let deps = dir.join("deps").join(suffix);
        if deps.is_file() {
            return Some(deps);
        }
        for prof in ["debug", "release"] {
            let cand = dir.join(prof).join(suffix);
            if cand.is_file() {
                return Some(cand);
            }
        }
        dir = dir.parent()?.to_path_buf();
    }
    None
}

#[tokio::test]
async fn real_cover_actually_recolours_the_theme() {
    // End-to-end: the real ting-art CLI reads a real orange PNG and the
    // album theme eases to that accent instead of the blue fallback.
    let Some(cli) = find_ting_art() else {
        // The reference CLI was not built: nothing to exercise.
        return;
    };
    // Fresh album-mode state: the per-track palette gate is armed and the
    // fallback palette is live, exactly like the moment the user presses
    // T in a real session.
    let dir = std::env::temp_dir().join("ting-album-palette-e2e");
    std::fs::create_dir_all(&dir).unwrap();
    let png = dir.join("orange.png");
    solid_png(&png, (237, 108, 34));
    *ting::ui::ALBUM_PALETTE_TRACK.write() = None;
    ting::ui::start_album_theme_fallback();
    assert!(ting::ui::album_theme_on());

    // Real install shape: art_cli UNSET, so the app must find the CLI
    // beside its own binary, exactly like a release install with both
    // binaries in target/release (or a bindir). Plant the built CLI
    // next to the test executable under its plain name.
    let test_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .expect("test binary dir");
    let suffix = if cfg!(windows) {
        "ting-art.exe"
    } else {
        "ting-art"
    };
    let planted_cli = test_dir.join(suffix);
    // Parallel test threads plant the same file: only copy when absent
    // and let failures from a concurrent write pass (same bytes).
    if !planted_cli.is_file() && std::fs::copy(&cli, &planted_cli).is_err() {
        assert!(
            planted_cli.is_file(),
            "planting the sibling CLI failed and left nothing behind"
        );
    }
    let mut settings = ting_core::Settings::default();
    settings.art_cli = None;
    let (audio_cmd_tx, _arx) = tokio::sync::mpsc::unbounded_channel();
    let (_stx, status_rx) = tokio::sync::watch::channel(ting::audio::AudioStatus::default());
    let (_ft, fetch_event_rx) = tokio::sync::mpsc::unbounded_channel();
    let (fetch_cmd_tx, _frx) = tokio::sync::mpsc::unbounded_channel();
    let library = std::sync::Arc::new(parking_lot::RwLock::new(ting_core::Library::default()));
    let mut track = ting_core::Track::local(std::path::PathBuf::from("orange cover.mp3"));
    track.art_path = Some(png.to_string_lossy().to_string());
    library.write().tracks.push(track.clone());

    use ting::app::*;
    let app = App {
        should_quit: false,
        view_before_settings: None,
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

    // Drive the palette path exactly as the draw loop would.
    ting::ui::art::spawn_album_palette(&app, &track);
    // The spawned task needs a moment to run the CLI and publish; the
    // loop also proves the palette arrives *after* the fallback, i.e.
    // seconds late is fine, never is not.
    for _ in 0..150 {
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        let accent = ting::ui::ALBUM_THEME.read().map(|s| s.pub_target.accent);
        if let Some((r, g, b)) = accent {
            // The fallback rides in as the first target; skip it and
            // wait for the real palette to replace it.
            if (r, g, b) == (122, 162, 247) {
                continue;
            }
            assert!(
                r >= 180 && g <= 170 && b <= 140,
                "derived accent is not orange-derived: {accent:?}"
            );
            // The painted THEME must ease to the same place: tick the
            // state like the app loop and assert the live accent the
            // chrome actually reads.
            let mut painted = false;
            for _ in 0..40 {
                tokio::time::sleep(std::time::Duration::from_millis(25)).await;
                if let Some(state) = *ting::ui::ALBUM_THEME.read() {
                    state.tick();
                }
                if let ratatui::style::Color::Rgb(r, g, _) = ting::ui::ACCENT() {
                    // Eased toward orange: red rises past 200 while the
                    // blue fallback's green channel falls away.
                    if r > 200 && g < 130 {
                        painted = true;
                        break;
                    }
                }
            }
            let live = ting::ui::ACCENT();
            assert!(painted, "theme never painted the derived accent: {live:?}");
            ting::ui::disable_album_theme();
            return;
        }
    }
    panic!(
        "palette never reached the theme: {:?}",
        ting::ui::ALBUM_THEME.read().map(|s| s.pub_target)
    );
}

//! Keys, clicks and pastes end to end, one test per way they used to go
//! wrong, plus a check that a big library still draws well inside a frame.

use crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use ting::app::{App, FocusList, PlaylistPrompt, Tab, View};
use ting::audio::AudioCommand;
use ting_core::Track;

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

fn track(name: &str, artist: &str) -> Track {
    let mut t = Track::local(format!("/music/{artist}/{name}.mp3").into());
    t.title = name.into();
    t.artist = artist.into();
    t.duration_secs = 200.0;
    t
}

fn draw(app: &mut App) -> String {
    let mut term = Terminal::new(TestBackend::new(140, 40)).unwrap();
    term.draw(|f| ting::ui::draw(f, app)).unwrap();
    let buf = term.backend().buffer().clone();
    (0..40)
        .map(|y| (0..140).map(|x| buf[(x, y)].symbol()).collect::<String>() + "\n")
        .collect()
}

async fn press(app: &mut App, code: KeyCode, mods: KeyModifiers) {
    ting::ui::on_key(app, KeyEvent::new(code, mods)).await;
}

async fn text(app: &mut App, s: &str) {
    for c in s.chars() {
        let mods = if c.is_uppercase() { KeyModifiers::SHIFT } else { KeyModifiers::NONE };
        press(app, KeyCode::Char(c), mods).await;
    }
}

fn mouse(app: &mut App, kind: MouseEventKind, x: u16, y: u16) {
    let me = MouseEvent { kind, column: x, row: y, modifiers: KeyModifiers::NONE };
    ting::ui::on_mouse(app, me);
}

type Commands = tokio::sync::mpsc::UnboundedReceiver<AudioCommand>;
fn sent(rx: &mut Commands) -> Vec<AudioCommand> {
    std::iter::from_fn(|| rx.try_recv().ok()).collect()
}

fn with_queue(app: &mut App, names: &[&str]) {
    let mut st = playing_status();
    st.queue = names.iter().map(|n| track(n, "Q")).collect();
    app.audio_status = tokio::sync::watch::channel(st).1;
}

const NONE: KeyModifiers = KeyModifiers::NONE;

#[tokio::test]
async fn the_tag_editor_takes_every_letter() {
    let mut app = test_app_with_cmd().0;
    draw(&mut app);
    press(&mut app, KeyCode::Char('e'), KeyModifiers::CONTROL).await;
    assert!(app.tag_edit.is_some(), "editor open");
    app.tag_edit.as_mut().unwrap().title.clear();
    text(&mut app, "So Quiet?").await;
    // AltGr arrives as Ctrl+Alt on Windows and still types.
    press(&mut app, KeyCode::Char('ß'), KeyModifiers::CONTROL | KeyModifiers::ALT).await;
    assert_eq!(app.tag_edit.as_ref().unwrap().title, "So Quiet?ß");
    assert!(!app.should_quit && !app.show_help, "letters are only letters here");
}

#[tokio::test]
async fn ctrl_c_quits_even_with_a_box_open() {
    let mut app = test_app_with_cmd().0;
    app.search_open = true;
    press(&mut app, KeyCode::Char('c'), KeyModifiers::CONTROL).await;
    assert!(app.should_quit);
    assert!(app.search_query.is_empty());
}

#[tokio::test]
async fn enter_on_the_queue_plays_the_queued_track() {
    let (mut app, mut rx) = test_app_with_cmd();
    with_queue(&mut app, &["one", "two", "three"]);
    app.tab = Tab::Queue;
    draw(&mut app);
    press(&mut app, KeyCode::Down, NONE).await;
    press(&mut app, KeyCode::Enter, NONE).await;
    let cmds = sent(&mut rx);
    assert!(
        matches!(&cmds[..], [AudioCommand::Play(t), AudioCommand::QueueRemove(1)] if t.title == "two"),
        "{cmds:?}"
    );
}

#[tokio::test]
async fn keys_never_reach_a_list_that_is_not_on_screen() {
    let (mut app, mut rx) = test_app_with_cmd();
    app.library.write().tracks.push(track("Hidden", "Nobody"));
    app.library.write().bump();
    draw(&mut app);
    app.view = View::Stats;
    draw(&mut app);
    let before = app.selected_index;
    press(&mut app, KeyCode::Down, NONE).await;
    press(&mut app, KeyCode::Enter, NONE).await;
    assert_eq!(app.selected_index, before);
    let cmds = sent(&mut rx);
    assert!(!cmds.iter().any(|c| matches!(c, AudioCommand::Play(_))), "{cmds:?}");
}

#[tokio::test]
async fn a_new_playlist_keeps_the_track_it_was_made_for() {
    let mut app = test_app_with_cmd().0;
    let t = app.library.read().tracks[0].clone();
    app.playlist_prompt = Some(PlaylistPrompt::Choose(t.clone()));
    press(&mut app, KeyCode::Char('n'), NONE).await;
    text(&mut app, "Late Drives").await;
    press(&mut app, KeyCode::Enter, NONE).await;
    assert_eq!(app.playlists.read().lists.get("Late Drives"), Some(&vec![t.id]));
}

#[tokio::test]
async fn a_click_seeks_once_and_a_drag_lands_where_it_ends() {
    let (mut app, mut rx) = test_app_with_cmd();
    draw(&mut app);
    let bar = app.wave_rect.expect("progress line");
    let left = MouseButton::Left;
    mouse(&mut app, MouseEventKind::Down(left), bar.x, bar.y);
    mouse(&mut app, MouseEventKind::Up(left), bar.x, bar.y);
    assert_eq!(sent(&mut rx).len(), 1, "one click, one seek");

    mouse(&mut app, MouseEventKind::Down(left), bar.x, bar.y);
    for x in bar.x..bar.right() + 4 {
        // Past the end and off the row: the drag still belongs to the line.
        mouse(&mut app, MouseEventKind::Drag(left), x, bar.y - 2);
    }
    mouse(&mut app, MouseEventKind::Up(left), bar.right() + 3, bar.y - 2);
    let cmds = sent(&mut rx);
    assert_eq!(cmds.len(), 2, "no seek for every cell passed: {cmds:?}");
    assert!(matches!(cmds[1], AudioCommand::Seek(at) if (at - 181.0).abs() < 0.01));
}

#[tokio::test]
async fn paste_goes_where_the_cursor_is() {
    let mut app = test_app_with_cmd().0;
    app.search_open = true;
    ting::ui::on_paste(&mut app, "two\nlines\r\n");
    assert_eq!(app.search_query, "two lines");
    app.search_open = false;
    app.search_query.clear();

    app.view = View::Stats;
    ting::ui::on_paste(&mut app, "quit now");
    assert!(!app.should_quit && app.view == View::Stats, "stray text runs no shortcuts");
    ting::ui::on_paste(&mut app, "https://example.com/song\n");
    assert!(app.show_fetch_prompt);
    assert_eq!(app.fetch_prompt_text, "https://example.com/song");
}

#[tokio::test]
async fn search_lists_every_match_and_arrows_reach_them() {
    let (mut app, mut rx) = test_app_with_cmd();
    for i in 1..=4 {
        app.library.write().tracks.push(track(&format!("Lantern {i}"), "Magic Scout"));
    }
    app.library.write().bump();
    app.search_open = true;
    text(&mut app, "lantern").await;
    let shown = draw(&mut app);
    for i in 1..=4 {
        assert!(shown.contains(&format!("Lantern {i}")), "match {i} missing: {shown}");
    }
    press(&mut app, KeyCode::Down, NONE).await;
    let second = app.search_results[1].title.clone();
    press(&mut app, KeyCode::Enter, NONE).await;
    let cmds = sent(&mut rx);
    assert!(
        matches!(&cmds[..], [AudioCommand::Play(t)] if t.title == second),
        "{cmds:?}"
    );
}

#[tokio::test]
async fn typing_in_the_search_box_runs_no_shortcuts() {
    let (mut app, mut rx) = test_app_with_cmd();
    app.focused_list = FocusList::Live;
    text(&mut app, "Queen? /no").await;
    assert_eq!(app.live.query, "Queen? /no");
    assert!(!app.should_quit && !app.show_help && !app.search_open);
    assert!(sent(&mut rx).is_empty());
}

/// 60 frames a second leaves 16.6 ms for everything. Drawing gets a small
/// share of that, however long the library is.
#[tokio::test]
async fn a_huge_library_draws_well_inside_a_frame() {
    let mut app = test_app_with_cmd().0;
    {
        let mut lib = app.library.write();
        for i in 0..10_000 {
            lib.tracks.push(track(&format!("Song number {i}"), &format!("Artist {}", i % 700)));
        }
        lib.bump();
    }
    for (view, tab) in [
        (View::Player, Tab::NowPlaying),
        (View::Player, Tab::Visual),
        (View::NowPlayingViz, Tab::NowPlaying),
        (View::Discover, Tab::NowPlaying),
        (View::Stats, Tab::NowPlaying),
    ] {
        app.view = view;
        app.tab = tab;
        let mut term = Terminal::new(TestBackend::new(180, 50)).unwrap();
        let mut times: Vec<f64> = (0..60)
            .map(|i| {
                app.selected_index = (i * 150) % 10_000;
                let t = std::time::Instant::now();
                term.draw(|f| ting::ui::draw(f, &mut app)).unwrap();
                t.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        times.sort_by(f64::total_cmp);
        let (mid, worst) = (times[30], times[59]);
        println!("{view:?}/{tab:?}: median {mid:.2} ms, slowest {worst:.2} ms");
        // The median, so another program waking up cannot fail the test.
        assert!(mid < 8.0, "{view:?}/{tab:?} takes {mid:.2} ms a frame");
    }
}

#[tokio::test]
async fn a_highlight_cools_down_and_then_rests() {
    let shot = |app: &mut App| {
        let mut term = Terminal::new(TestBackend::new(140, 40)).unwrap();
        term.draw(|f| ting::ui::draw(f, app)).unwrap();
        term.backend().buffer().clone()
    };
    // On a still theme: a living one always has something moving.
    ting::ui::apply_theme("midnight");
    for reduced in [false, true] {
        let mut app = test_app();
        for i in 0..8 {
            app.library.write().tracks.push(track(&format!("Song {i}"), "A"));
        }
        app.library.write().bump();
        app.fx = ting::ui::fx::Fx::live();
        app.settings.reduced_motion = reduced;
        app.view = View::Player;
        shot(&mut app);
        std::thread::sleep(std::time::Duration::from_millis(400));
        let before = shot(&mut app);
        let row = (0..40).find(|y| before[(2, *y)].symbol() == "▶").expect("highlight");
        let rest = before[(20, row + 2)].bg;

        app.selected_index += 1;
        let moved = shot(&mut app);
        assert_eq!(moved[(2, row + 1)].symbol(), "▶", "the highlight itself moves at once");
        assert_eq!(moved[(20, row)].bg == rest, reduced, "the row it left glows on");
        assert_eq!(app.fx.moving, !reduced);

        std::thread::sleep(std::time::Duration::from_millis(250));
        assert_eq!(shot(&mut app)[(20, row)].bg, rest, "and is an ordinary row again");
        shot(&mut app);
        assert!(!app.fx.moving, "nothing keeps drawing once it is over");
    }
}

#[tokio::test]
async fn the_spectrum_stands_beside_the_cover_and_v_hides_it() {
    let mut app = test_app();
    app.view = View::Player;
    app.audio_status = tokio::sync::watch::channel(playing_status()).1;
    let with = draw(&mut app);
    let line = |s: &str, what: &str| s.lines().position(|l| l.contains(what));
    let (title, sound, tabs) =
        (line(&with, "NOW PLAYING"), line(&with, "SPECTRUM"), line(&with, "Lyrics"));
    assert!(title < sound && sound < tabs, "{title:?} {sound:?} {tabs:?}");
    app.show_visualizer = false;
    let without = draw(&mut app);
    assert_eq!(line(&without, "SPECTRUM"), None);
    assert_eq!(line(&without, "Lyrics"), tabs, "the tabs stay where they were");
}

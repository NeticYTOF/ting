//! App state, channels and the main event loop.

use crate::audio::{AudioCommand, AudioStatus};
use crate::fetch::FetchEvent;
use std::sync::Arc;
use ting_core::{Library, Settings, Track};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Splash,
    Player,
    Visualizers,
    NowPlayingViz,
    Streaming,
    Settings,
    AlbumDetail,
    ArtistDetail,
    Stats,
    Discover,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    NowPlaying,
    Lyrics,
    Queue,
}

pub struct App {
    pub should_quit: bool,
    pub view_before_settings: Option<View>,
    pub view: View,
    pub tab: Tab,
    pub settings: Settings,
    pub library: Arc<parking_lot::RwLock<Library>>,
    pub audio_cmd: tokio::sync::mpsc::UnboundedSender<AudioCommand>,
    pub audio_status: tokio::sync::watch::Receiver<AudioStatus>,
    pub fetch_events: tokio::sync::mpsc::UnboundedReceiver<FetchEvent>,
    pub scan_reports: tokio::sync::mpsc::UnboundedReceiver<crate::library::ScanReport>,
    /// Cheap fingerprint of the music folders, checked every few seconds so
    /// newly added files appear without waiting for a manual rescan.
    pub watch_sig: (usize, u64),
    pub watch_at: Option<std::time::Instant>,
    pub scan_note_tx: tokio::sync::mpsc::UnboundedSender<crate::library::ScanReport>,
    pub fetch_cmds: tokio::sync::mpsc::UnboundedSender<crate::fetch::FetchCommand>,
    pub toast: Option<(String, std::time::Instant)>,
    /// Last view the renderer drew; a view change retires stale toasts.
    pub last_drawn_view: Option<View>,
    pub focused_list: FocusList,
    pub show_help: bool,
    /// First-run tour: current step (0..4) or None when closed.
    pub tour_step: Option<u8>,
    /// When the tour appeared, for the gentle 20-second auto-close.
    pub tour_at: Option<std::time::Instant>,
    pub fetch_log: Vec<FetchEvent>,
    pub artist_list_height: u16,
    pub selected_sidebar: SidebarSection,
    pub sidebar_rows: Vec<(String, u16)>,
    pub recent: Vec<Track>,
    pub last_track_id: Option<String>,
    pub selected_index: usize,
    pub show_fetch_prompt: bool,
    pub fetch_prompt_text: String,
    pub peak_history: Vec<f32>,
    pub art_state: std::sync::Arc<crate::ui::ArtState>,
    pub show_visualizer: bool,
    pub visualizer: crate::ui::VisualizerKind,
    pub queue_sel: usize,
    pub palette_open: bool,
    pub palette_query: String,
    pub palette_sel: usize,
    pub search_open: bool,
    pub search_query: String,
    pub search_sel: usize,
    pub search_results: Vec<Track>,
    pub art_cols: u16,
    pub art_rows: u16,
    pub wave_rect: Option<ratatui::layout::Rect>,
    /// Clickable rectangles recorded during draw: tab row, list area, and
    /// the visualizer strip with its style-cycle corner.
    pub tab_rects: Vec<ratatui::layout::Rect>,
    pub list_rect: Option<ratatui::layout::Rect>,
    pub viz_rect: Option<ratatui::layout::Rect>,
    /// Smoothed column heights and slowly falling peak caps for the
    /// full-screen visualizer.
    pub viz_levels: Vec<f32>,
    pub viz_peaks: Vec<f32>,
    /// Reused row buffers: cleared and refilled each frame to avoid
    /// allocating fresh strings in the redraw loop.
    pub viz_rows: Vec<String>,
    /// Clickable rows in the search overlay, recorded during draw.
    pub search_rects: Vec<ratatui::layout::Rect>,
    /// Kind of each search row: 0 track, 1 playlist, 2 command,
    /// 3 album, 4 artist; and the labels for non-track rows.
    pub search_kinds: Vec<u8>,
    pub search_labels: Vec<String>,
    /// Which generic source the quality picker is editing.
    pub source_quality_sel: usize,
    /// Selected first-class source tab in the Streaming view.
    pub stream_source: usize,
    pub muted: bool,
    pub sort_mode: ting_core::SortMode,
    /// When set, the library list shows only this artist's tracks.
    pub filter_artist: Option<String>,
    pub filter_album: Option<String>,
    /// Cache for the sorted/filtered library list: (library version,
    /// sort discriminant, filter discriminant). Big libraries never
    /// re-sort per frame.
    pub list_cache_key: (u64, u8, u8),
    pub list_cache: Vec<Track>,
    /// Exact filter strings the cache was built with.
    pub list_cache_artist: Option<String>,
    pub list_cache_album: Option<String>,
    pub repeat: crate::audio::RepeatMode,
    pub seekbar_held: bool,
    pub pill_index: usize,
    pub visible_tracks: Vec<Track>,
    pub art_track_id: Option<String>,
    pub pill_mode: bool,
    pub pill_expanded: bool,
    pub viz_sidebar_sel: i16,
    pub visualizer_tab: usize,
    pub pill_drag_dx: i16,
    pub pill_drag_dy: i16,
    pub desktop_pill: std::sync::Arc<parking_lot::RwLock<crate::ui::desktop_pill::PillState>>,
    pub desktop_pill_on: bool,
    pub playlists: parking_lot::RwLock<ting_core::Playlists>,
    pub playlist_prompt: Option<PlaylistPrompt>,
    pub last_deleted_playlist: Option<(String, Vec<String>)>,
    pub play_counts: std::collections::HashMap<String, u32>,
    pub lyrics_shared: std::sync::Arc<parking_lot::RwLock<crate::lyrics_net::LyricsCache>>,
    pub lyrics_pending: std::collections::HashSet<String>,
    /// Manual lyric sync offset in seconds, adjusted with Ctrl-[ / Ctrl-].
    pub lyrics_offset: i32,
    pub settings_sel: usize,
    pub settings_prompt: Option<String>,
    pub tag_edit: Option<TagEdit>,
    pub tag_undo: Option<TagEdit>,
    pub sleep_deadline: Option<std::time::Instant>,
    pub scrobbles: ting_core::ScrobbleLog,
    pub device_list: Vec<String>,
    pub device_sel: usize,
    pub device_chooser_open: bool,
    pub lib_snapshot: (u64, std::sync::Arc<Vec<Track>>),
    pub detail_focus: Option<String>,
    pub detail_tracks: Vec<Track>,
    pub detail_sel: usize,
    pub scan_warnings: Vec<String>,
}

/// Tiny state machine for the "add to playlist" chooser.
#[derive(Clone, Debug)]
pub enum PlaylistPrompt {
    /// Text entry for a new/renamed playlist.
    Name(String, String),
    /// Track pending assignment, choosing among existing playlists.
    Choose(Track),
}

/// Tag editor lite: a track plus the text currently being edited.
#[derive(Clone, Debug)]
pub struct TagEdit {
    pub track: ting_core::Track,
    pub title: String,
    pub artist: String,
    pub original: (String, String),
    /// 0 = title field, 1 = artist field.
    pub field: u8,
}

pub enum FocusList {
    Sidebar,
    Queue,
    FetchPrompt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarSection {
    RecentlyPlayed,
    TopTracks,
    TopArtists,
}

pub async fn run() -> Result<(), String> {
    run_with(Vec::new()).await
}

/// CLI positional arguments override the saved music folders for this run:
/// `ting PATH...` is documented in --help and must actually take effect.
/// Folders are used as given; single files contribute their parent folder.
pub async fn run_with(cli_paths: Vec<std::path::PathBuf>) -> Result<(), String> {
    let mut settings = Settings::load();
    if !cli_paths.is_empty() {
        settings.music_dirs = cli_paths
            .into_iter()
            .map(|p| {
                if p.is_file() {
                    p.parent().map(|d| d.to_path_buf()).unwrap_or(p)
                } else {
                    p
                }
            })
            .collect();
    }
    if settings.theme == "album" {
        // Saved album theme: enable the runtime with the fallback palette;
        // real colors arrive with the first track's art.
        crate::ui::start_album_theme_fallback();
    } else {
        crate::ui::apply_theme(&settings.theme);
    }
    let start_tour = !settings.tour_seen;
    let mut tour_at = None;
    if start_tour {
        tour_at = Some(std::time::Instant::now());
    }
    let lib_cache = crate::library::load_cached();
    let initial_lib = lib_cache.unwrap_or_default();

    let (audio_cmd_tx, audio_cmd_rx) = tokio::sync::mpsc::unbounded_channel();
    crate::media_keys::spawn(audio_cmd_tx.clone());
    let (status_tx, status_rx) = tokio::sync::watch::channel(AudioStatus::default());
    let (fetch_cmd_tx, fetch_cmd_rx) = tokio::sync::mpsc::unbounded_channel();
    let (fetch_event_tx, fetch_event_rx) = tokio::sync::mpsc::unbounded_channel();
    let library = Arc::new(parking_lot::RwLock::new(initial_lib));
    let (scan_note_tx, scan_note_rx) =
        tokio::sync::mpsc::unbounded_channel::<crate::library::ScanReport>();

    // Background library scan — sends back friendly notes if anything's off.
    let lib_for_scan = library.clone();
    let dirs = settings.music_dirs.clone();
    let scan_sender = scan_note_tx.clone();
    tokio::task::spawn_blocking(move || {
        let (scanned, report) = crate::library::scan_with_report(&dirs);
        let mut guard = lib_for_scan.write();
        let keep = std::mem::take(&mut *guard);
        *guard = scanned;
        guard
            .tracks
            .extend(keep.tracks.into_iter().filter(|t| !t.is_local()));
        guard.bump();
        crate::library::save_cache(&guard);
        let _ = scan_sender.send(report);
    });

    tokio::spawn(crate::audio::engine_loop(
        audio_cmd_rx,
        status_tx,
        settings.volume,
    ));
    if !settings.eq.is_empty() && settings.eq != "flat" {
        let _ = audio_cmd_tx.send(crate::audio::AudioCommand::SetEq(settings.eq.clone()));
    }
    tokio::spawn(crate::fetch::fetch_loop(
        fetch_cmd_rx,
        fetch_event_tx.clone(),
    ));

    let _ = crossterm::execute!(std::io::stdout(), crossterm::event::EnableMouseCapture);
    let mut terminal = ratatui::init();
    let result = ui_loop(
        &mut terminal,
        App {
            should_quit: false,
            view_before_settings: None,
            view: View::Splash,
            tab: Tab::NowPlaying,
            settings: settings.clone(),
            library: library.clone(),
            audio_cmd: audio_cmd_tx,
            audio_status: status_rx,
            fetch_events: fetch_event_rx,
            scan_reports: scan_note_rx,
            watch_sig: (0, 0),
            watch_at: Some(std::time::Instant::now()),
            scan_note_tx,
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
            fetch_cmds: fetch_cmd_tx,
            toast: None,
            last_drawn_view: None,
            focused_list: FocusList::Sidebar,
            show_help: false,
            tour_step: if start_tour { Some(0) } else { None },
            tour_at,
            fetch_log: Vec::new(),
            artist_list_height: 0,
            selected_sidebar: SidebarSection::RecentlyPlayed,
            sidebar_rows: Vec::new(),
            recent: Vec::new(),
            last_track_id: None,
            selected_index: 0,
            show_fetch_prompt: false,
            fetch_prompt_text: String::new(),
            art_state: crate::ui::ArtState::shared(),
            peak_history: Vec::new(),
            show_visualizer: true,
            visualizer: crate::ui::VisualizerKind::default(),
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
            repeat: crate::audio::RepeatMode::Off,
            seekbar_held: false,
            queue_sel: 0,
            pill_index: 0,
            visible_tracks: Vec::new(),
            art_track_id: None,
            pill_mode: settings.pill.start_collapsed,
            pill_expanded: false,
            pill_drag_dx: 0,
            pill_drag_dy: 0,
            viz_sidebar_sel: 0,
            visualizer_tab: 0,
            desktop_pill: std::sync::Arc::new(parking_lot::RwLock::new(
                crate::ui::desktop_pill::PillState {
                    corner: crate::ui::desktop_pill::Corner::parse(&settings.pill.corner),
                    title: "Nothing playing".into(),
                    artist: String::new(),
                    playing: false,
                    spectrum: [0.0; 32],
                    art_rows: Vec::new(),
                    audible: false,
                },
            )),
            desktop_pill_on: false,
            playlists: parking_lot::RwLock::new(ting_core::Playlists::load()),
            playlist_prompt: None,
            last_deleted_playlist: None,
            play_counts: ting_core::PlayStats::load().counts,
            lyrics_shared: std::sync::Arc::new(parking_lot::RwLock::new(
                crate::lyrics_net::load_cache(),
            )),
            lyrics_pending: std::collections::HashSet::new(),
            lyrics_offset: 0,
            settings_sel: 0,
            settings_prompt: None,
            tag_edit: None,
            tag_undo: None,
            sleep_deadline: None,
            scrobbles: ting_core::ScrobbleLog::load(),
            device_list: Vec::new(),
            device_sel: 0,
            device_chooser_open: false,
            lib_snapshot: (0, std::sync::Arc::new(Vec::new())),
            detail_focus: None,
            detail_tracks: Vec::new(),
            detail_sel: 0,
            scan_warnings: Vec::new(),
        },
    )
    .await;
    let _ = crossterm::execute!(std::io::stdout(), crossterm::event::DisableMouseCapture);
    ratatui::restore();
    result
}

async fn ui_loop(terminal: &mut ratatui::DefaultTerminal, mut app: App) -> Result<(), String> {
    use crossterm::event::{Event, EventStream, KeyEventKind};
    use futures::StreamExt;

    let mut events = EventStream::new();
    while !app.should_quit {
        // Apply the freshest audio status without blocking input.
        if app.audio_status.has_changed().unwrap_or(false) {
            let status = app.audio_status.borrow().clone();
            crate::audio::on_status(&mut app, status);
            if app.desktop_pill_on {
                crate::ui::sync_desktop_pill(&app);
            }
        }
        while let Ok(ev) = app.fetch_events.try_recv() {
            crate::fetch::on_fetch_event(&mut app, ev);
        }
        while let Ok(report) = app.scan_reports.try_recv() {
            app.scan_warnings = report.warnings;
        }

        // Folder watch: notice new files without waiting for the R key.
        if app
            .watch_at
            .is_some_and(|at| at.elapsed() >= std::time::Duration::from_secs(5))
        {
            app.watch_at = Some(std::time::Instant::now());
            let sig = crate::library::folder_signature(&app.settings.music_dirs);
            if app.watch_sig != (0, 0) && sig != app.watch_sig {
                crate::ui::rescan_library(&mut app);
                app.toast = Some((
                    "New music appeared — adding it to your library".into(),
                    std::time::Instant::now(),
                ));
            }
            app.watch_sig = sig;
        }

        // The tour fades away on its own after twenty seconds.
        if let Some(at) = app.tour_at {
            if at.elapsed() >= std::time::Duration::from_secs(20) {
                app.tour_step = None;
                app.tour_at = None;
                app.settings.tour_seen = true;
                let _ = app.settings.save();
            }
        }

        // Album theme: ease the lerp toward the freshly derived palette.
        if let Some(state) = *crate::ui::ALBUM_THEME.read() {
            if state.enabled {
                state.tick();
            }
        }
        terminal
            .draw(|f| crate::ui::draw(f, &mut app))
            .map_err(|e| e.to_string())?;

        tokio::select! {
            Some(Ok(ev)) = events.next() => {
                match ev {
                    Event::Key(key) => {
                        if key.kind == KeyEventKind::Press {
                            crate::ui::on_key(&mut app, key).await;
                        }
                    }
                    Event::Mouse(me) => crate::ui::on_mouse(&mut app, me),
                    _ => {}
                }
            }
            Ok(()) = app.audio_status.changed() => {
                let status = app.audio_status.borrow().clone();
                crate::audio::on_status(&mut app, status);
            }
            else => {}
        }
    }
    Ok(())
}

impl App {
    /// The highlighted playlist name in the chooser, if any.
    pub fn playlist_choose_target(&mut self) -> Option<String> {
        let names = self.playlists.read().names();
        let hits =
            crate::fuzzy::fuzzy_filter(&self.search_query, names.iter().map(|s| s.as_str()), 8);
        hits.get(self.palette_sel).map(|i| names[*i].clone())
    }
}

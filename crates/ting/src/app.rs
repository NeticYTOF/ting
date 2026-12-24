//! App state, channels and the main event loop.

use crate::audio::{AudioCommand, AudioStatus};
use crate::fetch::FetchEvent;
use std::sync::Arc;
use ting_core::{Library, Settings, Track};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Splash,
    Player,
    NowPlayingViz,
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
    /// The spectrum that used to live only in the full-screen show,
    /// now a pane of the player.
    Visual,
}

impl Tab {
    /// The tab strip order.
    pub fn next(self) -> Tab {
        match self {
            Tab::NowPlaying => Tab::Lyrics,
            Tab::Lyrics => Tab::Queue,
            Tab::Queue => Tab::Visual,
            Tab::Visual => Tab::NowPlaying,
        }
    }

    pub fn prev(self) -> Tab {
        match self {
            Tab::NowPlaying => Tab::Visual,
            Tab::Lyrics => Tab::NowPlaying,
            Tab::Queue => Tab::Lyrics,
            Tab::Visual => Tab::Queue,
        }
    }
}

/// The first-tab live search: the box text, the live catalogue rows,
/// the empty-box popular list, and per-song download progress. Owned by
/// the UI thread; the network runs in `crate::search::search_loop`.
#[derive(Default)]
pub struct LiveSearch {
    /// What is typed in the box.
    pub query: String,
    /// Live catalogue rows for the query (may lag a keystroke behind).
    pub songs: Vec<crate::search::Song>,
    /// Session popular list shown for an empty box.
    pub popular: Vec<crate::search::Song>,
    /// Selected row in the merged list.
    pub sel: usize,
    /// Bumped on every keystroke; replies for older seqs are dropped.
    pub seq: u64,
    /// The seq the worker has already been asked about.
    pub sent_seq: u64,
    /// A request is in flight (show the quiet spinner).
    pub pending: bool,
    /// Last catalogue failure, cleared on the next success.
    pub error: Option<String>,
    /// Last keystroke instant, for the debounce.
    pub last_typed: Option<std::time::Instant>,
    /// The popular list has been requested once.
    pub popular_sent: bool,
    /// Per-song download progress, keyed by catalogue id.
    pub downloads: std::collections::HashMap<String, f32>,
    /// Catalogue ids that finished downloading this session.
    pub downloaded: std::collections::HashSet<String>,
    /// The URL of the fetch currently in flight (progress maps to it).
    pub current_url: Option<String>,
    /// Channels into/out of the search worker (absent in bare tests).
    pub cmd: Option<tokio::sync::mpsc::UnboundedSender<crate::search::SearchRequest>>,
    pub ev: Option<tokio::sync::mpsc::UnboundedReceiver<crate::search::SearchEvent>>,
    /// Catalogue identity of the fetch that is running, consumed by the
    /// Done row so the library gets the real title, artist and album.
    pub fetch_meta: Option<crate::fetch::FetchMeta>,
    /// Identities of downloads still waiting their turn, by link.
    pub fetch_metas: std::collections::HashMap<String, crate::fetch::FetchMeta>,
}

impl LiveSearch {
    /// Emptying the box cancels whatever was in flight: the status row
    /// must never keep a stale "searching…" line under an empty box.
    pub fn clear_query(&mut self) {
        self.query.clear();
        self.seq += 1;
        // The pump compares seq with sent_seq: sync them so clearing
        // cannot leave a request queued for the empty box.
        self.sent_seq = self.seq;
        self.pending = false;
        self.error = None;
        self.songs.clear();
        self.sel = 0;
        self.last_typed = Some(std::time::Instant::now());
    }
}

impl LiveSearch {
    /// Mark a keystroke for the debounce clock.
    pub fn some_typed(&mut self) {
        self.last_typed = Some(std::time::Instant::now());
    }
}

/// What is under the highlight in the first-tab list.
pub enum LiveSelection {
    Local(Track),
    Remote(crate::search::Song),
}

impl App {
    /// Navigate forward, remembering the screen we came from.
    pub fn goto(&mut self, view: View) {
        if view != self.view {
            self.view_stack.push(self.view);
            self.view = view;
        }
        // The first tab is a search box: landing on the player puts the
        // caret there, so a typed name is a search and never a hotkey.
        if view == View::Player {
            self.focused_list = FocusList::Live;
        }
    }

    /// Step back one screen; false when there is nothing behind us.
    pub fn go_back(&mut self) -> bool {
        while let Some(prev) = self.view_stack.pop() {
            if prev != self.view {
                self.view = prev;
                return true;
            }
        }
        false
    }

    /// Esc: walk back one screen. At the root it does nothing harmful
    /// (never quits). With an empty stack — a view opened without a
    /// recorded parent — the showcase returns to the player and anything
    /// else to the splash.
    pub fn back(&mut self) {
        if self.go_back() {
            return;
        }
        match self.view {
            View::Splash => {}
            View::NowPlayingViz => self.view = View::Player,
            _ => self.view = View::Splash,
        }
    }
}

impl App {
    /// How many rows the live list shows right now.
    pub fn live_count(&mut self) -> usize {
        crate::ui::player::refresh_live(self);
        self.fx.live_rows.len()
    }

    /// The highlighted row, cloned out for the key handler.
    pub fn live_selected(&mut self) -> Option<LiveSelection> {
        crate::ui::player::refresh_live(self);
        self.fx.live_rows.get(self.live.sel).map(|r| match r {
            crate::ui::fx::LiveRow::Local(t) => LiveSelection::Local(t.clone()),
            crate::ui::fx::LiveRow::Remote(s) => LiveSelection::Remote(s.clone()),
        })
    }
}

pub struct App {
    pub should_quit: bool,
    pub view_before_settings: Option<View>,
    /// The screens we came from, newest last: Esc/q walk back down.
    pub view_stack: Vec<View>,
    /// Everything the interface remembers from one frame to the next.
    pub fx: crate::ui::fx::Fx,
    /// Where the splash parked its artwork this frame (graphics path).
    pub gfx: crate::ui::gfx::Placed,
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
    /// First-tab live search state.
    pub live: LiveSearch,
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
    /// The first tab's search box, for clicks and taps.
    pub box_rect: Option<ratatui::layout::Rect>,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusList {
    Sidebar,
    Queue,
    FetchPrompt,
    /// The first tab's live search box.
    Live,
    /// The Now Playing / Lyrics / Queue strip.
    Tabs,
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
        settings.session_dirs = cli_paths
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
    let dirs = settings.library_dirs();
    let scan_sender = scan_note_tx.clone();
    tokio::task::spawn_blocking(move || {
        let report = crate::library::rescan_into(&lib_for_scan, &dirs);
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
    if settings.crossfade_secs > 0 {
        let _ = audio_cmd_tx.send(crate::audio::AudioCommand::SetCrossfade(
            settings.crossfade_secs,
        ));
    }
    tokio::spawn(crate::fetch::fetch_loop(
        fetch_cmd_rx,
        fetch_event_tx.clone(),
    ));
    // Live search: one worker, one in-flight request; the UI debounces.
    let (live_cmd_tx, live_cmd_rx) = tokio::sync::mpsc::unbounded_channel();
    let (live_ev_tx, live_ev_rx) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(crate::search::search_loop(live_cmd_rx, live_ev_tx));

    // Raw mode, the alternate screen and a panic hook that undoes both. The
    // hook does not know about the mouse, so add that part.
    drop(ratatui::try_init().map_err(|e| format!("this terminal can't show ting: {e}"))?);
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        leave_input_modes();
        hook(info);
    }));
    let _ = crossterm::execute!(
        std::io::stdout(),
        crossterm::event::EnableMouseCapture,
        crossterm::event::EnableBracketedPaste
    );
    // One large buffer: a frame reaches the terminal in a single write
    // instead of dozens, which is most of what makes a redraw tear.
    let mut terminal = ratatui::Terminal::new(ratatui::backend::CrosstermBackend::new(
        std::io::BufWriter::with_capacity(1 << 18, std::io::stdout()),
    ))
    .map_err(|e| e.to_string())?;
    let _ = terminal.clear();
    // Terminal capabilities: DA1 + parent process + env, once, before
    // the first frame so the splash can pick its protocol up front.
    crate::ui::gfx::probe_terminal();
    let result = ui_loop(
        &mut terminal,
        App {
            should_quit: false,
            view_before_settings: None,
            view_stack: Vec::new(),
            fx: crate::ui::fx::Fx::live(),
            gfx: Default::default(),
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
            box_rect: None,
            viz_rect: None,
            viz_levels: Vec::new(),
            viz_peaks: Vec::new(),
            viz_rows: Vec::new(),
            search_rects: Vec::new(),
            search_kinds: Vec::new(),
            search_labels: Vec::new(),
            source_quality_sel: 0,
            fetch_cmds: fetch_cmd_tx,
            toast: None,
            last_drawn_view: None,
            focused_list: FocusList::Live,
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
            visualizer: crate::ui::VisualizerKind::from_name(&settings.visualizer),
            palette_open: false,
            palette_query: String::new(),
            palette_sel: 0,
            live: LiveSearch {
                cmd: Some(live_cmd_tx),
                ev: Some(live_ev_rx),
                ..LiveSearch::default()
            },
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
    drop(terminal);
    leave_input_modes();
    ratatui::restore();
    result
}

fn leave_input_modes() {
    let _ = crossterm::execute!(
        std::io::stdout(),
        crossterm::event::DisableBracketedPaste,
        crossterm::event::DisableMouseCapture
    );
}

type Screen =
    ratatui::Terminal<ratatui::backend::CrosstermBackend<std::io::BufWriter<std::io::Stdout>>>;

/// Ticks for the draw loop: sixty a second while something moves, four a
/// second when nothing does. It runs on a plain thread because runtime
/// timers can be 15.6 ms coarse, which would drop every other frame.
struct FrameClock {
    tick: Arc<tokio::sync::Notify>,
    fast: Arc<std::sync::atomic::AtomicBool>,
    stop: Arc<std::sync::atomic::AtomicBool>,
    thread: std::thread::Thread,
}

const FRAME: std::time::Duration = std::time::Duration::from_nanos(1_000_000_000 / 60);

impl FrameClock {
    fn start() -> Self {
        use std::sync::atomic::{AtomicBool, Ordering};
        let tick = Arc::new(tokio::sync::Notify::new());
        let fast = Arc::new(AtomicBool::new(true));
        let stop = Arc::new(AtomicBool::new(false));
        let (t, f, s) = (tick.clone(), fast.clone(), stop.clone());
        let handle = std::thread::spawn(move || {
            let mut next = std::time::Instant::now();
            while !s.load(Ordering::Relaxed) {
                if f.load(Ordering::Relaxed) {
                    // Aim at a schedule, not a delay, so small oversleeps
                    // do not add up; after a stall, start afresh.
                    next += FRAME;
                    let now = std::time::Instant::now();
                    match next.checked_duration_since(now) {
                        Some(wait) => std::thread::sleep(wait),
                        None => next = now,
                    }
                } else {
                    std::thread::park_timeout(std::time::Duration::from_millis(250));
                    next = std::time::Instant::now();
                }
                t.notify_one();
            }
        });
        FrameClock {
            tick,
            fast,
            stop,
            thread: handle.thread().clone(),
        }
    }

    fn set_fast(&self, on: bool) {
        use std::sync::atomic::Ordering;
        if self.fast.swap(on, Ordering::Relaxed) != on && on {
            self.thread.unpark();
        }
    }
}

impl Drop for FrameClock {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        self.thread.unpark();
    }
}

/// Fold a search worker reply into the UI state. Replies for an older
/// seq are dropped: the box has moved on, and an out-of-order answer
/// must never replace fresher rows.
fn on_live_event(app: &mut App, ev: crate::search::SearchEvent) {
    match ev {
        crate::search::SearchEvent::Remote { seq, songs } => {
            if seq == app.live.seq {
                app.live.songs = songs;
                app.live.pending = false;
                app.live.error = None;
                app.live.sel = 0;
            }
        }
        crate::search::SearchEvent::RemoteFailed { seq, error } => {
            if seq == app.live.seq {
                app.live.pending = false;
                app.live.error = Some(error);
            }
        }
        crate::search::SearchEvent::Popular { songs } => {
            app.live.popular = songs;
            app.live.popular_sent = true;
        }
        crate::search::SearchEvent::PopularFailed { error } => {
            app.live.popular_sent = true;
            if app.live.popular.is_empty() {
                app.live.error = Some(error);
            }
        }
    }
}

/// Keystroke debounce: one request per quiet period, cancellations are
/// implicit (a newer seq simply supersedes the old one).
fn pump_live_search(app: &mut App) {
    let Some(cmd) = app.live.cmd.clone() else {
        return;
    };
    // The empty-box popular list is fetched once per session, lazily.
    if app.live.popular.is_empty() && !app.live.popular_sent {
        app.live.popular_sent = true;
        let _ = cmd.send(crate::search::SearchRequest {
            seq: 0,
            query: String::new(),
        });
    }
    let due = app
        .live
        .last_typed
        .map(|t| t.elapsed() >= std::time::Duration::from_millis(180))
        .unwrap_or(false);
    if due && app.live.seq != app.live.sent_seq {
        app.live.sent_seq = app.live.seq;
        // An empty box is not a search: clearing the text must never
        // arm a request (and a pending spinner) of its own. The popular
        // shelf has its own one-shot request above.
        if app.live.query.trim().is_empty() {
            app.live.pending = false;
            return;
        }
        app.live.pending = true;
        let _ = cmd.send(crate::search::SearchRequest {
            seq: app.live.seq,
            query: app.live.query.clone(),
        });
    }
}

/// Everything that arrived since the last frame, applied in one go.
fn drain_background(app: &mut App) {
    // Apply the freshest audio status without blocking input.
    if app.audio_status.has_changed().unwrap_or(false) {
        let status = app.audio_status.borrow_and_update().clone();
        app.muted = status.muted;
        if status.notice.0 != app.fx.notice {
            app.fx.notice = status.notice.0;
            app.toast = Some((status.notice.1.clone(), std::time::Instant::now()));
        }
        crate::audio::on_status(app, status);
        if app.desktop_pill_on {
            crate::ui::sync_desktop_pill(app);
        }
    }
    while let Ok(ev) = app.fetch_events.try_recv() {
        // The download itself changes the folder; no need to announce it.
        app.fx.quiet_rescan |= matches!(ev, FetchEvent::Done { .. });
        crate::fetch::on_fetch_event(app, ev);
    }
    while let Some(ev) = app.live.ev.as_mut().and_then(|rx| rx.try_recv().ok()) {
        on_live_event(app, ev);
    }
    pump_live_search(app);
    while let Ok(report) = app.scan_reports.try_recv() {
        app.scan_warnings = report.warnings;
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
    let album = *crate::ui::ALBUM_THEME.read();
    if let Some(state) = album.filter(|s| s.enabled) {
        state.tick();
    }
}

/// Is anything on screen in motion?
fn animating(app: &App) -> bool {
    let status = app.audio_status.borrow();
    let secs = |at: std::time::Instant| at.elapsed().as_secs_f32();
    status.playing && status.now_playing.is_some()
        || status.loading
        || app.fx.moving
        || app.live.pending
        || app.live.seq != app.live.sent_seq
        || !app.live.downloads.is_empty()
        || app.fx.scrub.is_some()
        // The first and last moments of a toast are its fades.
        || app
            .toast
            .as_ref()
            .is_some_and(|(_, at)| secs(*at) < 0.4 || secs(*at) > 3.4)
        || (*crate::ui::ALBUM_THEME.read())
            .is_some_and(|s| s.enabled && secs(s.started) < 0.6)
}

fn draw_frame(terminal: &mut Screen, app: &mut App) -> std::io::Result<()> {
    use crossterm::QueueableCommand;
    let overlay_open = app.palette_open
        || app.search_open
        || app.device_chooser_open
        || app.playlist_prompt.is_some()
        || app.show_help
        || app.show_fetch_prompt
        || app.tag_edit.is_some();
    let on_splash = app.view == View::Splash && !overlay_open && !app.pill_mode;
    let theme_bg = crate::ui::THEME.read().bg;
    // The terminal holds the picture back until the whole frame is in, so a
    // half-drawn screen is never seen. Unknown to a terminal: ignored.
    terminal
        .backend_mut()
        .queue(crossterm::terminal::BeginSynchronizedUpdate)?;
    // Leaving the splash: clear its pixels at the text layer BEFORE this
    // frame's cells are drawn, so the player repaints over clean ground (an
    // erase after the draw would hide the tab labels).
    if overlay_open {
        // A dialog is about to paint over the art: forget it so the images
        // come back when the dialog closes.
        crate::ui::gfx::forget_all();
    }
    // Any screen can carry a cover; it stays while the last frame of this
    // same screen had one.
    let art_expected = app.gfx.art.is_some()
        && app.last_drawn_view == Some(app.view)
        && !app.pill_mode
        && app.audio_status.borrow().now_playing.is_some();
    let _ = crate::ui::gfx::pre_frame(
        on_splash,
        art_expected && !overlay_open,
        theme_bg,
        terminal.backend_mut(),
    );
    terminal.draw(|f| crate::ui::draw(f, app))?;
    // Graphics pass: artwork rides above the cell grid on terminals that
    // can show real pixels (a no-op elsewhere).
    let _ = crate::ui::gfx::post_frame(
        on_splash,
        &app.gfx,
        theme_bg,
        overlay_open,
        terminal.backend_mut(),
    );
    terminal
        .backend_mut()
        .queue(crossterm::terminal::EndSynchronizedUpdate)?;
    std::io::Write::flush(terminal.backend_mut())
}

async fn on_event(app: &mut App, ev: crossterm::event::Event) {
    use crossterm::event::{Event, KeyEventKind};
    match ev {
        // Held keys repeat; only the release is not a keystroke.
        Event::Key(key) if key.kind != KeyEventKind::Release => crate::ui::on_key(app, key).await,
        Event::Mouse(me) => crate::ui::on_mouse(app, me),
        Event::Paste(text) => crate::ui::on_paste(app, &text),
        // A resized window has lost its pixels: place the art again.
        Event::Resize(..) => crate::ui::gfx::forget_all(),
        _ => {}
    }
}

async fn ui_loop(terminal: &mut Screen, mut app: App) -> Result<(), String> {
    use futures::{FutureExt, StreamExt};

    let mut events = crossterm::event::EventStream::new();
    let clock = FrameClock::start();
    let mut perf = crate::ui::fx::Perf::on();
    let (watch_tx, mut watch_rx) = tokio::sync::mpsc::unbounded_channel();
    let mut drawn = std::time::Instant::now();
    let mut paced = true;
    while !app.should_quit {
        drain_background(&mut app);

        // Folder watch: notice new files without waiting for the R key. The
        // walk itself happens off this thread; a big library on a slow disk
        // would otherwise freeze the picture every few seconds.
        if app.watch_at.is_some_and(|at| at.elapsed().as_secs() >= 5) {
            app.watch_at = None;
            let dirs = app.settings.library_dirs();
            let tx = watch_tx.clone();
            tokio::task::spawn_blocking(move || {
                let _ = tx.send(crate::library::folder_signature(&dirs));
            });
        }
        while let Ok(sig) = watch_rx.try_recv() {
            if app.watch_sig != (0, 0) && sig != app.watch_sig {
                let toast = app.toast.take();
                let grew = sig.0 > app.watch_sig.0;
                crate::ui::rescan_library(&mut app);
                app.toast = if grew && !std::mem::take(&mut app.fx.quiet_rescan) {
                    Some((
                        "New music appeared — adding it to your library".into(),
                        std::time::Instant::now(),
                    ))
                } else {
                    toast
                };
            }
            app.watch_sig = sig;
            app.watch_at = Some(std::time::Instant::now());
        }

        let began = std::time::Instant::now();
        draw_frame(terminal, &mut app).map_err(|e| e.to_string())?;
        if let Some(p) = &mut perf {
            p.frame(began, paced);
        }
        drawn = drawn.max(began);
        clock.set_fast(animating(&app));

        loop {
            tokio::select! {
                biased;
                ev = events.next() => {
                    match ev {
                        Some(Ok(ev)) => on_event(&mut app, ev).await,
                        // The terminal is gone: nothing left to draw on.
                        Some(Err(_)) | None => app.should_quit = true,
                    }
                    // Take everything already waiting, so held keys and
                    // wheel spins never outrun the screen.
                    while let Some(Some(Ok(ev))) = events.next().now_or_never() {
                        on_event(&mut app, ev).await;
                    }
                    clock.set_fast(true);
                    // Answer at once unless a frame just went out; the next
                    // tick is then only a few milliseconds away.
                    if app.should_quit || drawn.elapsed() > FRAME / 2 {
                        paced = false;
                        break;
                    }
                }
                _ = clock.tick.notified() => {
                    paced = true;
                    break;
                }
            }
        }
    }
    // Volume changes on every key press: written once, on the way out.
    let volume = app.audio_status.borrow().volume;
    if app.audio_status.borrow().rev > 0 && (volume - app.settings.volume).abs() > 0.001 {
        app.settings.volume = volume;
        let _ = app.settings.save();
    }
    if let Some(p) = perf {
        crate::log(&p.report());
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

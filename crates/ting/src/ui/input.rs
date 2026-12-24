//! Keys, mouse and pasted text. Whatever is drawn on top hears a key
//! first; the mouse acts on the targets the last frame recorded, so a
//! click always lands on what was under the pointer.

use crate::app::{App, FocusList, LiveSelection, PlaylistPrompt, SidebarSection, Tab, TagEdit, View};
use crate::audio::AudioCommand;
use crate::ui::fx::Hit;
use crate::ui::settings_ui::{Row, ROWS};
use crate::ui::{
    album_theme_on, apply_theme, desktop_pill, disable_album_theme, overlays, player,
    start_album_theme_fallback, visual, VisualizerKind, THEME,
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;
use std::time::Instant;
use ting_core::Track;

fn say(app: &mut App, text: impl Into<String>) {
    app.toast = Some((text.into(), Instant::now()));
}

fn send(app: &App, cmd: AudioCommand) {
    let _ = app.audio_cmd.send(cmd);
}

fn ctrl(key: &KeyEvent) -> bool {
    key.modifiers.contains(KeyModifiers::CONTROL)
}

/// The character a key types, if it types one. AltGr arrives as Ctrl+Alt
/// on some systems and still means text.
fn typed(key: &KeyEvent) -> Option<char> {
    match key.code {
        KeyCode::Char(c) if !ctrl(key) || key.modifiers.contains(KeyModifiers::ALT) => Some(c),
        _ => None,
    }
}

/// Move a selection for the usual list keys; `None` for any other key.
fn walk(key: &KeyEvent, sel: usize, len: usize) -> Option<usize> {
    const PAGE: usize = 10;
    let last = len.saturating_sub(1);
    Some(match key.code {
        KeyCode::Up => sel.saturating_sub(1),
        KeyCode::Down => (sel + 1).min(last),
        KeyCode::PageUp => sel.saturating_sub(PAGE),
        KeyCode::PageDown => (sel + PAGE).min(last),
        KeyCode::Home => 0,
        KeyCode::End => last,
        _ => return None,
    })
}

/// A search query that looks like a link is a fetch request.
pub fn is_fetch_url(s: &str) -> bool {
    let s = s.trim();
    s.starts_with("http://") || s.starts_with("https://")
}

fn fetch(app: &mut App, url: &str) {
    let _ = app.fetch_cmds.send(crate::fetch::FetchCommand::Fetch {
        url: url.trim().to_string(),
        meta: None,
    });
}

// ------------------------------------------------------------------ keys

pub async fn on_key(app: &mut App, key: KeyEvent) {
    if ctrl(&key) && matches!(key.code, KeyCode::Char('c' | 'C')) && typed(&key).is_none() {
        app.should_quit = true;
        return;
    }
    if ctrl(&key) && matches!(key.code, KeyCode::Char('p' | 'P')) && typed(&key).is_none() {
        open_palette(app);
        return;
    }
    // Top of the pile first: a key belongs to the box you are looking at.
    if app.show_help {
        app.show_help = false;
        return;
    }
    if app.show_fetch_prompt {
        return fetch_prompt_key(app, key);
    }
    if app.playlist_prompt.is_some() {
        return playlist_key(app, key);
    }
    if app.device_chooser_open {
        return device_key(app, key);
    }
    if app.search_open {
        return search_key(app, key);
    }
    if app.palette_open {
        return palette_key(app, key);
    }
    if app.tag_edit.is_some() {
        return tag_key(app, key);
    }
    if app.settings_prompt.is_some() {
        return settings_prompt_key(app, key);
    }
    if app.tour_step.is_some() && !tour_key(app, &key) {
        return;
    }
    if app.pill_mode {
        return pill_key(app, key);
    }
    if key.code == KeyCode::F(1) {
        app.show_help = true;
        return;
    }
    let used = match app.view {
        View::Player => player_key(app, &key),
        View::Settings => settings_key(app, &key),
        View::ArtistDetail | View::AlbumDetail => detail_key(app, &key),
        View::Discover => discover_key(app, &key),
        View::NowPlayingViz => show_key(app, &key),
        View::Splash => splash_key(app, &key),
        View::Stats => false,
    };
    if !used {
        global_key(app, key);
    }
}

/// Keys that mean the same on every screen.
fn global_key(app: &mut App, key: KeyEvent) {
    if ctrl(&key) && typed(&key).is_none() {
        match key.code {
            KeyCode::Char('e' | 'E') => open_tag_editor(app),
            KeyCode::Char('z' | 'Z') => undo_tags(app),
            KeyCode::Left => send(app, AudioCommand::SeekBy(-5.0)),
            KeyCode::Right => send(app, AudioCommand::SeekBy(5.0)),
            _ => {}
        }
        return;
    }
    match key.code {
        KeyCode::Esc => {
            app.back();
        }
        KeyCode::Char(c) => match c {
            '?' => app.show_help = true,
            '/' | 'j' => open_search(app),
            ';' | 'i' => open_palette(app),
            ' ' => send(app, AudioCommand::PlayPause),
            'n' => send(app, AudioCommand::Next),
            'p' | 'b' => send(app, AudioCommand::Prev),
            '+' => adjust_volume(app, 0.1),
            '-' => adjust_volume(app, -0.1),
            '0' => toggle_mute(app),
            's' => smart_shuffle(app),
            'e' => cycle_repeat(app),
            'E' => step_eq(app, 1),
            'T' => step_theme(app, 1),
            't' => cycle_sleep(app),
            'z' => toggle_sleep_at_end(app),
            '=' => step_speed(app, 1),
            ':' => step_speed(app, -1),
            'c' => step_family(app, 1),
            'V' => step_style(app, 1),
            'v' => toggle_strip(app),
            'w' => toggle_view(app, View::NowPlayingViz),
            'S' => toggle_view(app, View::Stats),
            'D' => toggle_view(app, View::Discover),
            'o' => app.goto(View::Settings),
            'm' => app.pill_mode = true,
            'M' => toggle_desktop_pill(app),
            'f' | 'F' => open_fetch_prompt(app),
            'r' | 'R' => rescan_library(app),
            'd' => open_device_chooser(app),
            'l' => refetch_lyrics(app),
            'N' => app.playlist_prompt = Some(PlaylistPrompt::Name("create".into(), String::new())),
            'P' => match picked(app).or_else(|| now_playing(app)) {
                Some(t) => {
                    app.search_query.clear();
                    app.palette_sel = 0;
                    app.playlist_prompt = Some(PlaylistPrompt::Choose(t));
                }
                None => say(app, "Pick a track first (or start playing one)"),
            },
            'U' => undo_playlist_delete(app),
            // Sub-screens step back on q like Esc; the home screen and the
            // player are where it leaves for good.
            '1'..='4' => {
                let (_, view) = crate::ui::motif::PLACES[c as usize - '1' as usize];
                app.goto(view);
            }
            'q' => match app.view {
                View::Splash | View::Player => app.should_quit = true,
                _ => app.back(),
            },
            _ => {}
        },
        _ => {}
    }
}

fn now_playing(app: &App) -> Option<Track> {
    app.audio_status.borrow().now_playing.clone()
}

/// The track under the highlight, on whichever list has the keyboard.
fn picked(app: &mut App) -> Option<Track> {
    match app.view {
        View::ArtistDetail | View::AlbumDetail => app.detail_tracks.get(app.detail_sel).cloned(),
        View::Discover => crate::ui::discover::picks(app).get(app.fx.pick).cloned(),
        View::Player if app.tab == Tab::Queue => {
            let status = app.audio_status.borrow();
            status.queue.get(app.queue_sel).cloned()
        }
        View::Player if app.tab == Tab::NowPlaying && app.focused_list == FocusList::Live => {
            match app.live_selected() {
                Some(LiveSelection::Local(t)) => Some(t),
                _ => None,
            }
        }
        View::Player => app.visible_tracks.get(app.selected_index).cloned(),
        _ => None,
    }
}

fn queue_picked(app: &mut App) {
    if let Some(t) = picked(app) {
        send(app, AudioCommand::AddToQueue(t));
        say(app, "Queued — it will play in a bit");
    }
}

fn open_album(app: &mut App, t: &Track) {
    if t.album.is_empty() || t.album == "Local files" {
        return say(app, "That track has no album name yet");
    }
    open_detail(app, View::AlbumDetail, t.album.clone());
}

fn open_detail(app: &mut App, view: View, focus: String) {
    app.detail_focus = Some(focus);
    app.detail_tracks.clear();
    app.detail_sel = 0;
    app.goto(view);
}

fn toggle_view(app: &mut App, view: View) {
    if app.view != view {
        app.goto(view);
    } else if !app.go_back() {
        app.view = View::Player;
    }
}

fn set_tab(app: &mut App, tab: Tab) {
    app.tab = tab;
    if tab == Tab::NowPlaying {
        app.focused_list = FocusList::Live;
    }
}

// ----------------------------------------------------------- the player

fn player_key(app: &mut App, key: &KeyEvent) -> bool {
    if ctrl(key) && typed(key).is_none() {
        match key.code {
            // Tab itself moves between box and list, so the strip answers
            // to Ctrl-Tab (with Shift for the other way).
            KeyCode::Tab => {
                let back = key.modifiers.contains(KeyModifiers::SHIFT);
                let tab = if back { app.tab.prev() } else { app.tab.next() };
                set_tab(app, tab);
            }
            KeyCode::BackTab => set_tab(app, app.tab.prev()),
            KeyCode::Char('[') if app.tab == Tab::Lyrics => shift_lyrics(app, -1),
            KeyCode::Char(']') if app.tab == Tab::Lyrics => shift_lyrics(app, 1),
            _ => return false,
        }
        return true;
    }
    if app.focused_list == FocusList::Tabs {
        match key.code {
            KeyCode::Left => app.tab = app.tab.prev(),
            KeyCode::Right => app.tab = app.tab.next(),
            KeyCode::Up | KeyCode::Esc => app.focused_list = FocusList::Sidebar,
            KeyCode::Down | KeyCode::Enter | KeyCode::Tab => {
                app.focused_list = if app.tab == Tab::NowPlaying {
                    FocusList::Live
                } else {
                    FocusList::Sidebar
                };
            }
            _ => return player_list_key(app, key),
        }
        return true;
    }
    if app.tab == Tab::NowPlaying && app.focused_list == FocusList::Live {
        return live_key(app, key);
    }
    player_list_key(app, key)
}

/// The search box holds the caret, so letters are text and never hotkeys.
/// Esc clears it, then walks back; Tab hands over to your list.
fn live_key(app: &mut App, key: &KeyEvent) -> bool {
    let empty = app.live.query.is_empty();
    match key.code {
        KeyCode::Esc if empty => app.back(),
        KeyCode::Esc => app.live.clear_query(),
        KeyCode::Tab => app.focused_list = FocusList::Sidebar,
        KeyCode::BackTab => app.focused_list = FocusList::Tabs,
        KeyCode::Left | KeyCode::Right if empty => return player_list_key(app, key),
        KeyCode::Enter => live_enter(app),
        KeyCode::Backspace => {
            if app.live.query.pop().is_some() {
                live_changed(app);
            }
        }
        // Playback, search and help stay in reach while the box is empty;
        // with text in it they are ordinary characters.
        KeyCode::Char(' ' | '/' | '?') if empty => return false,
        _ => {
            if let Some(c) = typed(key) {
                app.live.query.push(c);
                live_changed(app);
                return true;
            }
            let n = app.live_count();
            match walk(key, app.live.sel, n) {
                // Nothing to walk through: the strip is next.
                Some(_) if n == 0 => app.focused_list = FocusList::Tabs,
                // Off either end, too.
                Some(sel) if sel == app.live.sel && matches!(key.code, KeyCode::Up | KeyCode::Down) => {
                    app.focused_list = FocusList::Tabs
                }
                Some(sel) => app.live.sel = sel,
                None => return false,
            }
        }
    }
    true
}

fn live_changed(app: &mut App) {
    if app.live.query.trim().is_empty() {
        // Deleting back to an empty box is the same as clearing it: no
        // stale "searching…" may stay.
        let kept = std::mem::take(&mut app.live.query);
        app.live.clear_query();
        app.live.query = kept;
    } else {
        app.live.seq += 1;
        app.live.sel = 0;
        app.live.some_typed();
    }
}

/// Enter in the live box: a link fetches; a local row plays; a catalogue
/// row downloads and joins in when it lands.
fn live_enter(app: &mut App) {
    let text = app.live.query.trim().to_string();
    if crate::search::is_link(&text) {
        fetch(app, &text);
        say(app, "fetching that link — it lands in your library");
        app.live.clear_query();
        return;
    }
    match app.live_selected() {
        Some(LiveSelection::Local(t)) => send(app, AudioCommand::Play(t)),
        Some(LiveSelection::Remote(s)) => {
            if app.live.downloads.contains_key(&s.ytid) {
                return say(app, format!("“{}” is already on its way", s.title));
            }
            let waiting = !app.live.downloads.is_empty();
            app.live.downloads.insert(s.ytid.clone(), 0.0);
            let url = s.watch_url();
            // Carry the row's identity into the fetch: the engine names
            // files after the video, so title, artist, album and the
            // square cover come from here, not from the download.
            let meta = crate::fetch::FetchMeta {
                title: s.title.clone(),
                artist: s.artist.clone(),
                album: s.album.clone(),
                thumb: s.thumb.clone(),
            };
            app.live.fetch_metas.insert(url.clone(), meta.clone());
            let _ = app.fetch_cmds.send(crate::fetch::FetchCommand::Fetch {
                url,
                meta: Some(meta),
            });
            let then = if waiting {
                "it's next in line to download"
            } else if now_playing(app).is_some() {
                "it joins your queue when it lands"
            } else {
                "it plays the moment it lands"
            };
            say(app, format!("fetching “{}” — {then}", s.title));
        }
        None => {}
    }
}

/// The player away from the search box: your list, or the queue.
fn player_list_key(app: &mut App, key: &KeyEvent) -> bool {
    let queue = app.tab == Tab::Queue;
    let (sel, len) = if queue {
        (app.queue_sel, app.audio_status.borrow().queue.len())
    } else {
        (app.selected_index, app.visible_tracks.len())
    };
    if let Some(to) = walk(key, sel, len) {
        if queue {
            app.queue_sel = to;
        } else {
            app.selected_index = to;
        }
        return true;
    }
    match key.code {
        KeyCode::Tab if app.tab == Tab::NowPlaying => app.focused_list = FocusList::Live,
        KeyCode::Tab => set_tab(app, app.tab.next()),
        KeyCode::BackTab => app.focused_list = FocusList::Tabs,
        KeyCode::Left => {
            app.tab = app.tab.prev();
            app.focused_list = FocusList::Tabs;
        }
        KeyCode::Right => {
            app.tab = app.tab.next();
            app.focused_list = FocusList::Tabs;
        }
        KeyCode::Enter if queue => play_queue_row(app),
        KeyCode::Enter => open_side_row(app),
        KeyCode::Delete if queue => remove_queue_row(app),
        KeyCode::Char(c) => return player_letter(app, c, queue),
        _ => return false,
    }
    true
}

fn player_letter(app: &mut App, c: char, queue: bool) -> bool {
    match c {
        // F focuses the box on the first tab, ready for a name or a link.
        'f' | 'F' if app.tab == Tab::NowPlaying => app.focused_list = FocusList::Live,
        ',' if app.tab == Tab::Lyrics => shift_lyrics(app, -1),
        '.' if app.tab == Tab::Lyrics => shift_lyrics(app, 1),
        'J' if queue => move_queue_row(app, 1),
        'K' if queue => move_queue_row(app, -1),
        'x' if queue => remove_queue_row(app),
        'C' if queue => {
            let n = app.audio_status.borrow().queue.len();
            if n > 0 {
                send(app, AudioCommand::QueueClear);
                app.queue_sel = 0;
                let songs = if n == 1 { "song" } else { "songs" };
                say(app, format!("{n} {songs} set free — a fills the queue again"));
            }
        }
        'L' if queue => {
            let ids: Vec<String> = {
                let status = app.audio_status.borrow();
                status.queue.iter().map(|t| t.id.clone()).collect()
            };
            if ids.is_empty() {
                say(app, "nothing to save yet — press a to build a queue first");
            } else {
                let action = format!("queue\t{}", ids.join("\t"));
                app.playlist_prompt = Some(PlaylistPrompt::Name(action, String::new()));
            }
        }
        '[' => step_section(app, -1),
        ']' => step_section(app, 1),
        'a' => queue_picked(app),
        'g' => {
            if let Some(t) = picked(app) {
                open_album(app, &t);
            }
        }
        '>' => {
            app.sort_mode = app.sort_mode.next();
            say(app, format!("sorted {}", app.sort_mode.label()));
        }
        'G' => filter_by(app, true),
        'B' => filter_by(app, false),
        '!' => {
            if app.filter_artist.is_some() || app.filter_album.is_some() {
                app.filter_artist = None;
                app.filter_album = None;
                player::fill_visible_tracks(app);
                say(app, "back to the full library");
            }
        }
        _ => return false,
    }
    true
}

/// Narrow the list to the highlighted track's artist, or album.
fn filter_by(app: &mut App, artist: bool) {
    let Some(t) = app
        .visible_tracks
        .get(app.selected_index)
        .cloned()
        .or_else(|| now_playing(app))
    else {
        return;
    };
    if artist {
        if app.filter_artist.is_some() {
            app.filter_artist = None;
            say(app, "showing every artist again");
        } else if !t.artist.is_empty() {
            say(app, format!("just {} — press ! to see everyone", t.artist));
            app.filter_artist = Some(t.artist);
        }
    } else if t.album.is_empty() || t.album == "Local files" {
        say(app, "That track has no album name yet");
    } else {
        app.filter_album = Some(t.album);
        app.filter_artist = None;
        say(app, "just one album — press ! to see everything");
    }
    player::fill_visible_tracks(app);
}

fn step_section(app: &mut App, step: i32) {
    use SidebarSection::*;
    const ALL: [SidebarSection; 3] = [RecentlyPlayed, TopTracks, TopArtists];
    let at = ALL.iter().position(|s| *s == app.selected_sidebar).unwrap_or(0) as i32;
    set_section(app, ALL[(at + step).rem_euclid(3) as usize]);
}

fn set_section(app: &mut App, section: SidebarSection) {
    if app.selected_sidebar != section {
        app.selected_sidebar = section;
        app.selected_index = 0;
        app.fx.side_top = 0;
    }
    player::fill_visible_tracks(app);
}

fn open_side_row(app: &mut App) {
    let Some(t) = app.visible_tracks.get(app.selected_index).cloned() else {
        return say(
            app,
            "Nothing picked yet — press F to fetch a link, or R to look again",
        );
    };
    if app.selected_sidebar == SidebarSection::TopArtists {
        if t.artist.is_empty() {
            return say(app, "That row has no artist name");
        }
        open_detail(app, View::ArtistDetail, t.artist);
    } else {
        send(app, AudioCommand::Play(t));
    }
}

/// Play a queued track now; it leaves the queue, like any that plays.
fn play_queue_row(app: &mut App) {
    let row = {
        let status = app.audio_status.borrow();
        status.queue.get(app.queue_sel).cloned()
    };
    if let Some(t) = row {
        send(app, AudioCommand::Play(t));
        remove_queue_row(app);
    }
}

fn remove_queue_row(app: &mut App) {
    let len = app.audio_status.borrow().queue.len();
    if app.queue_sel < len {
        send(app, AudioCommand::QueueRemove(app.queue_sel));
        app.queue_sel = app.queue_sel.min(len.saturating_sub(2));
    }
}

fn move_queue_row(app: &mut App, step: i32) {
    let len = app.audio_status.borrow().queue.len() as i32;
    let from = app.queue_sel;
    let to = from as i32 + step;
    if (0..len).contains(&to) {
        let to = to as usize;
        send(app, AudioCommand::QueueMove { from, to });
        app.queue_sel = to;
    }
}

fn shift_lyrics(app: &mut App, step: i32) {
    app.lyrics_offset += step;
    let text = match app.lyrics_offset {
        0 => "Lyrics back in step".to_string(),
        n if n > 0 => format!("Lyrics {n}s sooner"),
        n => format!("Lyrics {}s later", -n),
    };
    say(app, text);
}

fn refetch_lyrics(app: &mut App) {
    let Some(t) = now_playing(app) else {
        return say(app, "Start a song first, then press l for lyrics");
    };
    app.lyrics_shared.write().remove(&t.id);
    app.fx.lyrics = Default::default();
    app.goto(View::Player);
    app.tab = Tab::Lyrics;
    app.focused_list = FocusList::Sidebar;
    // One lookup at a time: a second would only race the first.
    if !app.lyrics_pending.contains(&t.id) {
        player::spawn_lyrics_fetch(app, &t.title, &t.artist, &t.id);
    }
    say(app, "Looking for lyrics again — one moment");
}

// -------------------------------------------------------- other screens

fn splash_key(app: &mut App, key: &KeyEvent) -> bool {
    match key.code {
        KeyCode::Left | KeyCode::BackTab => app.pill_index = 0,
        KeyCode::Right => app.pill_index = 1,
        KeyCode::Tab => app.pill_index = 1 - app.pill_index.min(1),
        KeyCode::Enter => open_home_pill(app),
        KeyCode::Char('P') => app.goto(View::Player),
        _ => return false,
    }
    true
}

fn open_home_pill(app: &mut App) {
    app.goto(if app.pill_index == 1 {
        View::Settings
    } else {
        View::Player
    });
}

fn detail_key(app: &mut App, key: &KeyEvent) -> bool {
    if let Some(to) = walk(key, app.detail_sel, app.detail_tracks.len()) {
        app.detail_sel = to;
        return true;
    }
    match key.code {
        KeyCode::Enter => {
            if let Some(t) = picked(app) {
                send(app, AudioCommand::Play(t));
            }
        }
        KeyCode::Char('a') => queue_picked(app),
        KeyCode::Char('A') => {
            let n = app.detail_tracks.len();
            for t in app.detail_tracks.clone() {
                send(app, AudioCommand::AddToQueue(t));
            }
            say(app, format!("{n} lined up — they play in order"));
        }
        KeyCode::Char('g') => {
            if let Some(t) = picked(app) {
                open_album(app, &t);
            }
        }
        _ => return false,
    }
    true
}

fn discover_key(app: &mut App, key: &KeyEvent) -> bool {
    let len = crate::ui::discover::picks(app).len();
    if let Some(to) = walk(key, app.fx.pick, len) {
        app.fx.pick = to;
        return true;
    }
    match key.code {
        KeyCode::Left => app.fx.pick = crate::ui::discover::beside(app, -1),
        KeyCode::Right => app.fx.pick = crate::ui::discover::beside(app, 1),
        KeyCode::Enter => {
            if let Some(t) = picked(app) {
                send(app, AudioCommand::Play(t));
            }
        }
        KeyCode::Char('a') => queue_picked(app),
        _ => return false,
    }
    true
}

/// The full-screen show: arrows go straight to the music.
fn show_key(app: &mut App, key: &KeyEvent) -> bool {
    match key.code {
        KeyCode::Left => send(app, AudioCommand::SeekBy(-5.0)),
        KeyCode::Right => send(app, AudioCommand::SeekBy(5.0)),
        KeyCode::Up => adjust_volume(app, 0.05),
        KeyCode::Down => adjust_volume(app, -0.05),
        _ => return false,
    }
    true
}

fn pill_key(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Char('m') | KeyCode::Esc => app.pill_mode = false,
        KeyCode::Char('e') => app.pill_expanded = !app.pill_expanded,
        KeyCode::Char(',') => shift_pill_corner(app, false),
        KeyCode::Char('.') => shift_pill_corner(app, true),
        KeyCode::Char(' ') => send(app, AudioCommand::PlayPause),
        KeyCode::Char('n') | KeyCode::Right => send(app, AudioCommand::Next),
        KeyCode::Char('p' | 'b') | KeyCode::Left => send(app, AudioCommand::Prev),
        KeyCode::Char('+') | KeyCode::Up => adjust_volume(app, 0.1),
        KeyCode::Char('-') | KeyCode::Down => adjust_volume(app, -0.1),
        KeyCode::Char('0') => toggle_mute(app),
        KeyCode::Char('q') => app.should_quit = true,
        _ => {}
    }
}

/// Returns whether the key goes on to the screen behind the tour.
fn tour_key(app: &mut App, key: &KeyEvent) -> bool {
    let step = app.tour_step.unwrap_or(0);
    let on_home = app.view == View::Splash;
    match key.code {
        KeyCode::Esc | KeyCode::Char('q') => end_tour(app),
        // On the home screen Enter means "open what is chosen", so it ends
        // the tour and does just that.
        KeyCode::Enter if on_home => {
            end_tour(app);
            return true;
        }
        KeyCode::Char(' ') | KeyCode::Right | KeyCode::Enter | KeyCode::Tab => {
            if step >= 3 {
                end_tour(app);
                say(app, "You're all set — press ? for every key");
            } else {
                app.tour_step = Some(step + 1);
                app.tour_at = Some(Instant::now());
            }
        }
        KeyCode::Left => {
            app.tour_step = Some(step.saturating_sub(1));
            app.tour_at = Some(Instant::now());
        }
        // Someone who already knows their way: out of theirs.
        KeyCode::Char(_) => {
            end_tour(app);
            return true;
        }
        _ => {}
    }
    false
}

fn end_tour(app: &mut App) {
    app.tour_step = None;
    app.tour_at = None;
    app.settings.tour_seen = true;
    let _ = app.settings.save();
}

// -------------------------------------------------------------- dialogs

pub(crate) fn open_palette(app: &mut App) {
    // A global escape hatch: clear every overlay, then show the commands.
    close_dialogs(app);
    app.pill_mode = false;
    app.palette_open = true;
    app.palette_query.clear();
    app.palette_sel = 0;
}

fn close_dialogs(app: &mut App) {
    app.show_help = false;
    app.palette_open = false;
    app.playlist_prompt = None;
    app.tag_edit = None;
    app.show_fetch_prompt = false;
    app.device_chooser_open = false;
    app.settings_prompt = None;
    app.tour_step = None;
    app.tour_at = None;
    close_search(app);
}

fn dialog_open(app: &App) -> bool {
    app.show_help
        || app.palette_open
        || app.search_open
        || app.playlist_prompt.is_some()
        || app.tag_edit.is_some()
        || app.show_fetch_prompt
        || app.device_chooser_open
        || app.settings_prompt.is_some()
}

fn open_search(app: &mut App) {
    app.search_open = true;
    app.search_query.clear();
    app.search_sel = 0;
    app.fx.searched = None;
}

fn close_search(app: &mut App) {
    app.search_open = false;
    app.search_query.clear();
    app.search_sel = 0;
    app.search_results.clear();
    app.search_kinds.clear();
    app.search_labels.clear();
    app.search_rects.clear();
    app.fx.searched = None;
}

fn open_fetch_prompt(app: &mut App) {
    app.show_fetch_prompt = true;
    app.focused_list = FocusList::FetchPrompt;
}

fn fetch_prompt_key(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Esc => {
            app.show_fetch_prompt = false;
            app.fetch_prompt_text.clear();
            app.focused_list = FocusList::Sidebar;
        }
        KeyCode::Enter => {
            let url = std::mem::take(&mut app.fetch_prompt_text);
            app.show_fetch_prompt = false;
            app.focused_list = FocusList::Sidebar;
            if url.trim().is_empty() {
                say(app, "Nothing to fetch — the link was empty");
            } else {
                fetch(app, &url);
            }
        }
        KeyCode::Backspace => {
            app.fetch_prompt_text.pop();
        }
        _ => app.fetch_prompt_text.extend(typed(&key)),
    }
}

fn open_device_chooser(app: &mut App) {
    app.device_list = crate::audio::output_devices();
    app.device_sel = 0;
    app.device_chooser_open = true;
}

fn device_key(app: &mut App, key: KeyEvent) {
    if let Some(to) = walk(&key, app.device_sel, app.device_list.len()) {
        app.device_sel = to;
        return;
    }
    match key.code {
        KeyCode::Esc | KeyCode::Char('q') => app.device_chooser_open = false,
        KeyCode::Enter => {
            app.device_chooser_open = false;
            if let Some(name) = app.device_list.get(app.device_sel).cloned() {
                send(app, AudioCommand::SetDevice(Some(name.clone())));
                say(app, format!("Playing through {name}"));
            }
        }
        _ => {}
    }
}

fn palette_key(app: &mut App, key: KeyEvent) {
    let hits = overlays::action_matches(&app.palette_query, usize::MAX);
    if !matches!(key.code, KeyCode::Home | KeyCode::End) {
        if let Some(to) = walk(&key, app.palette_sel, hits.len()) {
            app.palette_sel = to;
            return;
        }
    }
    match key.code {
        KeyCode::Esc => app.palette_open = false,
        KeyCode::Enter => {
            app.palette_open = false;
            if let Some(i) = hits.get(app.palette_sel) {
                run_action(app, overlays::ACTIONS[*i]);
            }
            return;
        }
        KeyCode::Backspace => {
            app.palette_query.pop();
        }
        _ => match typed(&key) {
            Some(c) => app.palette_query.push(c),
            None => return,
        },
    }
    app.palette_sel = 0;
}

fn search_key(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Esc => return close_search(app),
        KeyCode::Enter => return search_enter(app),
        KeyCode::Backspace => {
            app.search_query.pop();
            app.search_sel = 0;
            return;
        }
        KeyCode::Home | KeyCode::End => return,
        _ => {}
    }
    if let Some(c) = typed(&key) {
        app.search_query.push(c);
        app.search_sel = 0;
        return;
    }
    // Typed and moved between two frames: the rows must match the text.
    overlays::refresh_search(app);
    if let Some(to) = walk(&key, app.search_sel, app.search_kinds.len()) {
        app.search_sel = to;
    }
}

fn search_enter(app: &mut App) {
    let query = app.search_query.trim().to_string();
    if is_fetch_url(&query) {
        fetch(app, &query);
        close_search(app);
        return say(app, "fetching that link — it lands in your library");
    }
    overlays::refresh_search(app);
    let at = app.search_sel;
    let kind = app.search_kinds.get(at).copied();
    let label = app.search_labels.get(at).cloned().unwrap_or_default();
    let track = app.search_results.get(at).cloned();
    if kind.is_none() && !query.is_empty() {
        // Nothing to open: leave the text there to be corrected.
        return;
    }
    close_search(app);
    match kind {
        Some(0) => {
            if let Some(t) = track {
                send(app, AudioCommand::Play(t));
                app.goto(View::Player);
            }
        }
        Some(1) => play_playlist(app, &label),
        Some(2) => run_action(app, &label),
        Some(3) => open_detail(app, View::AlbumDetail, label),
        Some(4) => open_detail(app, View::ArtistDetail, label),
        _ => {}
    }
}

/// Play a playlist from the top: the first track now, the rest queued.
fn play_playlist(app: &mut App, name: &str) {
    let ids = app
        .playlists
        .read()
        .lists
        .get(name)
        .cloned()
        .unwrap_or_default();
    let tracks: Vec<Track> = {
        let lib = app.library.read();
        let by_id: std::collections::HashMap<&str, &Track> =
            lib.tracks.iter().map(|t| (t.id.as_str(), t)).collect();
        ids.iter()
            .filter_map(|id| by_id.get(id.as_str()).map(|t| (*t).clone()))
            .collect()
    };
    let n = tracks.len();
    if n == 0 {
        return say(app, format!("“{name}” is empty — P adds tracks to it"));
    }
    for (i, t) in tracks.into_iter().enumerate() {
        send(
            app,
            if i == 0 {
                AudioCommand::Play(t)
            } else {
                AudioCommand::AddToQueue(t)
            },
        );
    }
    say(app, format!("Playing “{name}” · {n} tracks"));
}

fn open_tag_editor(app: &mut App) {
    match picked(app).or_else(|| now_playing(app)) {
        Some(track) => {
            app.tag_edit = Some(TagEdit {
                title: track.title.clone(),
                artist: track.artist.clone(),
                original: (track.title.clone(), track.artist.clone()),
                field: 0,
                track,
            });
        }
        None => say(app, "Pick a track to edit first"),
    }
}

fn tag_key(app: &mut App, key: KeyEvent) {
    let Some(mut edit) = app.tag_edit.take() else {
        return;
    };
    match key.code {
        KeyCode::Esc => return say(app, "Tag edit cancelled"),
        KeyCode::Tab | KeyCode::BackTab | KeyCode::Up | KeyCode::Down => edit.field ^= 1,
        KeyCode::Enter => return save_tags(app, edit, "Tags saved — press Ctrl-Z to undo"),
        KeyCode::Char('s' | 'S') if typed(&key).is_none() => {
            return save_tags(app, edit, "Tags saved — press Ctrl-Z to undo")
        }
        _ => {
            let text = if edit.field == 0 { &mut edit.title } else { &mut edit.artist };
            if key.code == KeyCode::Backspace {
                text.pop();
            } else {
                text.extend(typed(&key));
            }
        }
    }
    app.tag_edit = Some(edit);
}

/// Write the edit to the file, then to the library. What was there before
/// is kept, so Ctrl-Z swaps back and forth.
fn save_tags(app: &mut App, edit: TagEdit, done: &str) {
    let Some(path) = edit.track.path.clone() else {
        return say(app, "This track has no file to edit");
    };
    let (title, artist) = (edit.title.trim().to_string(), edit.artist.trim().to_string());
    if title.is_empty() {
        say(app, "A track needs a title");
        app.tag_edit = Some(edit);
        return;
    }
    match crate::tag_edit::write_tags(&path, &title, &artist) {
        Ok((old_title, old_artist)) => {
            let mut lib = app.library.write();
            if let Some(t) = lib.tracks.iter_mut().find(|t| t.id == edit.track.id) {
                t.title = title;
                t.artist = artist;
            }
            lib.bump();
            drop(lib);
            app.detail_tracks.clear();
            // A file with no tags showed its file name; undo restores that.
            let or = |old: String, shown: &str| if old.is_empty() { shown.to_string() } else { old };
            app.tag_undo = Some(TagEdit {
                title: or(old_title, &edit.original.0),
                artist: or(old_artist, &edit.original.1),
                original: (edit.title, edit.artist),
                field: 0,
                track: edit.track,
            });
            say(app, done);
        }
        Err(err) => say(app, err),
    }
}

fn undo_tags(app: &mut App) {
    match app.tag_undo.take() {
        Some(edit) => save_tags(app, edit, "Tag change undone — Ctrl-Z puts it back"),
        None => say(app, "Nothing to undo yet"),
    }
}

fn undo_playlist_delete(app: &mut App) {
    match app.last_deleted_playlist.take() {
        Some((name, tracks)) => {
            let mut pls = app.playlists.write();
            pls.restore(&name, tracks);
            let _ = pls.save();
            drop(pls);
            say(app, format!("Restored “{name}”"));
        }
        None => say(app, "Nothing to undo yet"),
    }
}

/// Input for the playlist box: name entry, or choosing one.
fn playlist_key(app: &mut App, key: KeyEvent) {
    let Some(prompt) = app.playlist_prompt.take() else {
        return;
    };
    match prompt {
        PlaylistPrompt::Name(action, mut text) => {
            match key.code {
                KeyCode::Esc => return,
                KeyCode::Enter => return save_playlist_name(app, &action, text.trim()),
                KeyCode::Backspace => {
                    text.pop();
                }
                _ => text.extend(typed(&key)),
            }
            app.playlist_prompt = Some(PlaylistPrompt::Name(action, text));
        }
        PlaylistPrompt::Choose(track) => {
            let names = app.playlists.read().names();
            if let Some(to) = walk(&key, app.palette_sel, names.len()) {
                app.palette_sel = to;
                app.playlist_prompt = Some(PlaylistPrompt::Choose(track));
                return;
            }
            let target = app.playlist_choose_target();
            // A new playlist takes the track it was made for.
            let new = PlaylistPrompt::Name(format!("with\t{}", track.id), String::new());
            match (key.code, target) {
                (KeyCode::Esc | KeyCode::Char('q'), _) => {}
                (KeyCode::Char('n' | 'N'), _) | (KeyCode::Enter, None) => {
                    app.playlist_prompt = Some(new);
                }
                (KeyCode::Enter, Some(name)) => {
                    let mut pls = app.playlists.write();
                    pls.add(&name, &track.id);
                    let _ = pls.save();
                    drop(pls);
                    say(app, format!("Added to “{name}”"));
                }
                (KeyCode::Char('r' | 'R'), Some(name)) => {
                    let action = format!("rename:{name}");
                    app.playlist_prompt = Some(PlaylistPrompt::Name(action, name));
                }
                (KeyCode::Char('d' | 'D'), Some(name)) => {
                    let mut pls = app.playlists.write();
                    let gone = pls.delete_with_undo(&name);
                    let _ = pls.save();
                    drop(pls);
                    if let Some(tracks) = gone {
                        let n = tracks.len();
                        say(app, format!("Deleted “{name}” ({n} tracks) — press U to undo"));
                        app.last_deleted_playlist = Some((name, tracks));
                    }
                }
                (KeyCode::Char('x' | 'X'), Some(name)) => export_playlist(app, &name),
                _ => app.playlist_prompt = Some(PlaylistPrompt::Choose(track)),
            }
        }
    }
}

fn save_playlist_name(app: &mut App, action: &str, name: &str) {
    if name.is_empty() {
        return;
    }
    let mut pls = app.playlists.write();
    let kept = if let Some(old) = action.strip_prefix("rename:") {
        old == name || pls.rename(old, name)
    } else {
        pls.create(name);
        // Beyond the marker the action carries tab-joined track ids.
        for id in action.split('\t').skip(1).filter(|s| !s.is_empty()) {
            pls.add(name, id);
        }
        true
    };
    let saved = pls.save();
    drop(pls);
    match saved {
        _ if !kept => say(app, format!("There is already a “{name}”")),
        Ok(_) => say(app, format!("Saved “{name}”")),
        Err(e) => say(app, format!("Could not save playlists: {e}")),
    }
}

fn export_playlist(app: &mut App, name: &str) {
    let Some(text) = app.playlists.read().export_m3u(name) else {
        return say(app, "No such playlist");
    };
    // A playlist can be called anything; a file cannot.
    let file: String = name
        .chars()
        .map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { '-' } else { c })
        .collect();
    let path = ting_core::ting_dir().join(format!("{}.m3u", file.trim_matches(['.', ' '])));
    say(
        app,
        match std::fs::write(path, text) {
            Ok(_) => format!("“{name}” exported as an m3u file in your ting folder"),
            Err(_) => "Could not write the m3u — check that your ting folder is writable".into(),
        },
    );
}

// ------------------------------------------------------------- settings

fn settings_row(app: &App) -> Row {
    ROWS.get(app.settings_sel).copied().unwrap_or(Row::Volume)
}

fn settings_key(app: &mut App, key: &KeyEvent) -> bool {
    if ctrl(key) {
        return false;
    }
    if let Some(to) = walk(key, app.settings_sel, ROWS.len()) {
        app.settings_sel = to;
        return true;
    }
    let row = settings_row(app);
    match key.code {
        KeyCode::Left => change_setting(app, row, -1),
        KeyCode::Right => change_setting(app, row, 1),
        KeyCode::Enter => match row {
            Row::MusicDirs | Row::AddMusicDir | Row::ArtCli | Row::Presence => {
                open_settings_prompt(app)
            }
            Row::SourceQuality => step_source_quality(app),
            _ => change_setting(app, row, 1),
        },
        KeyCode::Char('a' | 'A') => {
            // On any other row A means what it says at the top: a folder.
            if !matches!(row, Row::ArtCli | Row::Presence | Row::MusicDirs) {
                app.settings_sel = ROWS.iter().position(|r| *r == Row::AddMusicDir).unwrap_or(0);
            }
            open_settings_prompt(app);
        }
        KeyCode::Char('D' | 'd') | KeyCode::Delete => match row {
            Row::MusicDirs => remove_music_folder(app),
            Row::Presence => change_setting(app, row, -1),
            _ => {}
        },
        // Playback and the way out work here too; the rest would act on
        // lists that are not on screen.
        KeyCode::Char(' ' | 'n' | 'b' | 'p' | '+' | '-' | '0' | '?' | '/' | ';' | 'q' | 'o')
        | KeyCode::Esc => {
            if key.code == KeyCode::Char('o') {
                toggle_view(app, View::Settings);
                return true;
            }
            return false;
        }
        _ => {}
    }
    true
}

fn open_settings_prompt(app: &mut App) {
    app.settings_prompt = Some(match settings_row(app) {
        Row::Presence => app.settings.presence_url.clone().unwrap_or_default(),
        _ => String::new(),
    });
}

fn settings_prompt_key(app: &mut App, key: KeyEvent) {
    let Some(mut text) = app.settings_prompt.take() else {
        return;
    };
    match key.code {
        KeyCode::Esc => return,
        KeyCode::Enter => return save_settings_prompt(app, text.trim()),
        KeyCode::Backspace => {
            text.pop();
        }
        _ => text.extend(typed(&key)),
    }
    app.settings_prompt = Some(text);
}

/// A path the way people paste them: in quotes, or starting at home.
fn typed_path(text: &str) -> std::path::PathBuf {
    let text = text.trim().trim_matches(['"', '\'']);
    if let Some(rest) = text.strip_prefix('~') {
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
        if let Some(home) = home {
            return std::path::Path::new(&home).join(rest.trim_start_matches(['/', '\\']));
        }
    }
    text.into()
}

fn save_settings_prompt(app: &mut App, text: &str) {
    if text.is_empty() {
        return;
    }
    match settings_row(app) {
        Row::Presence => {
            if !is_fetch_url(text) {
                return say(app, "Presence URL must start with http");
            }
            app.settings.presence_url = Some(text.to_string());
            let _ = app.settings.save();
            say(app, "Presence hook saved");
        }
        Row::ArtCli => {
            let path = typed_path(text);
            if !path.is_file() {
                return say(app, "That file does not exist yet");
            }
            app.settings.art_cli = Some(path);
            let _ = app.settings.save();
            app.fx.art_request = None;
            say(app, "Saved");
        }
        _ => {
            let path = typed_path(text);
            if !path.is_dir() {
                return say(app, "That folder does not exist yet");
            }
            if app.settings.music_dirs.contains(&path) {
                return say(app, "That folder is already in your library");
            }
            // Folders given on the command line stand in for the saved
            // ones this session; a new one belongs to both.
            if !app.settings.session_dirs.is_empty() {
                app.settings.session_dirs.push(path.clone());
            }
            app.settings.music_dirs.push(path);
            let _ = app.settings.save();
            rescan_library(app);
            say(app, "Folder added — looking through it now");
        }
    }
}

fn remove_music_folder(app: &mut App) {
    let Some(gone) = app.settings.music_dirs.pop() else {
        return say(app, "No music folder to remove");
    };
    if app.settings.session_dirs.contains(&gone) {
        app.settings.session_dirs.retain(|d| *d != gone);
    }
    let _ = app.settings.save();
    rescan_library(app);
    let name = gone.file_name().map(|n| n.to_string_lossy().to_string());
    say(
        app,
        format!("“{}” left your library — its files are untouched", name.unwrap_or_default()),
    );
}

/// `step` places on from `now`, wrapping either way.
fn cycle<'a>(all: &[&'a str], now: &str, step: i32) -> &'a str {
    let at = all.iter().position(|s| *s == now).unwrap_or(0) as i32;
    all[(at + step).rem_euclid(all.len() as i32) as usize]
}

fn change_setting(app: &mut App, row: Row, step: i32) {
    const QUALITY: [&str; 3] = ["auto", "hi", "balanced"];
    match row {
        Row::Volume => adjust_volume(app, 0.1 * step as f32),
        Row::Crossfade => {
            const SECS: [u32; 4] = [0, 2, 4, 8];
            let now = app.settings.crossfade_secs;
            let at = SECS.iter().position(|s| *s >= now).unwrap_or(3) as i32;
            let secs = SECS[(at + step).clamp(0, 3) as usize];
            app.settings.crossfade_secs = secs;
            send(app, AudioCommand::SetCrossfade(secs));
        }
        Row::Quality => {
            app.settings.quality = cycle(&QUALITY, &app.settings.quality, step).to_string();
        }
        Row::SourceQuality => {
            let n = crate::fetch::SOURCES.len() as i32;
            app.source_quality_sel =
                (app.source_quality_sel as i32 + step).rem_euclid(n) as usize;
        }
        Row::Eq => step_eq(app, step),
        Row::Theme => step_theme(app, step),
        Row::Visualizer => step_family(app, step),
        Row::VizStyle => {
            app.settings.viz_style =
                visual::style_after(&app.settings.viz_style, step as isize).to_string();
        }
        Row::Contrast => {
            let on = THEME.read().name == "contrast";
            set_theme(app, if on { ting_core::DEFAULT_THEME } else { "contrast" });
        }
        Row::ReducedMotion => app.settings.reduced_motion ^= true,
        Row::AsciiArt => app.settings.ascii_art ^= true,
        Row::Gradient => app.settings.viz_gradient ^= true,
        Row::CoverArt => app.settings.show_art ^= true,
        Row::Presence => {
            if step < 0 {
                app.settings.presence_url = None;
            } else {
                return open_settings_prompt(app);
            }
        }
        Row::PillCorner => return shift_pill_corner(app, step > 0),
        Row::MusicDirs | Row::AddMusicDir | Row::ArtCli => return,
    }
    let _ = app.settings.save();
}

fn step_source_quality(app: &mut App) {
    let Some(source) = crate::fetch::SOURCES.get(app.source_quality_sel) else {
        return;
    };
    let now = app.settings.source_qualities.get(*source).cloned();
    let next = cycle(
        &["auto", "hi", "balanced"],
        now.as_deref().unwrap_or("auto"),
        1,
    );
    if next == "auto" {
        // "auto" is the absence of a choice: the general one applies.
        app.settings.source_qualities.remove(*source);
    } else {
        app.settings
            .source_qualities
            .insert(source.to_string(), next.to_string());
    }
    let _ = app.settings.save();
}

// ------------------------------------------------------ things keys do

fn adjust_volume(app: &mut App, delta: f32) {
    // The engine reports back a moment later; a burst of presses builds on
    // what was last asked for, not on what was last heard.
    let now = match app.fx.volume {
        Some((v, at)) if at.elapsed().as_millis() < 400 => v,
        _ => app.audio_status.borrow().volume,
    };
    set_volume(app, now + delta);
}

fn set_volume(app: &mut App, v: f32) {
    let v = (v.clamp(0.0, 1.0) * 20.0).round() / 20.0;
    app.fx.volume = Some((v, Instant::now()));
    app.settings.volume = v;
    send(app, AudioCommand::SetVolume(v));
    say(app, format!("Volume {}%", (v * 100.0).round() as u32));
}

fn toggle_mute(app: &mut App) {
    app.muted = !app.audio_status.borrow().muted;
    send(app, AudioCommand::ToggleMute);
    let text = if app.muted { "Muted — 0 brings it back" } else { "Sound back on" };
    say(app, text);
}

fn smart_shuffle(app: &mut App) {
    let queued = app.audio_status.borrow().queue.len();
    send(app, AudioCommand::SmartShuffle);
    say(
        app,
        if queued > 1 {
            format!("smart shuffle — {queued} songs lined up, fresh first")
        } else {
            "smart shuffle — add songs with a and they come fresh first".into()
        },
    );
}

fn cycle_repeat(app: &mut App) {
    let next = app.audio_status.borrow().repeat.next();
    send(app, AudioCommand::SetRepeat(next));
    app.repeat = next;
    say(app, format!("Repeat: {}", next.label()));
}

fn step_eq(app: &mut App, step: i32) {
    let names = ting_core::EQ_PRESETS.iter().map(|p| p.name).collect::<Vec<_>>();
    let next = cycle(&names, &app.settings.eq, step);
    app.settings.eq = next.to_string();
    let _ = app.settings.save();
    send(app, AudioCommand::SetEq(next.to_string()));
    say(app, format!("Sound shape: {next}"));
}

/// Every palette in order; the album's own colours close the circle.
fn step_theme(app: &mut App, step: i32) {
    let mut names = ting_core::THEMES.iter().map(|t| t.name).collect::<Vec<_>>();
    names.push("album");
    let now = if album_theme_on() { "album" } else { THEME.read().name };
    set_theme(app, cycle(&names, now, step));
}

fn set_theme(app: &mut App, name: &str) {
    if name == "album" {
        start_album_theme_fallback();
    } else {
        disable_album_theme();
        apply_theme(name);
    }
    app.settings.theme = name.to_string();
    let _ = app.settings.save();
    crate::ui::gfx::forget_all();
    say(app, format!("theme: {name}"));
}

fn step_family(app: &mut App, step: i32) {
    let next = cycle(
        &["spectrum", "waveform", "oscilloscope"],
        app.visualizer.name(),
        step,
    );
    app.visualizer = VisualizerKind::from_name(next);
    app.show_visualizer = true;
    app.settings.visualizer = next.to_string();
    let _ = app.settings.save();
    say(app, format!("Visual: {}", app.visualizer.label()));
}

fn step_style(app: &mut App, step: isize) {
    // Styles belong to the spectrum; asking for one shows it.
    if app.visualizer != VisualizerKind::Spectrum {
        app.visualizer = VisualizerKind::Spectrum;
        app.settings.visualizer = "spectrum".into();
    } else {
        app.settings.viz_style = visual::style_after(&app.settings.viz_style, step).to_string();
    }
    let _ = app.settings.save();
    say(app, format!("Visuals: {}", app.settings.viz_style));
}

fn toggle_strip(app: &mut App) {
    app.show_visualizer = !app.show_visualizer;
    let text = if app.show_visualizer { "spectrum strip on" } else { "spectrum strip off" };
    say(app, text);
}

fn toggle_desktop_pill(app: &mut App) {
    app.desktop_pill_on = !app.desktop_pill_on;
    if app.desktop_pill_on {
        desktop_pill::spawn(app.desktop_pill.clone());
    }
    let text = if app.desktop_pill_on { "Desktop pill on" } else { "Desktop pill off" };
    say(app, text);
}

/// Park the pill in the next corner and remember it.
fn shift_pill_corner(app: &mut App, forward: bool) {
    let cur = desktop_pill::Corner::parse(&app.settings.pill.corner);
    park_pill(app, if forward { cur.next() } else { cur.prev() });
}

fn park_pill(app: &mut App, corner: desktop_pill::Corner) {
    app.settings.pill.corner = corner.as_str().to_string();
    app.desktop_pill.write().corner = corner;
    let _ = app.settings.save();
    say(app, format!("Pill parked {}", corner.as_str()));
}

fn step_speed(app: &mut App, step: i32) {
    const STEPS: [f32; 6] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
    let cur = app.audio_status.borrow().speed;
    let at = STEPS.iter().position(|s| (*s - cur).abs() < 0.01).unwrap_or(2) as i32;
    let next = STEPS[(at + step).clamp(0, 5) as usize];
    send(app, AudioCommand::SetSpeed(next));
    say(app, format!("Speed {next}x"));
}

fn toggle_sleep_at_end(app: &mut App) {
    let arm = !app.audio_status.borrow().sleep_at_end;
    set_sleep(app, 0);
    send(app, AudioCommand::SetSleepEnd(arm));
    let text = if arm { "Sleep at the end of this track" } else { "Sleep at end: off" };
    say(app, text);
}

/// Off, then 15, 30, 60 and 90 minutes.
fn cycle_sleep(app: &mut App) {
    let left = app
        .sleep_deadline
        .map(|d| d.saturating_duration_since(Instant::now()).as_secs().div_ceil(60));
    let mins = match left {
        None => 15,
        Some(0..=15) => 30,
        Some(16..=30) => 60,
        Some(31..=60) => 90,
        Some(_) => 0,
    };
    set_sleep(app, mins);
    say(
        app,
        if mins == 0 {
            "Sleep timer off".into()
        } else {
            format!("Sleep in {mins} minutes")
        },
    );
}

fn set_sleep(app: &mut App, mins: u64) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let on = mins > 0;
    app.sleep_deadline = on.then(|| Instant::now() + std::time::Duration::from_secs(mins * 60));
    send(app, AudioCommand::SetSleep(if on { now + mins * 60_000 } else { 0 }));
}

/// Execute a palette action by its stable label.
fn run_action(app: &mut App, action: &str) {
    let open_tab = |app: &mut App, tab: Tab| {
        app.goto(View::Player);
        app.tab = tab;
        app.focused_list = if tab == Tab::NowPlaying {
            FocusList::Live
        } else {
            FocusList::Sidebar
        };
    };
    match action {
        "Play / pause" => send(app, AudioCommand::PlayPause),
        "Next track" => send(app, AudioCommand::Next),
        "Previous track" => send(app, AudioCommand::Prev),
        "Shuffle queue" => smart_shuffle(app),
        "Repeat: cycle off / one / all" => cycle_repeat(app),
        "Mute / unmute" => toggle_mute(app),
        "Volume up" => adjust_volume(app, 0.1),
        "Volume down" => adjust_volume(app, -0.1),
        "Open player" => app.goto(View::Player),
        "Open visualizers" => app.goto(View::NowPlayingViz),
        "Open streaming" | "Now playing" => open_tab(app, Tab::NowPlaying),
        "Open settings" => app.goto(View::Settings),
        "Open discover" => app.goto(View::Discover),
        "Open listening stats" => app.goto(View::Stats),
        "Toggle spectrum strip" => toggle_strip(app),
        "Cycle visualizer" => step_family(app, 1),
        "Mini pill mode" => app.pill_mode = true,
        "Desktop pill window" => toggle_desktop_pill(app),
        "Output device" => open_device_chooser(app),
        "Fetch a link" => open_fetch_prompt(app),
        "Rescan library" => rescan_library(app),
        "Queue panel" => open_tab(app, Tab::Queue),
        "Lyrics view" => open_tab(app, Tab::Lyrics),
        "Speed up" => step_speed(app, 1),
        "Speed down" => step_speed(app, -1),
        "Cycle theme" => step_theme(app, 1),
        "Cycle equalizer" => step_eq(app, 1),
        "Look up lyrics again" => refetch_lyrics(app),
        "New playlist" => {
            app.playlist_prompt = Some(PlaylistPrompt::Name("create".into(), String::new()))
        }
        "Sleep: 15 minutes" => {
            set_sleep(app, 15);
            say(app, "Sleeping in 15 minutes");
        }
        "Sleep off" => {
            set_sleep(app, 0);
            send(app, AudioCommand::SetSleepEnd(false));
            say(app, "Sleep timer off");
        }
        "Help" => app.show_help = true,
        "Back to home" => {
            app.view_stack.clear();
            app.view = View::Splash;
        }
        "Quit" => app.should_quit = true,
        _ => {
            if let Some(secs) = action.strip_prefix("Crossfade: ") {
                let secs = secs.trim_end_matches('s').parse().unwrap_or(0);
                app.settings.crossfade_secs = secs;
                let _ = app.settings.save();
                send(app, AudioCommand::SetCrossfade(secs));
                let text = if secs == 0 { "Crossfade off".into() } else { format!("Crossfade {secs}s") };
                say(app, text);
            } else if let Some(q) = action.strip_prefix("Quality: ") {
                app.settings.quality = q.to_string();
                let _ = app.settings.save();
                say(app, format!("Fetch quality: {q}"));
            }
        }
    }
}

pub fn rescan_library(app: &mut App) {
    let lib = app.library.clone();
    let dirs = app.settings.library_dirs();
    say(app, "Looking through your music folders…");
    let note_tx = app.scan_note_tx.clone();
    tokio::task::spawn_blocking(move || {
        let _ = note_tx.send(crate::library::rescan_into(&lib, &dirs));
    });
}

// ----------------------------------------------------------- paste, mouse

/// Text pasted into the terminal, delivered in one piece.
pub fn on_paste(app: &mut App, text: &str) {
    // One line, whatever was copied: these are all single-line fields.
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let text: String = text.chars().filter(|c| !c.is_control()).collect();
    if text.is_empty() || app.show_help {
        return;
    }
    if app.show_fetch_prompt {
        app.fetch_prompt_text.push_str(&text);
    } else if let Some(prompt) = &mut app.playlist_prompt {
        if let PlaylistPrompt::Name(_, name) = prompt {
            name.push_str(&text);
        }
    } else if app.search_open {
        app.search_query.push_str(&text);
        app.search_sel = 0;
    } else if app.palette_open {
        app.palette_query.push_str(&text);
        app.palette_sel = 0;
    } else if let Some(edit) = &mut app.tag_edit {
        let field = if edit.field == 0 { &mut edit.title } else { &mut edit.artist };
        field.push_str(&text);
    } else if let Some(prompt) = &mut app.settings_prompt {
        prompt.push_str(&text);
    } else if app.view == View::Player && app.tab == Tab::NowPlaying {
        app.focused_list = FocusList::Live;
        app.live.query.push_str(&text);
        live_changed(app);
    } else if crate::search::is_link(&text) {
        // A link pasted anywhere can only mean one thing.
        app.pill_mode = false;
        open_fetch_prompt(app);
        app.fetch_prompt_text = text;
    }
}

/// How far across `r` column `x` is, 0..=1.
fn across(r: Rect, x: u16) -> f64 {
    ((x.saturating_sub(r.x)) as f64 / r.width.saturating_sub(1).max(1) as f64).clamp(0.0, 1.0)
}

pub fn on_mouse(app: &mut App, me: MouseEvent) {
    let (x, y) = (me.column, me.row);
    let hit = app.fx.at(x, y);
    match me.kind {
        MouseEventKind::ScrollUp => wheel(app, hit.map(|h| h.1), -1),
        MouseEventKind::ScrollDown => wheel(app, hit.map(|h| h.1), 1),
        MouseEventKind::Down(MouseButton::Left) => press(app, hit, x),
        MouseEventKind::Down(MouseButton::Right) => {
            // Right-click lines a track up instead of playing it.
            if let Some((_, hit)) = hit {
                let track = match hit {
                    Hit::SideRow(i) if app.selected_sidebar != SidebarSection::TopArtists => {
                        app.visible_tracks.get(i).cloned()
                    }
                    Hit::DetailRow(i) => app.detail_tracks.get(i).cloned(),
                    Hit::LiveRow(i) => match app.fx.live_rows.get(i) {
                        Some(crate::ui::fx::LiveRow::Local(t)) => Some(t.clone()),
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(t) = track {
                    say(app, format!("Queued “{}”", t.title));
                    send(app, AudioCommand::AddToQueue(t));
                }
            }
        }
        MouseEventKind::Drag(MouseButton::Left) => match app.fx.drag {
            Some((r, Hit::Seek)) => app.fx.scrub = Some(across(r, x)),
            Some((r, Hit::Volume)) => set_volume(app, volume_at(r, x)),
            None if app.pill_mode => {
                // Whichever quarter the pointer is in becomes the corner:
                // dragging feels like parking it by hand.
                let (w, h) = app.fx.screen;
                let corner = match (x < w / 2, y < h / 2) {
                    (true, true) => "top-left",
                    (false, true) => "top-right",
                    (true, false) => "bottom-left",
                    (false, false) => "bottom-right",
                };
                if app.settings.pill.corner != corner {
                    park_pill(app, desktop_pill::Corner::parse(corner));
                }
            }
            _ => {}
        },
        MouseEventKind::Up(MouseButton::Left) => {
            app.fx.drag = None;
            if let Some(at) = app.fx.scrub.take() {
                seek_to(app, at);
            }
        }
        _ => {}
    }
}

fn volume_at(r: Rect, x: u16) -> f32 {
    if x < r.x {
        return 0.0;
    }
    ((x - r.x + 1) as f32 / r.width.max(1) as f32).min(1.0)
}

fn seek_to(app: &mut App, at: f64) {
    let total = app.audio_status.borrow().total_secs;
    if total > 0.0 {
        send(app, AudioCommand::Seek(at * total));
    }
}

fn wheel(app: &mut App, hit: Option<Hit>, step: i32) {
    let by = |sel: usize, len: usize| -> usize {
        // Long lists move faster; short ones stay precise.
        let step = if len > 40 { step * 3 } else { step };
        (sel as i32 + step).clamp(0, len.saturating_sub(1) as i32) as usize
    };
    if app.device_chooser_open {
        app.device_sel = by(app.device_sel, app.device_list.len());
    } else if app.search_open {
        app.search_sel = by(app.search_sel, app.search_kinds.len());
    } else if app.palette_open {
        let n = overlays::action_matches(&app.palette_query, usize::MAX).len();
        app.palette_sel = by(app.palette_sel, n);
    } else if dialog_open(app) {
        // Nothing in the others scrolls, and nothing behind them should.
    } else {
        match hit {
            Some(Hit::SideRow(_)) => {
                app.selected_index = by(app.selected_index, app.visible_tracks.len())
            }
            Some(Hit::LiveRow(_) | Hit::SearchBox) => {
                app.live.sel = by(app.live.sel, app.fx.live_rows.len())
            }
            Some(Hit::QueueRow(_)) => {
                let n = app.audio_status.borrow().queue.len();
                app.queue_sel = by(app.queue_sel, n);
            }
            Some(Hit::DetailRow(_)) => {
                app.detail_sel = by(app.detail_sel, app.detail_tracks.len())
            }
            Some(Hit::DiscoverRow(_)) => {
                let n = crate::ui::discover::picks(app).len();
                app.fx.pick = by(app.fx.pick, n);
            }
            Some(Hit::SettingRow(_)) => app.settings_sel = by(app.settings_sel, ROWS.len()),
            Some(Hit::Seek) => send(app, AudioCommand::SeekBy(-5.0 * step as f64)),
            _ => adjust_volume(app, -0.05 * step as f32),
        }
    }
}

fn press(app: &mut App, hit: Option<(Rect, Hit)>, x: u16) {
    let enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
    let Some((rect, hit)) = hit else {
        // Outside an open box: the natural way to dismiss it.
        if app.show_help {
            app.show_help = false;
        } else if app.tag_edit.is_none() && dialog_open(app) {
            close_dialogs(app);
        }
        return;
    };
    match hit {
        Hit::Panel => {
            if app.show_help {
                app.show_help = false;
            }
        }
        // In boxes and settings the first click points, the second acts.
        Hit::PaletteRow(i) if app.palette_sel == i => palette_key(app, enter),
        Hit::PaletteRow(i) => app.palette_sel = i,
        Hit::SearchRow(i) if app.search_sel == i => search_enter(app),
        Hit::SearchRow(i) => app.search_sel = i,
        Hit::DeviceRow(i) if app.device_sel == i => device_key(app, enter),
        Hit::DeviceRow(i) => app.device_sel = i,
        Hit::PlaylistRow(i) if app.palette_sel == i => playlist_key(app, enter),
        Hit::PlaylistRow(i) => app.palette_sel = i,
        Hit::SettingRow(i) if app.settings_sel == i => {
            settings_key(app, &enter);
        }
        Hit::SettingRow(i) => app.settings_sel = i,

        Hit::Tab(tab) => {
            if app.view != View::Player {
                app.goto(View::Player);
            }
            app.tab = tab;
            app.focused_list = FocusList::Tabs;
        }
        Hit::SearchBox => {
            app.tab = Tab::NowPlaying;
            app.focused_list = FocusList::Live;
        }
        Hit::LiveRow(i) => {
            app.focused_list = FocusList::Live;
            app.live.sel = i;
            // A row was chosen, so this is never about the text above it.
            if !crate::search::is_link(&app.live.query) {
                live_enter(app);
            }
        }
        Hit::SideRow(i) => {
            app.selected_index = i;
            if app.tab != Tab::Queue {
                app.focused_list = FocusList::Sidebar;
            }
            open_side_row(app);
        }
        Hit::Section(s) => set_section(app, s),
        Hit::QueueRow(i) => {
            app.queue_sel = i;
            let row = app.audio_status.borrow().queue.get(i).cloned();
            if let Some(t) = row {
                send(app, AudioCommand::Play(t));
                send(app, AudioCommand::QueueRemove(i));
            }
        }
        Hit::DetailRow(i) => {
            app.detail_sel = i;
            detail_key(app, &enter);
        }
        Hit::DiscoverRow(i) => {
            app.fx.pick = i;
            discover_key(app, &enter);
        }
        Hit::HomePill(i) => {
            app.pill_index = i;
            open_home_pill(app);
        }
        Hit::Go(view) => app.goto(view),
        Hit::Lyric(at) => send(app, AudioCommand::Seek(at)),
        Hit::Seek => {
            let at = across(rect, x);
            app.fx.drag = Some((rect, hit));
            // Only a drag scrubs; a plain click has already landed.
            app.fx.scrub = None;
            seek_to(app, at);
        }
        Hit::Volume => {
            app.fx.drag = Some((rect, hit));
            set_volume(app, volume_at(rect, x));
        }
        Hit::Prev => send(app, AudioCommand::Prev),
        Hit::PlayPause => send(app, AudioCommand::PlayPause),
        Hit::Next => send(app, AudioCommand::Next),
        Hit::VizStyle => {
            // The strip has one look per family; the big pictures have
            // several, so there a click walks the styles.
            let big = app.view == View::NowPlayingViz || app.tab == Tab::Visual;
            if big && app.visualizer == VisualizerKind::Spectrum {
                step_style(app, 1);
            } else {
                step_family(app, 1);
            }
        }
    }
}

//! Live song search: YouTube Music's own catalogue for remote rows, the
//! library for local ones, all merged into one list. Queries are typed
//! as you go (the UI debounces and cancels stale requests); this module
//! runs the network work off the UI thread and never stores a database.

use serde_json::Value;
use std::sync::{LazyLock, Mutex};
use ting_core::Track;

#[derive(Clone, Debug, Default)]
pub struct Song {
    pub ytid: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_secs: Option<u32>,
    pub views: Option<u64>,
    /// Square cover the catalogue returned for this song: the real album
    /// art, never a video still.
    pub thumb: Option<String>,
}

impl Song {
    pub fn duration_label(&self) -> String {
        match self.duration_secs {
            Some(s) => format!("{}:{:02}", s / 60, s % 60),
            None => "—".to_string(),
        }
    }
    pub fn plays_label(&self) -> Option<String> {
        let v = self.views?;
        Some(if v >= 1_000_000_000 {
            format!("{:.1}B plays", v as f64 / 1e9)
        } else if v >= 1_000_000 {
            format!("{:.1}M plays", v as f64 / 1e6)
        } else if v >= 1_000 {
            format!("{:.0}K plays", v as f64 / 1e3)
        } else {
            format!("{v} plays")
        })
    }
    pub fn watch_url(&self) -> String {
        format!("https://music.youtube.com/watch?v={}", self.ytid)
    }
}

#[derive(Clone, Debug)]
pub enum SearchEvent {
    /// Live catalogue rows for `seq` (out-of-order replies are dropped by
    /// the UI when the seq moved on).
    Remote {
        seq: u64,
        songs: Vec<Song>,
    },
    RemoteFailed {
        seq: u64,
        error: String,
    },
    /// The session's popular list (empty query).
    Popular {
        songs: Vec<Song>,
    },
    PopularFailed {
        error: String,
    },
}

#[derive(Clone, Debug)]
pub struct SearchRequest {
    pub seq: u64,
    pub query: String,
}

/// Every keystroke that survives the debounce lands here; one task, one
/// in-flight request, stale ones are simply superseded by `seq`.
pub async fn search_loop(
    mut rx: tokio::sync::mpsc::UnboundedReceiver<SearchRequest>,
    tx: tokio::sync::mpsc::UnboundedSender<SearchEvent>,
) {
    while let Some(req) = rx.recv().await {
        let tx = tx.clone();
        tokio::spawn(async move {
            if req.query.trim().is_empty() {
                let result = tokio::task::spawn_blocking(popular_songs_cached).await;
                match result {
                    Ok(Ok(songs)) => {
                        let _ = tx.send(SearchEvent::Popular { songs });
                    }
                    Ok(Err(e)) => {
                        let _ = tx.send(SearchEvent::PopularFailed { error: e });
                    }
                    Err(_) => {
                        let _ = tx.send(SearchEvent::PopularFailed {
                            error: "the catalogue did not answer".into(),
                        });
                    }
                }
                return;
            }
            let q = req.query.clone();
            let result = tokio::task::spawn_blocking(move || ytmusic_search(&q)).await;
            match result {
                Ok(Ok(mut songs)) => {
                    // A query of nothing but a typo can come back empty
                    // even with YouTube's own correction; ask the
                    // suggestion endpoint once and retry with its answer.
                    if songs.is_empty() {
                        if let Ok(hint) = suggestions_for(&req.query) {
                            if !hint.is_empty() && !hint.eq_ignore_ascii_case(req.query.trim()) {
                                if let Ok(more) = ytmusic_search(&hint) {
                                    songs = more;
                                }
                            }
                        }
                    }
                    let _ = tx.send(SearchEvent::Remote {
                        seq: req.seq,
                        songs,
                    });
                }
                Ok(Err(e)) => {
                    let _ = tx.send(SearchEvent::RemoteFailed {
                        seq: req.seq,
                        error: e,
                    });
                }
                Err(_) => {
                    let _ = tx.send(SearchEvent::RemoteFailed {
                        seq: req.seq,
                        error: "the catalogue did not answer".into(),
                    });
                }
            }
        });
    }
}

const SEARCH_URL: &str = "https://music.youtube.com/youtubei/v1/search?prettyPrint=false";
const SUGGEST_URL: &str =
    "https://music.youtube.com/youtubei/v1/music/get_search_suggestions?prettyPrint=false";
/// Songs only (not videos): the params the catalogue expects for that.
const SONGS_PARAMS: &str = "EgWKAQIIAWoKEAkQBRAKEAMQBA%3D%3D";

fn context_body(query_key: &str, query: &str, extra: Option<(&str, &str)>) -> Value {
    let mut obj = serde_json::json!({
        "context": {
            "client": {
                "clientName": "WEB_REMIX",
                "clientVersion": "1.20241127.01.00",
                "hl": "en"
            }
        }
    });
    obj[query_key] = Value::String(query.to_string());
    if let Some((k, v)) = extra {
        obj[k] = Value::String(v.to_string());
    }
    obj
}

fn post_json(url: &str, body: &Value) -> Result<Value, String> {
    let resp = ureq::post(url)
        .set("Content-Type", "application/json")
        .set("Origin", "https://music.youtube.com")
        .set("User-Agent", "ting")
        .timeout(std::time::Duration::from_secs(8))
        .send_json(body.clone())
        .map_err(|e| format!("catalogue: {e}"))?;
    resp.into_json::<Value>()
        .map_err(|e| format!("catalogue: {e}"))
}

/// Search the songs catalogue; typo corrected by YouTube's own engine.
pub fn ytmusic_search(query: &str) -> Result<Vec<Song>, String> {
    let body = context_body("query", query, Some(("params", SONGS_PARAMS)));
    let value = post_json(SEARCH_URL, &body)?;
    Ok(parse_search_json(&value))
}

/// YouTube's own "did you mean" for the query.
pub fn suggestions_for(input: &str) -> Result<String, String> {
    let body = context_body("input", input, None);
    let value = post_json(SUGGEST_URL, &body)?;
    Ok(parse_first_suggestion(&value).unwrap_or_default())
}

/// Pull the song rows out of a catalogue search response. The row shape
/// is `musicResponsiveListItemRenderer` with a title column, an
/// "artist • album • m:ss" column, and often a plays column.
pub fn parse_search_json(root: &Value) -> Vec<Song> {
    let mut rows = Vec::new();
    collect_key(root, "musicResponsiveListItemRenderer", &mut rows);
    let mut songs = Vec::new();
    for row in rows {
        let Some(ytid) = first_string(row, "videoId") else {
            continue;
        };
        let cols = flex_columns(row);
        let title = cols.first().cloned().unwrap_or_default();
        if title.trim().is_empty() {
            continue;
        }
        let mut artist = String::new();
        let mut album = String::new();
        let mut duration_secs = None;
        if let Some(second) = cols.get(1) {
            let mut parts: Vec<String> = second
                .split('•')
                .map(|p| p.trim().to_string())
                .filter(|p| !p.is_empty())
                .collect();
            if let Some(last) = parts.last() {
                if let Some(secs) = parse_mmss(last) {
                    duration_secs = Some(secs);
                    parts.pop();
                }
            }
            artist = parts.first().cloned().unwrap_or_default();
            album = parts.get(1).cloned().unwrap_or_default();
        }
        let views = cols
            .get(2)
            .and_then(|c| c.split_whitespace().next())
            .and_then(parse_compact_number);
        songs.push(Song {
            ytid,
            title: title.trim().to_string(),
            artist,
            album,
            duration_secs,
            views,
            thumb: row_thumb(row),
        });
    }
    songs.dedup_by(|a, b| a.ytid == b.ytid);
    songs
}

/// Largest square cover the row carries (catalogue thumbs are square
/// crops; a wider one is still the album art, never a video frame).
fn row_thumb(row: &Value) -> Option<String> {
    let thumbs = row
        .get("thumbnail")
        .and_then(|t| t.get("musicThumbnailRenderer"))
        .and_then(|t| t.get("thumbnail"))
        .and_then(|t| t.get("thumbnails"))
        .and_then(|t| t.as_array())?;
    let mut best: Option<(&str, u64)> = None;
    for t in thumbs {
        let Some(url) = t.get("url").and_then(|u| u.as_str()) else {
            continue;
        };
        let w = t.get("width").and_then(|w| w.as_u64()).unwrap_or(0);
        let h = t.get("height").and_then(|h| h.as_u64()).unwrap_or(u64::MAX);
        if w == 0 || w != h {
            continue; // only square crops qualify
        }
        if best.map(|(_, bw)| w > bw).unwrap_or(true) {
            best = Some((url, w));
        }
    }
    best.map(|(u, _)| u.to_string())
}

fn flex_columns(row: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let Some(cols) = row.get("flexColumns").and_then(|c| c.as_array()) else {
        return out;
    };
    for c in cols {
        let runs = c
            .get("musicResponsiveListItemFlexColumnRenderer")
            .and_then(|r| r.get("text"))
            .and_then(|t| t.get("runs"))
            .and_then(|r| r.as_array());
        let Some(runs) = runs else { continue };
        let text: String = runs
            .iter()
            .filter_map(|r| r.get("text").and_then(|t| t.as_str()))
            .collect();
        out.push(text);
    }
    out
}

fn parse_mmss(text: &str) -> Option<u32> {
    let (m, s) = text.split_once(':')?;
    let m: u32 = m.trim().parse().ok()?;
    let s: u32 = s.trim().parse().ok()?;
    if s >= 60 {
        return None;
    }
    Some(m * 60 + s)
}

fn parse_compact_number(text: &str) -> Option<u64> {
    let t = text.trim().to_ascii_lowercase();
    let (num, mult) = match t.chars().last()? {
        'b' => (&t[..t.len() - 1], 1_000_000_000f64),
        'm' => (&t[..t.len() - 1], 1_000_000f64),
        'k' => (&t[..t.len() - 1], 1_000f64),
        _ => (t.as_str(), 1.0),
    };
    let n: f64 = num.replace(',', "").parse().ok()?;
    Some((n * mult) as u64)
}

fn first_string(node: &Value, key: &str) -> Option<String> {
    if let Value::Object(map) = node {
        if let Some(Value::String(s)) = map.get(key) {
            if !s.is_empty() {
                return Some(s.clone());
            }
        }
        for v in map.values() {
            if let Some(found) = first_string(v, key) {
                return Some(found);
            }
        }
    } else if let Value::Array(list) = node {
        for v in list {
            if let Some(found) = first_string(v, key) {
                return Some(found);
            }
        }
    }
    None
}

fn collect_key<'a>(node: &'a Value, key: &str, out: &mut Vec<&'a Value>) {
    if let Value::Object(map) = node {
        for (k, v) in map {
            if k == key {
                out.push(v);
            }
            collect_key(v, key, out);
        }
    } else if let Value::Array(list) = node {
        for v in list {
            collect_key(v, key, out);
        }
    }
}

fn parse_first_suggestion(root: &Value) -> Option<String> {
    let mut out = Vec::new();
    collect_key(root, "searchSuggestionsSectionRenderer", &mut out);
    for section in out {
        let mut runs = Vec::new();
        collect_key(section, "runs", &mut runs);
        for r in runs {
            if let Some(list) = r.as_array() {
                for item in list {
                    if let Some(text) = item.get("text").and_then(|t| t.as_str()) {
                        let trimmed = text.trim();
                        if !trimmed.is_empty() && trimmed.chars().count() > 2 {
                            return Some(trimmed.to_string());
                        }
                    }
                }
            }
        }
    }
    None
}

const POPULAR_URL: &str = "https://datasets-server.huggingface.co/rows?dataset=maitf/yt-music-indexonly-filtered&config=default&split=train&offset=0&length=50";

fn popular_cache() -> &'static Mutex<Option<Vec<Song>>> {
    static CACHE: LazyLock<Mutex<Option<Vec<Song>>>> = LazyLock::new(|| Mutex::new(None));
    &CACHE
}

/// The empty-box list: the dataset's view-ranked rows, cached per session.
pub fn popular_songs_cached() -> Result<Vec<Song>, String> {
    if let Ok(cache) = popular_cache().lock() {
        if let Some(hit) = cache.as_ref() {
            return Ok(hit.clone());
        }
    }
    let resp = ureq::get(POPULAR_URL)
        .set("User-Agent", "ting")
        .timeout(std::time::Duration::from_secs(8))
        .call()
        .map_err(|e| format!("popular: {e}"))?;
    let value: Value = resp.into_json().map_err(|e| format!("popular: {e}"))?;
    let songs = parse_popular_json(&value);
    if songs.is_empty() {
        return Err("popular list was empty".into());
    }
    if let Ok(mut cache) = popular_cache().lock() {
        *cache = Some(songs.clone());
    }
    Ok(songs)
}

/// Rows endpoint shape: {"rows":[{"row":{ytid,title,duration,views,
/// album:[id,name],artists:[{name}]}}]}
pub fn parse_popular_json(root: &Value) -> Vec<Song> {
    let mut songs = Vec::new();
    let Some(rows) = root.get("rows").and_then(|r| r.as_array()) else {
        return songs;
    };
    for r in rows {
        let row = r.get("row").unwrap_or(r);
        let Some(ytid) = row.get("ytid").and_then(|v| v.as_str()) else {
            continue;
        };
        let title = row
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if title.trim().is_empty() {
            continue;
        }
        let artist = row
            .get("artists")
            .and_then(|a| a.as_array())
            .and_then(|a| a.first())
            .and_then(|a| a.get("name"))
            .and_then(|n| n.as_str())
            .unwrap_or("")
            .to_string();
        let album = row
            .get("album")
            .and_then(|a| a.as_array())
            .and_then(|a| a.get(1))
            .and_then(|n| n.as_str())
            .unwrap_or("")
            .to_string();
        let duration_secs = row
            .get("duration")
            .and_then(|d| d.as_u64())
            .map(|d| d as u32);
        let views = row.get("views").and_then(|v| v.as_u64());
        songs.push(Song {
            ytid: ytid.to_string(),
            title,
            artist,
            album,
            duration_secs,
            views,
            thumb: None,
        });
    }
    songs
}

/// A pasted link is a download request, not a search.
pub fn is_link(text: &str) -> bool {
    let t = text.trim().to_ascii_lowercase();
    if t.starts_with("http://") || t.starts_with("https://") {
        return true;
    }
    const HOSTS: &[&str] = &[
        "youtube.com",
        "youtu.be",
        "music.youtube.com",
        "open.spotify.com",
        "spotify.link",
        "music.apple.com",
        "soundcloud.com",
        "on.soundcloud.com",
        "tidal.com",
        "deezer.com",
    ];
    HOSTS.iter().any(|h| t.contains(h))
}

/// Merge the library's fuzzy matches with the live remote rows: locals
/// first, normal colour; remotes after, greyed until downloaded.
pub enum RowRef<'a> {
    Local(&'a Track),
    Remote(&'a Song),
}

pub fn merged_rows<'a>(
    query: &str,
    tracks: &'a [Track],
    remote: &'a [Song],
    downloaded: &std::collections::HashSet<String>,
    local_limit: usize,
) -> Vec<RowRef<'a>> {
    let mut out = Vec::new();
    if !query.trim().is_empty() {
        let mut scored: Vec<(i32, &Track)> = tracks
            .iter()
            .filter_map(|t| {
                let hay = format!(
                    "{} {} {}",
                    t.title,
                    t.artist,
                    t.album.as_str()
                );
                let score = match_score(query, &hay)?;
                Some((score, t))
            })
            .collect();
        scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        for (_, t) in scored.into_iter().take(local_limit) {
            out.push(RowRef::Local(t));
        }
    }
    for s in remote {
        if downloaded.contains(&s.ytid) {
            continue;
        }
        out.push(RowRef::Remote(s));
    }
    out
}

/// Typo-tolerant match: subsequence score, plus a per-word edit-distance
/// fallback so missing or wrong letters still find the song.
pub fn match_score(query: &str, haystack: &str) -> Option<i32> {
    if query.trim().is_empty() {
        return None;
    }
    if let Some(score) = crate::fuzzy::fuzzy_score(query, haystack) {
        return Some(score + 24);
    }
    // Word-level tolerance: every query word must roughly match some
    // word of the haystack (edit distance within 2 for 5+ letter words).
    let hay_words: Vec<String> = haystack
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| w.to_string())
        .collect();
    let mut total = 0i32;
    for qw in query
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
    {
        let allowed = if qw.len() >= 5 { 2 } else { 1 };
        let best = hay_words
            .iter()
            .map(|hw| edit_distance(qw, hw))
            .min()
            .unwrap_or(usize::MAX);
        if best > allowed {
            return None;
        }
        total += 8 - best as i32;
    }
    Some(total)
}

fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.len().abs_diff(b.len()) > 2 {
        return 99;
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0usize; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        cur[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = if ca == cb { 0 } else { 1 };
            cur[j + 1] = (prev[j] + cost).min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn search_fixture() -> Value {
        serde_json::json!({
            "contents": {
                "twoColumnSearchResultsRenderer": {
                    "primaryContents": {
                        "sectionListRenderer": {
                            "contents": [{
                                "musicShelfRenderer": {
                                    "contents": [
                                        {
                                            "musicResponsiveListItemRenderer": {
                                                "playlistItemData": { "videoId": "Fb3j_yuFh1s" },
                                                "thumbnail": { "musicThumbnailRenderer": { "thumbnail": {
                                                    "thumbnails": [
                                                        { "url": "https://img.example/dna-w60.jpg", "width": 60, "height": 60 },
                                                        { "url": "https://img.example/dna-w544.jpg", "width": 544, "height": 544 },
                                                        { "url": "https://img.example/dna-video.jpg", "width": 640, "height": 360 }
                                                    ] } } },
                                                "flexColumns": [
                                                    { "musicResponsiveListItemFlexColumnRenderer": {
                                                        "text": { "runs": [ { "text": "DNA." } ] } } },
                                                    { "musicResponsiveListItemFlexColumnRenderer": {
                                                        "text": { "runs": [
                                                            { "text": "Kendrick Lamar" },
                                                            { "text": " • " },
                                                            { "text": "DAMN. COLLECTORS EDITION." },
                                                            { "text": " • " },
                                                            { "text": "3:06" }
                                                        ] } } },
                                                    { "musicResponsiveListItemFlexColumnRenderer": {
                                                        "text": { "runs": [ { "text": "508M plays" } ] } } }
                                                ]
                                            }
                                        },
                                        {
                                            "musicResponsiveListItemRenderer": {
                                                "overlay": { "musicItemThumbnailOverlayRenderer": {
                                                    "content": { "musicPlayButtonRenderer": {
                                                        "playNavigationEndpoint": { "watchEndpoint": { "videoId": "4NRXx6U8ABQ" } }
                                                    } } } },
                                                "flexColumns": [
                                                    { "musicResponsiveListItemFlexColumnRenderer": {
                                                        "text": { "runs": [ { "text": "Blinding Lights" } ] } } },
                                                    { "musicResponsiveListItemFlexColumnRenderer": {
                                                        "text": { "runs": [
                                                            { "text": "The Weeknd" },
                                                            { "text": " • " },
                                                            { "text": "After Hours" },
                                                            { "text": " • " },
                                                            { "text": "3:22" }
                                                        ] } } }
                                                ]
                                            }
                                        }
                                    ]
                                }
                            }]
                        }
                    }
                }
            }
        })
    }

    #[test]
    fn parses_song_rows_with_all_fields() {
        let songs = parse_search_json(&search_fixture());
        assert_eq!(songs.len(), 2);
        assert_eq!(songs[0].ytid, "Fb3j_yuFh1s");
        assert_eq!(songs[0].title, "DNA.");
        assert_eq!(songs[0].artist, "Kendrick Lamar");
        assert_eq!(songs[0].album, "DAMN. COLLECTORS EDITION.");
        assert_eq!(songs[0].duration_secs, Some(186));
        assert_eq!(songs[0].views, Some(508_000_000));
        // The square catalogue cover, largest crop, never the 16:9 still.
        assert_eq!(
            songs[0].thumb.as_deref(),
            Some("https://img.example/dna-w544.jpg")
        );
        // videoId can live in the overlay when playlistItemData is absent.
        assert_eq!(songs[1].ytid, "4NRXx6U8ABQ");
        assert_eq!(songs[1].duration_label(), "3:22");
        assert_eq!(
            songs[1].watch_url(),
            "https://music.youtube.com/watch?v=4NRXx6U8ABQ"
        );
    }

    #[test]
    fn popular_rows_parse_and_label() {
        let fixture = serde_json::json!({
            "rows": [
                { "row": {
                    "ytid": "J7p4bzqLvCw",
                    "title": "Blinding Lights",
                    "duration": 202,
                    "views": 722000000u64,
                    "album": ["MPREb_mV9I3IKlaZK", "Blinding Lights"],
                    "artists": [ { "name": "The Weeknd", "subs": 36100000 } ]
                } }
            ]
        });
        let songs = parse_popular_json(&fixture);
        assert_eq!(songs.len(), 1);
        assert_eq!(songs[0].artist, "The Weeknd");
        assert_eq!(songs[0].album, "Blinding Lights");
        assert_eq!(songs[0].duration_label(), "3:22");
        assert_eq!(songs[0].plays_label().as_deref(), Some("722.0M plays"));
    }

    #[test]
    fn links_are_recognised_in_every_flavour() {
        assert!(is_link(
            "https://open.spotify.com/track/4cOdK2wGLETKBW3PvgPWqT"
        ));
        assert!(is_link("youtu.be/dQw4w9WgXcQ"));
        assert!(is_link("https://music.apple.com/us/album/x/1"));
        assert!(is_link("soundcloud.com/artist/track"));
        assert!(!is_link("blinding lights"));
        assert!(!is_link("kendric lamar dna"));
    }

    fn tracks() -> Vec<Track> {
        let mut dna = Track::local(std::path::PathBuf::from("dna.mp3"));
        dna.title = "DNA.".into();
        dna.artist = "Kendrick Lamar".into();
        dna.album = "DAMN.".into();
        let mut blinding = Track::local(std::path::PathBuf::from("blinding.mp3"));
        blinding.title = "Blinding Lights".into();
        blinding.artist = "The Weeknd".into();
        blinding.album = "After Hours".into();
        let mut other = Track::local(std::path::PathBuf::from("other.mp3"));
        other.title = "Slow Orchard".into();
        other.artist = "Magic Scout".into();
        vec![dna, blinding, other]
    }

    #[test]
    fn typo_queries_find_their_song_first() {
        let lib = tracks();
        for (query, want) in [
            ("kendric lamar dna", "DNA."),
            ("blindng lights", "Blinding Lights"),
            ("kendrick lamar", "DNA."),
            ("blnding lghts", "Blinding Lights"),
        ] {
            let rows = merged_rows(query, &lib, &[], &Default::default(), 3);
            match rows.first() {
                Some(RowRef::Local(t)) => {
                    assert_eq!(t.title, want, "query {query:?} should rank {want:?} first")
                }
                _ => panic!("query {query:?} found no local match"),
            }
        }
    }

    #[test]
    fn downloaded_remote_rows_disappear_and_locals_come_first() {
        let lib = tracks();
        let remote = vec![
            Song {
                ytid: "aaa".into(),
                title: "Blinding Lights".into(),
                ..Default::default()
            },
            Song {
                ytid: "bbb".into(),
                title: "Save Your Tears".into(),
                ..Default::default()
            },
        ];
        let mut downloaded = std::collections::HashSet::new();
        downloaded.insert("aaa".to_string());
        let rows = merged_rows("blinding lights", &lib, &remote, &downloaded, 3);
        let kinds: Vec<&str> = rows
            .iter()
            .map(|r| match r {
                RowRef::Local(_) => "local",
                RowRef::Remote(_) => "remote",
            })
            .collect();
        assert_eq!(kinds.first(), Some(&"local"), "locals rank first");
        assert!(
            !rows
                .iter()
                .any(|r| matches!(r, RowRef::Remote(s) if s.ytid == "aaa")),
            "the downloaded song no longer shows greyed"
        );
        assert_eq!(kinds.iter().filter(|k| **k == "remote").count(), 1);
    }
}

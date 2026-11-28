//! Lyrics fetching: embedded tags first, then a privacy-friendly sync-lyrics
//! service (lrclib.net) as fallback. Results cache to disk so repeat plays
//! are offline-safe. All network access happens on background threads; the
//! UI thread never blocks and shows the plain-tag lyric if present.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const CACHE_FILE: &str = "lyrics-cache.json";
const API: &str = "https://lrclib.net/api/search";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LyricsHit {
    pub plain: Option<String>,
    pub synced: Option<String>,
}

pub type LyricsCache = HashMap<String, LyricsHit>;

pub fn cache_path() -> std::path::PathBuf {
    ting_core::ting_dir().join(CACHE_FILE)
}

pub fn load_cache() -> LyricsCache {
    std::fs::read(cache_path())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn save_cache(cache: &LyricsCache) {
    let _ = ting_core::paths::ensure_ting_dir();
    if let Ok(bytes) = serde_json::to_vec(cache) {
        let tmp = cache_path().with_extension("tmp");
        if std::fs::write(&tmp, bytes).is_ok() {
            let _ = std::fs::rename(&tmp, cache_path());
        }
    }
}

/// Search lyrics for a track. Blocking; call from a worker thread.
/// Returns (synced, plain) when either is found.
pub fn fetch_from_network(title: &str, artist: &str) -> Option<(Option<String>, Option<String>)> {
    let url = format!(
        "{API}?track_name={}&artist_name={}",
        urlencode(title),
        urlencode(artist),
    );
    let body = http_get(&url)?;
    let hits: Vec<LrcHit> = serde_json::from_str(&body).ok()?;
    let best = hits
        .into_iter()
        .find(|h| h.synced_lyrics.is_some() || h.plain_lyrics.is_some())?;
    Some((best.synced_lyrics, best.plain_lyrics))
}

#[derive(Deserialize)]
struct LrcHit {
    #[serde(default)]
    synced_lyrics: Option<String>,
    #[serde(default)]
    plain_lyrics: Option<String>,
}

fn http_get(url: &str) -> Option<String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(6))
        .build();
    let resp = agent.get(url).call().ok()?;
    if resp.status() != 200 {
        return None;
    }
    resp.into_string().ok()
}

fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urlencode_encodes_spaces_and_specials() {
        assert_eq!(urlencode("a b&c/d"), "a%20b%26c%2Fd");
    }

    #[test]
    fn cache_roundtrips_to_disk() {
        let mut cache = LyricsCache::new();
        cache.insert(
            "t1".into(),
            LyricsHit {
                plain: Some("line".into()),
                synced: None,
            },
        );
        save_cache(&cache);
        let mut loaded = load_cache();
        assert_eq!(
            loaded["t1"].plain.as_deref(),
            Some("line"),
            "disk cache roundtrip"
        );
        loaded.clear();
        save_cache(&loaded); // leave the shared cache clean for other tests
    }
}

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
/// Tries the configured fetch tool first (honouring the same download
/// backend the rest of the app uses), then the direct service. Either way
/// results are cached to disk on the UI side.
pub fn fetch_from_network(title: &str, artist: &str) -> Option<(Option<String>, Option<String>)> {
    if let Some(hit) = fetch_via_ratata(title, artist) {
        return Some(hit);
    }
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


/// Ask the fetch tool for lyrics. It may not be installed or may not offer
/// this feature; both cases simply fall through to the direct lookup.
fn fetch_via_ratata(title: &str, artist: &str) -> Option<(Option<String>, Option<String>)> {
    let engine = crate::engine::find_engine()?;
    let out = std::process::Command::new(engine)
        .arg("--lyrics")
        .arg("--title")
        .arg(title)
        .arg("--artist")
        .arg(artist)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    parse_ratata_lyrics(&String::from_utf8_lossy(&out.stdout))
}

/// Parse either raw text or a small `synced:` / `plain:` two-part response.
fn parse_ratata_lyrics(text: &str) -> Option<(Option<String>, Option<String>)> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if let (Some(a), Some(b)) = (text.find("synced:"), text.find("plain:")) {
        let (synced, plain) = if a < b {
            (&text[a + 7..b], &text[b + 6..])
        } else {
            (&text[b + 6..a], &text[a + 7..])
        };
        let synced = synced.trim();
        let plain = plain.trim();
        if synced.is_empty() && plain.is_empty() {
            return None;
        }
        return Some((
            if synced.is_empty() { None } else { Some(synced.to_string()) },
            if plain.is_empty() { None } else { Some(plain.to_string()) },
        ));
    }
    Some((None, Some(text.to_string())))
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
    fn ratata_lyrics_output_is_parsed() {
        let text = "synced: [00:01.00] hi
plain: hi";
        let (synced, plain) = parse_ratata_lyrics(text).expect("two-part output");
        assert!(synced.as_deref().is_some_and(|s| s.contains("00:01")));
        assert_eq!(plain.as_deref(), Some("hi"));
        assert!(parse_ratata_lyrics("").is_none());
        assert_eq!(
            parse_ratata_lyrics("just plain words").unwrap().1.as_deref(),
            Some("just plain words")
        );
    }

    #[test]
    fn cache_roundtrip_keeps_misses() {
        let mut cache: LyricsCache = HashMap::new();
        cache.insert("id".into(), LyricsHit { synced: None, plain: None });
        let json = serde_json::to_string(&cache).unwrap();
        let back: LyricsCache = serde_json::from_str(&json).unwrap();
        assert!(back["id"].plain.is_none(), "negative hit survives the cache");
    }
}

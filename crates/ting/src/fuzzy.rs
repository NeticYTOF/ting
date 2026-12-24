//! Tiny subsequence fuzzy matcher with a center-run bonus: enough scoring
//! for instant-as-you-type filtering over thousands of rows, no deps.

/// Score `needle` against `haystack` (case-insensitive, in order).
/// Higher is better; `None` when the needle isn't a subsequence.
pub fn fuzzy_score(needle: &str, haystack: &str) -> Option<i32> {
    if needle.is_empty() {
        return Some(0);
    }
    let needle = needle.to_lowercase();
    let hay = haystack.to_lowercase();
    let mut score = 0i32;
    let mut last_match: Option<usize> = None;
    let mut chars = needle.chars().peekable();
    if chars.peek().is_none() {
        return Some(0);
    }
    let hay_b: Vec<char> = hay.chars().collect();
    let mut hay_idx = 0usize;
    for nc in chars {
        let mut found: Option<usize> = None;
        while hay_idx < hay_b.len() {
            if hay_b[hay_idx] == nc {
                found = Some(hay_idx);
                break;
            }
            hay_idx += 1;
        }
        let pos = found?;
        // Consecutive-run bonus.
        if let Some(prev) = last_match {
            if pos == prev + 1 {
                score += 4;
            }
        }
        // Word-start bonus.
        if pos == 0 || hay_b[pos - 1] == ' ' || hay_b[pos - 1] == '/' || hay_b[pos - 1] == '-' {
            score += 3;
        }
        score += 1;
        last_match = Some(pos);
        hay_idx = pos + 1;
    }
    // The letters as typed, in one piece, beat the same letters scattered;
    // best of all when the text opens with them.
    if hay.contains(&needle) {
        score += 4 * needle.chars().count() as i32;
        if hay.starts_with(&needle) {
            score += 6;
        }
    }
    // Prefer shorter haystacks when the match quality is similar.
    score -= hay.chars().count() as i32 / 16;
    Some(score)
}

/// Rank `items` by fuzzy score and return the indices of the best matches.
pub fn fuzzy_filter<'a, I: IntoIterator<Item = &'a str>>(
    needle: &str,
    items: I,
    limit: usize,
) -> Vec<usize> {
    let mut scored: Vec<(i32, usize)> = items
        .into_iter()
        .enumerate()
        .filter_map(|(i, item)| fuzzy_score(needle, item).map(|s| (s, i)))
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.truncate(limit);
    scored.into_iter().map(|(_, i)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_in_order_and_ranks_word_starts() {
        assert!(fuzzy_score("abc", "abcd").is_some());
        assert!(fuzzy_score("abc", "acb").is_none());
        let whole = fuzzy_score("ing", "ting").unwrap();
        let spaced = fuzzy_score("ing", "noting ing").unwrap();
        assert!(whole >= spaced);
        assert!(fuzzy_score("", "anything").is_some());
    }

    #[test]
    fn whole_words_beat_scattered_letters() {
        let items = ["So An Integral Lie Song", "The Sail", "Sailing"];
        assert_eq!(fuzzy_filter("sail", items, 3), [2, 1, 0]);
    }

    #[test]
    fn filter_keeps_best_matches() {
        let items = ["sine-test", "another", "sine-wave", "zzz"];
        let hits = fuzzy_filter("sine", items, 2);
        assert_eq!(hits.len(), 2);
        assert_eq!(items[hits[0]], "sine-test");
        assert_eq!(items[hits[1]], "sine-wave");
    }
}

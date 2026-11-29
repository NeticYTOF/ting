//! Built-in themes: one accent that tints the whole glyph UI, plus the
//! base bg/dim pair. All presets lean AMOLED-dark (true-black or near-black).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Theme {
    pub name: &'static str,
    /// (r, g, b) accent.
    pub accent: (u8, u8, u8),
    /// (r, g, b) muted text.
    pub dim: (u8, u8, u8),
    /// (r, g, b) app background.
    pub bg: (u8, u8, u8),
}

pub const THEMES: &[Theme] = &[
    Theme {
        name: "contrast",
        accent: (255, 231, 76),
        dim: (168, 176, 190),
        bg: (0, 0, 0),
    },

    Theme {
        name: "midnight",
        accent: (122, 162, 247),
        dim: (96, 104, 128),
        bg: (18, 20, 28),
    },
    Theme {
        name: "amoled",
        accent: (133, 215, 245),
        dim: (86, 96, 112),
        bg: (0, 0, 0),
    },
    Theme {
        name: "magma",
        accent: (255, 128, 92),
        dim: (110, 92, 90),
        bg: (12, 8, 8),
    },
    Theme {
        name: "moss",
        accent: (140, 216, 140),
        dim: (88, 108, 92),
        bg: (8, 14, 10),
    },
    Theme {
        name: "orchid",
        accent: (200, 150, 255),
        dim: (104, 92, 128),
        bg: (14, 10, 20),
    },
    Theme {
        name: "sakura",
        accent: (255, 145, 190),
        dim: (120, 98, 112),
        bg: (16, 10, 14),
    },
    Theme {
        name: "tide",
        accent: (64, 224, 208),
        dim: (88, 118, 124),
        bg: (7, 12, 14),
    },
];

pub fn theme_by_name(name: &str) -> Option<Theme> {
    THEMES.iter().copied().find(|t| t.name == name)
}

impl Theme {
    pub fn next(self) -> Theme {
        let idx = THEMES.iter().position(|t| *t == self).unwrap_or(0);
        THEMES[(idx + 1) % THEMES.len()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_themes_unique_names_and_cycle_wraps() {
        let mut seen = std::collections::HashSet::new();
        for t in THEMES {
            assert!(seen.insert(t.name), "duplicate theme name {}", t.name);
        }
        let first = THEMES[0];
        let mut cur = first;
        for _ in 0..THEMES.len() {
            cur = cur.next();
        }
        assert_eq!(cur, first, "cycling wraps to the first theme");
    }

    #[test]
    fn lookup_by_name_finds_and_misses() {
        assert_eq!(theme_by_name("amoled").unwrap().name, "amoled");
        assert!(theme_by_name("nope").is_none());
    }
}

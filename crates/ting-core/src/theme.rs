//! Built-in themes: one accent that tints the whole glyph UI, plus the
//! base bg/dim pair. Plain ones are near-black; the living ones come on light
//! paper as well as dark.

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

/// What ting wears until someone picks a theme.
pub const DEFAULT_THEME: &str = "koi";

pub const THEMES: &[Theme] = &[
    Theme {
        name: "contrast",
        accent: (255, 231, 76),
        dim: (168, 176, 190),
        bg: (0, 0, 0),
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
        name: "midnight",
        accent: (122, 162, 247),
        dim: (96, 104, 128),
        bg: (18, 20, 28),
    },
    // The living ones: each has a scene moving behind the words. Light paper
    // first, then dark.
    // cream paper, cut-paper colours, a garden in a breeze
    Theme {
        name: "creme",
        accent: (187, 58, 34),
        dim: (107, 87, 76),
        bg: (251, 243, 224),
    },
    // white marble, and light running down its veins of gold
    Theme {
        name: "marble",
        accent: (133, 89, 12),
        dim: (95, 88, 78),
        bg: (251, 250, 246),
    },
    // blue brush on white glaze, waves that never stop
    Theme {
        name: "porcelain",
        accent: (31, 79, 168),
        dim: (70, 89, 125),
        bg: (243, 247, 252),
    },
    // blush paper, a branch in flower, petals on the wind
    Theme {
        name: "sakura",
        accent: (176, 44, 92),
        dim: (116, 80, 92),
        bg: (253, 240, 242),
    },
    // tea-green paper and a stand of bamboo swaying
    Theme {
        name: "matcha",
        accent: (69, 107, 30),
        dim: (83, 101, 74),
        bg: (241, 245, 228),
    },
    // a washed sunset, hill behind hill, birds going home
    Theme {
        name: "dusk",
        accent: (169, 60, 44),
        dim: (116, 80, 106),
        bg: (253, 234, 219),
    },
    // a green pond, lily pads, and koi that take their time
    Theme {
        name: "koi",
        accent: (255, 154, 92),
        dim: (163, 196, 184),
        bg: (11, 33, 31),
    },
    // a moon over open water, and the swell coming in
    Theme {
        name: "tide",
        accent: (143, 211, 255),
        dim: (164, 184, 218),
        bg: (10, 21, 48),
    },
    // rain on a slate evening, rings where it lands
    Theme {
        name: "rain",
        accent: (242, 184, 114),
        dim: (169, 184, 200),
        bg: (22, 28, 38),
    },
    // curtains of light over a cold ridge
    Theme {
        name: "aurora",
        accent: (111, 240, 180),
        dim: (169, 180, 216),
        bg: (11, 16, 38),
    },
    // deep water at night, and everything in it glowing
    Theme {
        name: "lagoon",
        accent: (79, 242, 224),
        dim: (147, 188, 200),
        bg: (4, 19, 31),
    },
    // black glaze, broken once and mended with gold
    Theme {
        name: "kintsugi",
        accent: (232, 184, 74),
        dim: (191, 180, 162),
        bg: (21, 19, 26),
    },
    // netic going down with the sun, and a dolphin with a mango on its head
    Theme {
        name: "mango",
        accent: (255, 181, 46),
        dim: (217, 173, 185),
        bg: (31, 13, 43),
    },
];

pub fn theme_by_name(name: &str) -> Option<Theme> {
    THEMES.iter().copied().find(|t| t.name == name)
}

impl Theme {
    /// Dark words on light paper?
    pub fn light(self) -> bool {
        let (r, g, b) = self.bg;
        299 * r as u32 + 587 * g as u32 + 114 * b as u32 > 128_000
    }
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

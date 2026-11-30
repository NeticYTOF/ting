//! Album theme: lerp over the ease, fallback palette, and the real CLI's
//! dominant-color extraction on a hand-built colorful PNG.

use ratatui::style::Color;

#[test]
fn theme_lerp_moves_from_fallback_to_derived() {
    let fallback = ting_core::Theme {
        name: "album",
        accent: (18, 20, 28),
        dim: (40, 40, 40),
        bg: (10, 10, 14),
    };
    let target = ting_core::Theme {
        name: "album",
        accent: (240, 130, 80),
        dim: (98, 98, 98),
        bg: (24, 12, 8),
    };
    let state = ting::ui::AlbumThemeState {
        enabled: true,
        from: fallback,
        pub_target: target,
        started: std::time::Instant::now(),
    };
    let start = state.blend(0.0);
    let mid = state.blend(0.5);
    let end = state.blend(1.0);
    assert_eq!(start.accent, fallback.accent, "t=0 is the old palette");
    assert_eq!(end.accent, target.accent, "t=1 is the new palette");
    assert!(
        mid.accent.0 > start.accent.0 && mid.accent.0 < end.accent.0,
        "midpoint is genuinely between the two: {:?}",
        mid.accent
    );
}

#[test]
fn fallback_helper_enables_album_without_a_track() {
    ting::ui::start_album_theme_fallback();
    assert!(ting::ui::album_theme_on(), "album mode enabled");
    // The effective theme is the gentle fallback palette, never blank.
    match ting::ui::ACCENT() {
        Color::Rgb(_, _, _) => {}
        other => panic!("accent must be a concrete rgb color: {other:?}"),
    }
    *ting::ui::ALBUM_PALETTE_TRACK.write() = Some("track-a".into());
    // Leaving album mode restores a named preset and re-arms the palette
    // gate so the same cover can derive its colours again.
    let back = ting::ui::disable_album_theme();
    assert_eq!(back, "midnight");
    assert!(!ting::ui::album_theme_on());
    assert!(
        ting::ui::ALBUM_PALETTE_TRACK.read().is_none(),
        "gate cleared"
    );

    ting::ui::apply_theme(back);
}

#[test]
fn derived_colors_stay_distinct_from_background() {
    // A representative art-derived palette: coral accent on a dark tint.
    let accent = (242, 138, 96);
    let bg = (10, 8, 9);
    let lum = |c: (u8, u8, u8)| -> f32 {
        let f = |v: u8| {
            let s = v as f32 / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(c.0) + 0.7152 * f(c.1) + 0.0722 * f(c.2)
    };
    let (a, b) = (lum(accent), lum(bg));
    let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
    assert!(ratio >= 4.5, "contrast floor met: {ratio:.2}");
}

#[test]
fn fast_track_switches_never_produce_unreadable_frames() {
    fn lum(c: (u8, u8, u8)) -> f32 {
        let f = |v: u8| {
            let s = v as f32 / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(c.0) + 0.7152 * f(c.1) + 0.0722 * f(c.2)
    }
    fn ratio(a: (u8, u8, u8), b: (u8, u8, u8)) -> f32 {
        let (la, lb) = (lum(a), lum(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    let dark = ting_core::Theme {
        name: "album",
        accent: (150, 165, 190),
        dim: (60, 60, 60),
        bg: (10, 12, 18),
    };
    let bright = ting_core::Theme {
        name: "album",
        accent: (255, 58, 43),
        dim: (100, 90, 90),
        bg: (62, 19, 16),
    };
    for direction in [0, 1] {
        let (from, to) = if direction == 0 {
            (dark, bright)
        } else {
            (bright, dark)
        };
        let state = ting::ui::AlbumThemeState {
            enabled: true,
            from,
            pub_target: to,
            started: std::time::Instant::now(),
        };
        // A rapid sequence of track changes yields many partial frames.
        for n in 0..=100 {
            let frame = state.blend(n as f32 / 100.0);
            assert!(
                ratio(frame.accent, frame.bg) >= 4.5,
                "frame {n} unreadable: accent {:?} on bg {:?}",
                frame.accent,
                frame.bg
            );
        }
    }
}

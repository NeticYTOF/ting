# Changelog

All notable changes to ting are recorded here. Versions follow semantic
versioning; unreleased work accumulates at the top until a tag is cut.


## 0.2.0 — 2026-12-06 · first public release

- Full-screen visualizer reworked into distinct space-to-violet bars with
  smooth sub-cell tops, 1-column gutters, unified backgrounds and slow
  peak-hold marks, still animated by the playback clock.
- Splash, help and command palette cleared their backgrounds; help gained a
  fixed key column and the palette shows result counts and selection.
- Queue reads as an aligned table (rank, title, artist).
- Search compacted to a 72×14 overlay with result counts and whole hints.
- Settings show scroll position and hidden-row hints at 140×40.
- Discover sections now show item counts with dotted rules.
- Playlist prompts right-align the save mark; the tag editor clips values
  inside a label column.
- Settings use one grouped row order for labels, cursor movement and hints;
  the library header clips with an ellipsis and filters keep the highlighted
  row. Help now lists the real `[ ]`, `>`/`G`/`B`/`!`, `=`/`:`, `+`/`-`,
  `0`, and `E` keys, and clears the frame behind it.
- Footer hints show only the keys that matter on the current screen.
- README accuracy pass: theme count, progress line and tag-edit keys now match
  the running app.
- Empty artist/album detail pages now explain how to go back.
- Empty Discover sections explain how to fill them; seek/volume feedback
  verified at 80×24 and 120×40, with a bogus 0× speed indicator fixed.
- Idle CPU re-measured at ~0.6% of one core while paused.
- Album theme: rapid track-switch frames keep a 4.5:1 contrast floor.
- Lyrics lookup tries the fetch tool before the direct service, caches
  misses and hits, and `l` starts a fresh lookup.
- First-run 20-second tour, skippable and remembered.
- Mouse: click tabs, list rows and visualizer style; wheel scrolls lists.
- Library: folder watch, duplicate-safe scans and reversible tag editing.
- Lyrics: manual sync offset with Ctrl-[ / Ctrl-] while the Lyrics tab is open.
- Discover view: recently added, most played and rediscover from local stats.
- Accessibility: high-contrast theme, reduced motion and ASCII-only art.
- Pill message on unsupported displays points to the in-app pill.
- Player wave now shows remaining time alongside elapsed and total.
- Warmer toast copy across queue, EQ and visualizer changes.

## 0.2.0

- Full-screen Now Playing visualizer with wordmark, tabs, grouped sidebar,
  centered cover art, filled spectrum, volume wedge and progress line.
- Visualizer styles: filled, bars, mirrored and wave (`V` cycles, saved).
- Album theme derived from cover art with smooth easing and a contrast floor.
- Sleep timer (15/30/60/90 min and end-of-track) and 0.5–2× playback speed.
- Playlists: create, rename, delete with undo, m3u import/export, counts.
- Search: tracks by title/artist/album, playlists, commands, URL fetch.
- Windows global media keys; lyrics from embedded tags and `.lrc` sidecars.
- 10k-track cache decode benchmark (~20 ms) and warm rescan (~0.78 s).

## 0.1.0

- Initial workspace: `ting-core`, `ting` and the pluggable `ting-art` CLI.
- Splash and player layouts, audio engine, library cache, pill modes, themes,
  command palette, synced lyrics and Linux support.

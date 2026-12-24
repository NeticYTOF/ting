# Changelog

All notable changes to ting are recorded here. Versions follow semantic
versioning; unreleased work accumulates at the top until a tag is cut.


## Unreleased


## 0.3.0 — 2026-12-24

### Smoother
- Everything that moves now runs at 60 frames a second: bars, progress line,
  lyrics, fades. When nothing moves, nothing is redrawn.
- Lists draw only the rows on screen. A 10,000-song library costs the same
  per frame as a small one, about half a millisecond.
- Songs play on into each other without a gap, and seeking no longer stalls
  the interface.

### Living themes
- Thirteen new themes with a scene moving behind the whole app: creme, marble,
  porcelain, sakura, matcha, dusk, koi, tide, rain, aurora, lagoon, kintsugi
  and mango. They replace the plain sakura and tide.
- Koi is the theme ting starts with. A theme you already picked stays.
- The first six are light: dark ink on paper, on every screen.
- The scene dims itself behind words so they stay readable, and keeps off
  covers and dialogs. Bars and the progress line use the theme's own colours.
- Reduced motion keeps the picture and stops it moving.

### New look
- A top bar on every screen: Player, Discover, Stats and Settings, by click or
  with `1` to `4`.
- The playing track has a panel lit in the theme's colours (the cover's own in
  album mode), with the art on it instead of in a wire frame.
- In a window with room for it, the cover is larger and the spectrum plays
  right beside it in the same panel, which leaves more rows for the lists.
- The row a highlight leaves cools down softly, and the words about a new song
  fade in. Reduced motion turns both off.
- A dock across the bottom holds the sound line, what comes next, the
  transport and the keys, in the same place on every tab.
- The library sits on its own raised panel, and an empty search box shows your
  most played and newest songs instead of nothing.
- Stats has large figures, a week of bars, and cards for artists and tracks.
- Settings previews every theme in its own colours and the visualizer live.
- The command list shows the key for each command.
- Full-screen show: the cover sits above the title and the visual fills the
  rest of the window. All styles share one look with the strip and the tab.
- The oscilloscope draws the actual sound; the waveform shows the last few
  seconds of loudness.
- Synced lyrics fade with distance from the line being sung. Click a line to
  go there.
- Discover stands its shelves side by side; rows can be chosen and played.
- Bars always end flush with the edge, hints show whole or not at all.

### Mouse and keys
- Drag the progress line or the volume. Right-click a song to queue it.
- Paste works in every text box; a link pasted anywhere opens the fetch prompt.
- `,` and `.` shift lyrics.

### Fixed
- Capital letters and AltGr characters could not be typed in the tag editor,
  prompts and search.
- Pasted text ran as shortcuts; a `q` in it could quit the app.
- Enter on the Queue tab played a library song instead of the queued one.
- Arrow keys and Enter moved and played a hidden list on other screens.
- Clicks landed on the wrong row once a list had scrolled.
- Ctrl-C did nothing while a dialog was open.
- Search showed too few matches and ranked scattered letters above whole words.
- A playlist created from "add to playlist" came out empty.
- One click on the progress line jumped twice.
- Skipping quickly could leave the previous song's cover or colours up, and a
  song without a cover kept showing the last one.
- An unreadable cover was decoded again on every frame.
- Several links fetched at once raced each other; they now go one at a time.
- Settings are written in one step, so a crash cannot leave half a file.
- Folders passed on the command line no longer replace the saved ones.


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

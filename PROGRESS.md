# PROGRESS

## Done — visual polish pass (140×40 reference)
   - Visualizer: distinct sky-to-violet bars, smooth sub-cell tops, 1-column
     gutters, unified bar backgrounds, slow peak-hold marks; buffer-level tests.
   - Splash/help/palette/queue/search/settings/discover/playlist/tag-edit pass
     committed; smaller sizes degrade cleanly through the existing four-size suites.
   - Settings use grouped one-line rows with identity-keyed hints; library sort
     and filters keep the same source and selected track; help and footers list
     only real, current keys; empty and error states name the recovery key.
   - Final polish (2026-11-29): Esc returns from settings to the view it came
     from; Recent keeps the whole library snapshot after sort/filter changes
     (`>` / `G` / `!`); help and handler now name `= :` for speed so `-` no
     longer appears twice; the queue footer owns the `J/K` hint while the panel
     keeps its list keys; `a` on two rows is proven to queue both tracks;
     splash names a missing folder and its `o` fix. Settings keeps one hint
     in the footer. Overlay and footer truth tests pass at 140×40.
   - Final render pass (2026-11-30): tour wraps and centres at every size;
     splash copy, tabs, art and toast stay clear; Streaming has its own frame;
     search keeps one hint; player rows and tall art fit; help, modals and
     toasts size to content without leaking player glyphs; stats, settings,
     discover, pill and palette padding is consistent. Rendered-buffer tests
     cover 100×30, 140×40 and 180×50.
   - Final five fix pass (2026-11-30): the tour box is centred with art
     clearance; Streaming and Visualizers have distinct framed screens; large
     splash art does not repeat source rows; the 100×30 tagline has a gap; the
     search overlay clears its backdrop. Rendered-buffer tests cover all sizes.
- Rust workspace: `ting-core` (paths, settings, library, playlists, stats, scrobbles,
  theme, eq, m3u), `ting` (TUI + engine), `ting-art` (pluggable cover-art CLI with
  `--palette`). Clippy-clean on Windows; 19 test suites green including a 10k rescan guard.
- Linux first-class: XDG paths, cfg-gated Win32 backend, graceful pill degrade on
  Wayland-only, install.sh + desktop entry, README build/verify commands — all
  verified live on Ubuntu via WSL.
- Audio engine: symphonia decode -> 48 kHz stereo -> cpal; full transport, smart
  shuffle (unheard first), queue with reorder/remove/clear/save-as-playlist,
  repeat modes, preload-next, silent-clock fallback, gapless crossfade, sleep
  timer, hot device switching, EQ presets. Windows media keys (play/pause, next,
  prev) register globally via a Win32 message-loop thread; graceful no-op elsewhere.
- Full-screen Now Playing visualizer: wordmark + dotted tabs, grouped sidebar
  (hidden under 90 cols), centered cover art and titles, a big filled spectrum
  with a bright top edge and gravity-shaped falloff, separate volume wedge with
  percent, thin progress line, accent-colored hint footer. Verified at 80×24,
  120×30, 140×40, 200×50 with no overflow.
- Spectrum analysis: 32 log-spaced bands with a real Hz→bin mapping so bass is
  visible; tests feed 55 Hz and 8 kHz sines through the analyzer.
- Lyrics: embedded USLT (tag and raw ID3 scan), SYLT (decoded to LRC timestamps),
  Vorbis `LYRICS` / MP4 `©lyr` through the Lyrics item key, plus `.lrc` sidecar;
  synced lines highlight in time.
- Album theme coverage: dark, bright and grayscale cover tests enforce a
  4.5:1 contrast floor; grayscale falls back to a visible neutral accent.
- Themes: seven presets plus `album` — dominant colors from the current cover
  art via a weighted quantized histogram, 500 ms smoothstep transition, WCAG
  4.5:1 contrast floor, fallback palette without art. Settings screen rows for
  theme, visualizer style, cover art on/off; all persisted in `settings.json`.
- Player tabs now use the same menu-pill language as the splash screen.
- Help: every key compacted into one readable overlay that fits 80x24,
  including new sleep/speed/style/undo bindings, guarded by render tests.
- Progress: elapsed / remaining / total on both the visualizer and the player
  wave, guarded at 80 columns.
- Progress (visualizer): elapsed / remaining / total on one thin line,
  kept within 80 columns and guarded by render tests.
- Search: live fuzzy matching across title, artist and album text plus
  playlists and commands, with URL links handled as fetch requests.
- Error states: missing art CLI now shows a kind "no cover art" note instead
  of a stuck spinner; no raw paths leak into the panel.
- Robustness: 7 tests covering missing/broken files, 250-file bad-tag library,
  offline lyrics, missing fetch binary, and hot device change to a nonexistent
  output. Clippy clean across all targets and tests.
- Equalizer: flat / bass boost / vocal / treble / late night presets applied as
  one-pole band gains in the output callback, cycled with `E` and persisted.
- Online fetch: paste a URL into the search overlay and press Enter; ratata
  downloads it with progress lines and recovery-friendly failures in the overlay.
- Visualizer styles: filled (default), bars, mirrored, and wave in the
  full-screen view; `V` cycles and the choice persists in settings. All four
  guarded at 80×24 / 120×30 / 140×40 / 200×50 with no overflow.
- Gapless/crossfade: next track preloaded for gapless playback by default;
  optional 2/4/8-second crossfade persisted in settings and applied live.
- Sleep/speed: wall-clock sleep (15/30/60/90 min) plus end-of-track sleep,
  a compact on-screen indicator (zzz / speed), and smooth 0.5–2× playback
  with interpolated resampling.
- Playlists: create, rename, delete with undo, add selected/playing track,
  reorder, m3u import/export, counts in the sidebar header, chooser keys for
  rename/delete/export.
- TUI depth: synced lyrics, visualizer trio, fuzzy search across tracks/playlists/
  commands, command palette, queue panel, playlists, artist/album detail pages,
  stats with glyph charts, per-view help, in-app and desktop pill, mouse seek/volume.
- Friendliness: polite filenames, clipped columns with ellipsis, warm empty/loading/
  error copy in every view, recovery hint in every failure path, `--help` and
  `--help-keys` on the CLI.
- Performance: tag cache (per-file mtime) so rescans skip unchanged files,
  cached sorted/filtered lists, indexed per-frame lookups — guarded by a
  10k-track rescan test.


## Final UI reference
- Reference/default design size: 140×40. All layouts tune for this first;
  80×24–120×34 only need clean degradation (no clipping, overlap, or hints cut
  mid-word).

## Performance notes (10k-track library, measured on this workstation)
- Cold scan of 10k fake files: ~2.32 s; warm rescan through the tag cache:
  ~0.78 s. Cache file ~1.88 MB, JSON decode back into memory: ~20 ms.
- Cached startup path (settings + 10k library decode) measured ~25 ms,
  well under the 150 ms budget; guarded by a test.
- Full-screen visualizer reuses its row string buffers across frames instead
  of allocating fresh strings on every redraw.
- The event loop blocks on input/status changes rather than polling, so a
  paused, idle player uses essentially no CPU.
- Click-to-seek is wired to the dotted progress line on both splash and player,
  with key seek on the arrow keys.
- Per-frame cost is bounded: cached sorted/filtered lists, one HashMap for
  scrobble lookups, and indexed spectrum/queue rendering.

- First-run tour with skippable, remembered 20-second overlay.
- Mouse: tabs, list rows, list scrolling, visualizer style click and wave seek.
- Library: folder watcher (5s poll), duplicate-safe scans, safe tag editor with undo.
- Fetch quality: per-source overrides (generic categories) in settings;
  the settings list scrolls so all rows remain reachable on 30-row screens.
- Search: album and artist results open their detail pages from one overlay.
  Search result kinds tracked per row so Enter does the right thing.
- Streaming: generic source chips are selectable tabs (←→) and Enter starts
  a fetch from the chosen source, closing the last TUI checklist gap.
- Fetch failures: friendly messages replace raw URLs and tool diagnostics in
  toasts and the search overlay; tested for missing tool and empty result.

## TUI depth checklist (BRIEF lines 38–47)
- Synced lyrics: tag/sidecar/network sources, scrolling highlight, offset keys.
- Visualizers: spectrum, waveform, oscilloscope, filled/bars/mirrored/wave.
- Fuzzy search: tracks by title/artist/album, whole albums, artists, playlists,
  commands, live filtering.
- Streaming sources: first-class source tabs with keyboard selection.
- Progress: elapsed, remaining and total; seek by keys or click.
- Volume: visible meter, mute toggle, wheel control.
- Menu pills, tab pills and glyph section headers on every screen.
- Queue: reorder, remove, shuffle, repeat off/one/all.
- Playlists: create, rename, delete with undo, add selected/playing track.
- Beyond: gapless/crossfade, per-source quality, mini pill, command palette.

## Verification
- Linux cross-check (WSL Ubuntu 24.04): `cargo test --workspace` 22 suites
  green including all render tests; `cargo clippy --workspace` zero warnings.
  Idle CPU (re-measured on the current build): a paused player consumed
  3 scheduler ticks over 5 seconds (~0.6% of one core) in WSL, measured
  from `/proc/<pid>/stat` after a 3-second settle.
  10k-track perf notes above.
- On Windows use `CARGO_BUILD_JOBS=1` (or 2) when linking many test binaries;
  full parallel jobs can exhaust the OS paging file.
- Final end-to-end pass: `cargo build --release` succeeds, `cargo test --workspace`
  green, the release binary runs (`--version` → 0.2.0, `--help` shows the
  catchline), WSL Ubuntu 24.04 reports 22 green suites and a clean clippy
  run, and README keys/themes/progress details match the app.

- Lyrics: ratata-first lookup, disk cache and a refetch key (`l`).

## New-user walkthrough notes
Automated first-run walkthrough (`tests/new_user.rs`): fresh config, empty
library, folder added, play, search, queue, playlist creation, lyrics, theme
cycle and pill. Rough edges found and fixed:
- An empty library now points straight to `o` to add a folder.
- Search overlay documents that a pasted link becomes a fetch request.
- Lyrics misses name the refetch key instead of leaving a dead end.
- Themed hints and help list every added key (verified by render tests).

## Done — pre-polish baseline
Final verified code commit: `8824e7c`. The player is polished and complete
for the brief: audio engine, library cache, all views, themes, lyrics,
visualizers, playlists, sleep/speed, mouse and keyboard control, Linux parity,
friendly copy and docs all pass the end-to-end checks above. Known optional
follow-ups are listed under Next; none block shipping.

## Next
- Real waveform visualizer from ring-buffer samples (currently band-derived).
- X11 desktop pill drawing beyond the current graceful stub.
- Cross-platform media keys ( macOS / Linux MPRIS ) if desired.

## Blocked
- Nothing.

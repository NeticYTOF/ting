# PROGRESS

## Done
- Public GitHub repo: https://github.com/NeticYTOF/ting (all commits authored as NeticYTOF).
- Rust workspace: `ting-core` (paths, settings, library, playlists, stats, scrobbles,
  theme), `ting` (TUI + engine), `ting-art` (pluggable cover-art CLI).
  Workspace compiles with zero warnings; 9 test suites green.
- Library: recursive scan, tag metadata, JSON cache, rescan, empty-list fallback,
  version-cached snapshot so redraws never clone the library.
- Audio engine: symphonia decode -> 48 kHz stereo -> cpal; play/pause/skip/prev/seek/
  volume/mute/shuffle/queue/history; queue reorder + remove; repeat off/one/all;
  preload-next from queue; 40 ms tick auto-advance; silent-clock fallback; gapless
  crossfade (0/2/4/8 s tail mix); sleep timer auto-pause; hot output-device switching
  with stream rebuild, position preserved.
- TUI depth: synced lyrics (LRC highlight, plain fallback, network fallback to a
  sync-lyrics service, disk-cached, non-blocking), visualizer trio (`c`), instant
  fuzzy search (`/`), command palette (`;`/`i`/Ctrl-P), queue panel (J/K/x/s/e),
  playlists (N/P overlays, persisted), volume meter + mute, streaming view with
  source chips + live fetch log, crossfade and quality palette setters, per-view
  keybind help (`?`), settings editor screen (`o`), themes (`T` cycles five
  AMOLED-leaning presets, colors live).
- Daily-listening features: scrobble-style persisted play history with relative
  times in Recent; sleep timer header countdown; device chooser (`d`).
- Mini pill mode: in-TUI collapsed pill (`m`) with persisted corner parking;
  desktop always-on-top pill (`M`) with artwork glyphs, title, live spectrum.
- Fetch integration: ratata CLI with quality flags, fetch log, play-after-fetch.
- Art: half-block truecolor CLI; ANSI SGR parsed to styled spans; per-track refresh.
- Play stats persisted (`play-stats.json`) powering Top Tracks/Artists across restarts.

## Next
- Equalizer presets (bass boost / vocal / flat) applied in the output callback.
- Now-playing presence web-hook: POST track changes to a user-configured URL.
- First-run onboarding polish: detect empty settings and guide to `o` + `F`.

## Blocked
- Nothing.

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
- Surface and sound: equalizer presets (`E` cycles flat / bass boost / vocal /
  treble / late night, one-pole three-band split in the output callback, persisted,
  applied at startup); now-playing presence web-hook (settings row `o` → Presence,
  fire-and-forget POST on every track change); first-run welcome steps on the
  splash empty state (F / o guidance).
- Mini pill mode: in-TUI collapsed pill (`m`) with persisted corner parking;
  desktop always-on-top pill (`M`) with artwork glyphs, title, live spectrum.
- Fetch integration: ratata CLI with quality flags, fetch log, play-after-fetch.
- Art: half-block truecolor CLI; ANSI SGR parsed to styled spans; per-track refresh.
- Play stats persisted (`play-stats.json`) powering Top Tracks/Artists across restarts.

## Next
- Live release-run pass exercising the newest surfaces (settings rows, EQ, themes).
- Media-key support on Windows (play/pause/next via raw input) if feasible.
- Per-track art in the desktop pill (feed art rows through the panel state).

## Blocked
- Nothing.

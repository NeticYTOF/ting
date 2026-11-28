# PROGRESS

## Done
- Public GitHub repo: https://github.com/NeticYTOF/ting (all commits authored as NeticYTOF).
- Rust workspace: `ting-core` (paths, settings, library, playlists, stats, scrobbles,
  theme, eq, m3u import), `ting` (TUI + engine), `ting-art` (pluggable cover-art CLI).
  Zero warnings on Windows and Linux (WSL-verified); 11 test suites green,
  including a 10k-track rescan guard.
- Linux first-class: XDG paths, cfg-gated Win32 backend (windows dep is
  target-gated), graceful pill degrade on Wayland-only, install.sh with
  desktop entry, README build+verify commands, all cross-checked on Ubuntu.
- Audio engine: symphonia decode -> 48 kHz stereo -> cpal; play/pause/skip/
  prev/seek/volume/mute/shuffle/smart shuffle/queue/history/reorder/remove;
  repeat off/one/all; preload-next; auto-advance; silent-clock fallback;
  gapless crossfade; sleep timer; hot device switching; one-pole EQ presets.
- TUI depth: synced lyrics (+ network fallback, disk-cached), visualizer trio
  with breathing idle, fuzzy + jump search, command palette, queue panel,
  playlists (reorder/undo-delete/m3u import), stats page with glyph charts,
  artist/album detail pages, per-view help, themes, mini + desktop pill,
  mouse seek/volume, friendly scan-warning surfacing, audio-state hint,
  artwork that re-renders on resize.
- Friendliness: polite titles from filenames, clipped columns, friendly
  section headers, coping copy for empty/missing/offline paths everywhere.

## Next
- Feed real art rows into the desktop pill window (art flows to the Win32
  surface through the shared pill state today; wire the spawn to call the
  art CLI and paint glyph rows into the window).
- Media keys on Windows (play/pause/next/prev via raw input).
- More theme presets + a theme preview row in settings.
- Waveform visualizer driven by real ring-buffer samples rather than bands.

## Blocked
- Nothing.

# PROGRESS

## Done
- Public GitHub repo: https://github.com/NeticYTOF/ting (all commits authored as NeticYTOF).
- Rust workspace: `ting-core` (paths, settings, library, playlists, stats, scrobbles,
  theme, eq, m3u), `ting` (TUI + engine), `ting-art` (pluggable cover-art CLI).
  Clippy-clean on Windows; 11 test suites green including a 10k rescan guard.
- Linux first-class: XDG paths, cfg-gated Win32 backend, graceful pill degrade on
  Wayland-only, install.sh + desktop entry, README build/verify commands — all
  verified live on Ubuntu via WSL.
- Audio engine: symphonia decode -> 48 kHz stereo -> cpal; full transport, smart
  shuffle (unheard first), queue with reorder/remove/clear/save-as-playlist,
  repeat modes, preload-next, silent-clock fallback, gapless crossfade, sleep
  timer, hot device switching, EQ presets.
- TUI depth: synced lyrics (tag + network), visualizer trio with breathing idle,
  one search overlay across tracks + playlists + commands, command palette,
  artist/album detail pages, stats with glyph charts, per-view keybind help now
  listing every key accurately, six themes (`T`), in-app + desktop pill with
  compact/expanded modes, mouse seek/volume.
- Friendliness: polite filenames, clipped columns, sentence-like section
  headers (`recently playing · 42 · by name`), warm empty/missing/offline copy,
  recovery hint in every failure path, `--help`/`--help-keys` on the CLI.
- Performance: tag cache (per-file mtime) so rescans skip unchanged files,
  cached sorted/filtered lists, indexed per-frame lookups — guarded by a
  10k-track rescan test.

## Next
- Drag-to-move for the in-app pill (mouse delta is wired; hook drag events to
  corner switching).
- Media keys on Windows.
- Real waveform visualizer from ring-buffer samples.

## Blocked
- Nothing.

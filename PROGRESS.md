# PROGRESS

## Done
- Public GitHub repo: https://github.com/NeticYTOF/ting (all commits authored as NeticYTOF).
- Rust workspace: `ting-core` (paths, settings, library, playlists), `ting` (TUI + engine),
  `ting-art` (pluggable cover-art CLI). Workspace compiles clean; 11 tests green.
- Library: recursive scan, tag metadata, JSON cache, rescan key, empty-list fallback.
- Audio engine: symphonia decode -> 48 kHz stereo -> cpal; play/pause/skip/prev/seek/volume/
  mute/shuffle/queue/history; queue reorder + remove commands; repeat off/one/all with
  history refill; preload-next consumed from queue; 40ms tick drives auto-advance;
  silent-clock fallback when no device; gapless crossfade (settings-driven 0/2/4/8 s tail
  mix from the preloaded next track).
- TUI: glyph motif on every screen — splash, player, visualizers, streaming; overlays
  render on top of any view.
- TUI depth (all committed):
  - Synced lyrics view: LRC `[mm:ss.xx]` parsing, active-line highlight, plain fallback.
  - Visualizer trio: spectrum bars, dotted/braille waveform, oscilloscope; `c` cycles.
  - Instant fuzzy search `/`: live-ranked results across the library; ENTER plays, `a` queues.
  - Command palette `;`/`i`/Ctrl-P: fuzzy action list incl. crossfade and quality setters.
  - Queue panel: selection, `J`/`K` reorder, `x` remove, shuffle, repeat-one/all.
  - Playlists: persisted `playlists.json`; `N` create/rename prompt, `P` add current track
    via fuzzy chooser overlay.
  - Volume meter `[▪▪⋅]`, mute toggle `0`, always-visible dotted wave with elapsed/total.
  - Crossfade setting + per-source quality picker (auto/hi/balanced) via palette,
    persisted to settings; quality flag passed to the fetch engine.
  - Streaming view: source chips for every supported service, fetch callout,
  - live fetch log, wave + hints.
- Mini pill mode: in-TUI collapsed pill (`m`) with corner parking (`,`/`.`) persisted;
  desktop always-on-top pill (`M`) with artwork glyphs, title, live spectrum.
- Fetch integration: ratata CLI driven with quality flags; fetch log + toasts;
  play-after-fetch when idle.
- Art: half-block truecolor renderer CLI; ANSI SGR parsed into styled spans; per-track refresh.

## Next
- Live sweep: run every overlay and panel in a real terminal pass (palette, search,
  queue ops, playlist prompts) and tighten focus behavior between overlays.
- Play counts persisted (survive restarts) for Top Tracks / Top Artists.
- Settings editor screen (music dirs, art CLI path, volume, accent).
- Lyrics network fetch fallback when tags are missing.

## Blocked
- Nothing.

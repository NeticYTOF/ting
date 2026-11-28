# PROGRESS

## Done
- Public GitHub repo: https://github.com/NeticYTOF/ting (all commits authored as NeticYTOF).
- Rust workspace: `ting-core` (paths, settings, library model/cache), `ting` (TUI + engine),
  `ting-art` (pluggable cover-art CLI). Compiles clean; engine + decode tests green.
- Library: recursive scan of music folders, tag metadata, JSON cache, rescan key (R),
  empty-list fallback so a fresh library is still fully playable.
- Audio engine: symphonia decode -> 48 kHz stereo resample -> cpal output; play/pause/
  skip/prev/seek/volume/shuffle/queue/history; preload-next consumed from the queue so
  gapless swap never drops or repeats a track; 40ms tick drives auto-advance even with
  zero pending commands; silent-clock fallback when no output device exists so the app
  stays fully usable headless (progress, skip, seek all verified by tests).
- End-to-end tests: decode WAV->48k stereo with duration and peak assertions;
  engine play->clock-advance->queue->skip->pause->freeze->seek integration test.
- UI: glyph motif shared by every screen — splash (disc branding, block letters, catchline,
  pills, dotted wave), player (art panel + tabs + spectrum + vim hints), visualizers and
  streaming screens; pill selection with arrows+enter; toast + help overlay; first-run
  friendly empty states.
- Art: art CLI protocol renders half-block truecolor rows; ANSI SGR parsed into styled
  spans for the panel; per-track refresh.
- Mini pill mode: `m` collapses the whole TUI into a black one-line pill (cover glyph,
  live idle pattern/spectrum strip, expand/corner/quit hints); `,`/`.` cycles the parked
  corner with white flash + persistence to settings.json; desktop floating pill
  (frameless, always-on-top, true-black, artwork glyph column, live spectrum, title)
  toggled with `M`, parked by the same persisted corner on the primary monitor.

## In progress
- Desktop pill artwork feed: stream art rows from the art CLI into the pill state.

## Next
- Feed real spectrum into desktop pill during playback (already wired; needs live run).
- Play stats persistence (top tracks/artists survive restarts).
- Settings screen: music folders, art CLI path, volume, accent, pill start.
- Streaming polish: per-download progress events piped from the fetch output.

## Blocked
- Nothing.

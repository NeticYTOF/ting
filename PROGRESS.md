# PROGRESS

## Done
- Public GitHub repo created: https://github.com/NeticYTOF/ting
- Git author configured to NeticYTOF for all commits.
- Rust workspace: `ting-core` (paths, settings, library model/cache), `ting` (TUI + engine),
  `ting-art` (pluggable cover-art CLI). Workspace compiles.
- Library scanner: recursive walk of music dirs, tag metadata via lofty, JSON cache.
- Audio engine: symphonia decode -> resample to stereo 48 kHz -> cpal output;
  play/pause/skip/prev/seek/volume/shuffle, queue, next-track preload,
  history, 32-band spectrum fed from the output ring buffer.
- UI: splash (A) with glyph disc + block branding + dotted progress + pills,
  player (B) with sidebar lists, art panel, seekbar, volume, tabs and hints.
- Fetch integration: ratata CLI invoked for links, results added to library.
- Lyrics tab reads embedded lyrics tags.

## In progress
- Verifying real playback end to end with an audio file.
- Extending the splash glyph/dotted/pill design language across every screen.
- Gapless preload swap and preload timing.
- Art CLI protocol: ANSI half-block lines rendered in the art panel.

## Next
- Human-friendly first-run flow (empty states, discoverable links, rescan feedback).
- Visualizers screen (pill): spectrum/waveform styles with glyph rendering.
- Streaming screen (pill): fetch log, progress, play-after-fetch.
- Persistent play counts and top lists from play history.
- Settings screen: music folders, art CLI path, volume, accent.

## Blocked
- No default audio device on some headless machines: engine reports the issue
  and the UI keeps working (no audio output there).

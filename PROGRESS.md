# PROGRESS

## Done
- Repo bootstrapped (public GitHub: ting).

## In progress
- Architecture: Rust workspace. `crates/ting` = terminal player UI + audio engine + library.
  `crates/ting-art` = dedicated album-art rendering CLI that ting calls (pluggable protocol).

## Next
- Wheel 1: workspace skeleton, library scanner with cache, splash layout (A).
- Wheel 2: audio engine (decode -> output stream, play/pause/skip/queue/volume/seek).
- Wheel 3: main player layout (B): sidebar, now playing, seekbar, tabs.
- Wheel 4: spectrum visualizer + braille progress waveform.
- Wheel 5: ting-art protocol + art panel.
- Wheel 6: streaming fetch via ratata CLI, settings, polish.

## Blocked
- Nothing.

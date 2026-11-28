# ting brief (from Aarav)

ting - Some "ting" to listen to music.

Ultra-fast terminal music player, native Rust backend. Music fetching relies on ratata (https://github.com/NeticYTOF/ratata) as the source/download engine. Album art is shown by a separate dedicated CLI: design a clean interface where art rendering is its own small pluggable tool that ting calls.

## Product
- Name: ting. Catchline: Some "ting" to listen to music.
- HUMAN FRIENDLY UI FIRST. Very human friendly: anyone opens it and plays music without reading docs. Friendly labels, forgiving input, helpful empty states, clear errors, simple obvious controls. Made for humans, not for agents.
- Ultra fast: instant startup, async everything, never block the UI, cached library, smooth rendering, gapless playback with the next track preloaded.

## Look
The app's whole design language takes very heavy inspiration from layout A (the ASCII-art splash look): its glyph-art branding, dotted waveform and menu-pill style should shape every screen, not just the splash. Layout B is the main player view. Build toward these two layouts:

A. Splash/home: dark background. Big ASCII-art branding on the right: a circular record/disc drawn in small glyphs next to the app name in large block letters with the catchline under it. Small info lines top-left (now playing: name, artist, type). Menu pills bottom-left, e.g. [PLAYER] [VISUALIZERS] [STREAMING]. A dotted/braille waveform progress bar across the bottom with elapsed time and total time, minimal key hints bottom-right.
B. Main player: dark theme with one strong accent color. Left sidebar with library lists (Recently Played, Top Tracks, Top Artists) as selectable lists. Right side Now Playing: album art panel top-right (via the art CLI), under it track title, artist, album. A spectrum visualizer strip along the bottom of the now-playing area, seekbar with elapsed/total, volume indicator, footer of vim-style key hints (play, pause, skip, seek, sort, vol, shuffle, actions, quit). Tabs switch views: Now Playing / Lyrics / Queue.

## Standing rules
- Commit every 30 minutes at minimum (commit early and often) and push to the GitHub repo each time.
- Never idle. There is no stopping point. Keep adding big features, polish and speed work until Aarav says stop. Big tasks, not tiny tests.
- Full access is on: never ask for permission, just do it.
- Keep PROGRESS.md updated with what is done, what is left, what is blocked.
- Never mention or credit any reference apps or inspiration sources in code, comments, docs, commits or the repo. The design must read as original.
- The refs/ folder is local-only: never commit it (keep it in .gitignore), never mention it.
- All git commits must be authored by Aarav's GitHub account NeticYTOF: set git config user.name NeticYTOF and user.email to his GitHub email in this repo (check gh api user), and push using the gh login already on NeticYTOF.


## Commits rule (from Aarav)
- All commits must be authored by NeticYTOF (name: Netic, email: 179470117+NeticYTOF@users.noreply.github.com). Never change the git author config away from this identity.

## Mini pill mode
A floating mini-player "pill" mode: a slim, frameless, always-on-top desktop pill with a true-black (AMOLED) background, a small live visualizer strip in the middle, and a small album cover at one end. Toggle it with a key/command; it can be parked in any screen corner and remembers the spot. Keep the matching collapsed one-line pill view inside the TUI too, same look. The pill shows now-playing state at a glance (playing/paused) and stays beautiful and minimal.

## TUI depth - top priority

Put serious work into the TUI; it is the heart of the app. Match and then go well past the feature set of a certain beloved terminal music player (never name it, per the standing rule):

- Synced lyrics view: fetch and highlight the current line, plain fallback when no sync data
- Multiple visualizers: dotted waveform, spectrum bars, oscilloscope; cycle with a key
- Instant fuzzy search across library (tracks, albums, artists) with live results as you type
- Online streaming sources as first-class tabs alongside the local library
- Always-visible progress bar with elapsed/remaining, seek by keys or click
- Volume control with a visible level meter, mute toggle
- Menu pills / tab pills for every mode switch, glyph-art section headers
- Queue panel: reorder, remove, shuffle, repeat-one/all
- Playlists: create, rename, add current track from anywhere
- Then go beyond: gapless crossfade settings, per-source quality picker, mini pill mode (already briefed), command palette

Keep everything keyboard-first, fast, and beautiful. Small polish details matter.


## Linux support - required

The app must build and run on Linux as a first-class target, not just Windows:

- Audio: cpal (or equivalent) with ALSA/PipeWire/PulseAudio backend handled gracefully; device switching works there too
- Floating pill: frameless always-on-top window on X11 and Wayland, corner parking, graceful degrade where always-on-top is unavailable
- Paths: XDG dirs (~/.config/ting, ~/.local/share/ting) instead of Windows-only locations
- Build + install: cargo build --release on a clean Linux box, plus an install script (and a PKGBUILD-style note or desktop entry) documented in README
- Verification: check compilation and clippy warnings for linux targets in CI-free form (document the exact commands; run cross-checks where possible)
- No Windows-only APIs without a cfg-gated Linux equivalent

## Human friendly and polished - the bar

Every screen should feel like it was designed, not generated: consistent spacing rhythm, friendly copy in empty/loading/error states, sane defaults, discoverable keys (help overlay stays accurate), no jarring redraws, no raw paths or jargon shown to the user. When in doubt, choose the kinder option.


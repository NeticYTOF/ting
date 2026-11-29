# ting

Some "ting" to listen to music.

An ultra-fast terminal music player with a native Rust backend. Dark, glyph-driven
design, human-first controls, instant startup, cached library, and a mini pill mode
that shrinks the whole app to a single line.

## The visualizer screen (text screenshot)

The `VISUALIZERS` entry on the splash screen opens a full-screen view. At 140×40
it looks roughly like this (colors omitted):

```text
t i n g                                          Now Playing · Lyrics · Queue
┌────────────────────────┐  ▓▓▓▓▓▓▓▓▓▓▓▓
│ Library ‹ playlist ›   │  ▓░░░░░░░░░░▓
│  Recently Played       │  ▓░░░░░░░░░░▓
│ ▎Midnight Station ...  │  ▓▓▓▓▓▓▓▓▓▓▓▓
│  Your Top Tracks       │     Midnight Station
│  Paper Boats ...       │        some artist
│  Your Top Artists      │          the album
└────────────────────────┘  █████████▀▄▄▄▂▂▂▁▁▁▁▁▁
                            ████████████████████████
                            ████████████████████████  ▮▮▮▯▯▯
                                                       100%
 0:14 ━━━━━━━━━━━━━━━━━━━━━━━━━━━━ -2:51 3:05
←→ view  / search  space play  n/b skip  ...  q quit
```

The sidebar hides below 90 columns so the spectrum always has room. Themes:
eight presets plus **album**, which derives accent, background tint, and
visualizer colors from the current cover art, eases over ~500 ms, and enforces
a 4.5:1 contrast floor. `T` cycles; settings (`o`) has Theme, Visualizer style,
and Cover art rows. Global media keys (play/pause, next, prev) work on Windows.

## Features

- **Full-screen visualizer** — wordmark, tabs, grouped sidebar, centered cover art,
  a big filled spectrum with a brighter top edge and a separate volume wedge,
  thin progress line, and accent-colored key hints.
- **Album theme** — colors from the cover art, smooth transitions, contrast floor,
  graceful fallback when there is no art.

- **Splash home** — disc-glyph branding in block letters, the catchline, menu pills
  (`PLAYER`, `VISUALIZERS`, `STREAMING`), and a dotted waveform progress line.
- **Player** — library lists (Recently Played / Top Tracks / Top Artists), album art
  panel, Now Playing / Lyrics / Queue tabs, spectrum strip, and vim-style hints.
- **Playback** — play, pause, next, previous, seek, volume, shuffle, queue, and
  a preloaded next track for true gapless transitions (default). Set Crossfade
  in settings (`o`) to 2/4/8 s for smooth blends; keeps working even with no audio
  device (silent clock) so the UI never blocks.
- **First-run tour** — four friendly steps on first launch, skippable with Esc,
  remembered afterwards, and quietly gone after twenty seconds.
- **Accessibility** — high-contrast theme, reduced-motion setting and an
  ASCII-only cover fallback for limited terminals, all in settings (`o`).
- **Mini pill mode** — press `m` to collapse the whole app into a one-line black pill
  with a mini spectrum and cover glyph; park it in any corner with `,` / `.` (it
  remembers). Press `M` for a separate always-on-top desktop pill window with the
  same look.
- **Fetching** — press `F` or paste a link into `/` search and press Enter; `ratata`
  downloads it into your library with progress and friendly failure messages.
- **Album art** — rendered by the separate `ting-art` CLI: a small pluggable tool
  that turns covers into half-block glyphs. Swap it for anything that speaks the
  same protocol.
- **Visualizer quality** — gravity-smoothed columns with slow-falling peak
  caps; an optional accent-to-light gradient is available in settings.
- **Library cache** — scans in the background, starts instantly from disk cache,
  rescan any time with `R`.

## Keys

| Key | Action |
| --- | --- |
| `SPACE` | play / pause |
| `n` / `p` | next / previous |
| `←` / `→` | seek 5 seconds |
| `↑` / `↓` | move through the list |
| `ENTER` | play the selected track |
| `a` | add the selected track to the queue |
| `s` | smart shuffle — songs you haven't heard lately play first |
| `TAB` | switch Now Playing / Lyrics / Queue |
| `Ctrl-[` / `Ctrl-]` | nudge lyric sync earlier / later by a second |
| `+` / `-` | volume up / down |
| `=` / `:` | playback speed up / down |
| `0` | mute / unmute |
| `c` | cycle visualizer family: spectrum / waveform / oscilloscope |
| `V` | cycle full-screen style: filled / bars / mirrored / wave |
| `e` | repeat: off / one / all |
| `/` | search tracks, whole albums and artists, playlists and commands — paste a link + Enter to fetch it |
| `j` | jump straight to any song |
| `;` `i` or `Ctrl-P` | command palette |
| `N` | create a playlist |
| `P` | add the selected (or playing) track to a playlist |
| `U` | undo the last playlist deletion |
| `Ctrl-E` / `Ctrl-Z` | edit title/artist tags safely / undo the last tag edit |
| `J` / `K` | move the selected queue row (Queue tab) |
| `x` | remove the selected queue row (Queue tab) |
| `C` | clear the queue (Queue tab) |
| `L` | save the queue as a playlist (Queue tab) |
| `>` | change sort: name / artist / newest |
| `[` / `]` | switch Recent / Tracks / Artists |
| `G` / `B` | filter the list to this artist / album |
| `!` | clear all filters |
| `g` | open this track's album |
| `v` | toggle the visualizer strip |
| `m` | mini pill mode (in-app) |
| `M` | floating desktop pill window |
| `,` / `.` | park the pill in another corner |
| `F` | fetch music from a link |
| `l` | look up lyrics again (checks the download tool, then the service) |
| `R` | rescan the library |
| `T` | cycle theme (eight presets, then album colors; saved) |
| `t` | sleep timer: off → 15 → 30 → 60 → 90 min |
| `z` | sleep at the end of the current track |
| `[` / `]` | playback speed: 0.5× → 2× (smooth resampling) |
| `d` | switch the output device |
| `E` | cycle EQ preset (flat / bass boost / vocal / treble / late night) — applied live in the audio callback |
| `S` | listening stats |
| `D` | Discover: recently added, most played, rediscover |
| `o` | settings screen |
| `q` | leave the screen / quit |
| mouse | click tabs, search or list rows, or the visualizer edge; wheel scrolls lists; click the wave to seek |

## Build & install

**Windows** — install the MSVC Rust toolchain, then:

```powershell
git clone https://github.com/NeticYTOF/ting.git
cd ting
cargo build --release
.\target\release\ting.exe
```

Put `ting.exe` and `ting-art.exe` on your `PATH` (or set the art CLI path in
`settings.json`). Global media keys register automatically.

**Anywhere else** (including WSL):

```sh
cargo build --release
cargo run --release --bin ting
```

`ting-art` ships in the same workspace; the player looks for it on `PATH` (or set a
custom art CLI path in `settings.json`).

Ready-made release scripts: `scripts/build-release.bat` (Windows) and
`scripts/build-release.sh` (Linux) build both binaries into `dist/`.
See `CHANGELOG.md` for versioned history.

## Linux

ting is a first-class Linux citizen:

- **Audio** rides `cpal`'s ALSA backend — which every PipeWire and PulseAudio
  desktop serves to apps — so sound and device switching (`d`) work out of the
  box on stock installs. If a machine has no sound server at all, ting keeps
  working on its silent clock instead of failing.
- **Floating pill** works wherever an X11 display is reachable (including
  XWayland sessions). On Wayland-only setups it degrades gracefully: the
  in-app mini pill (`m`) looks the same and needs no window server support.
- **Data follows XDG**: settings in `~/.config/ting` (when you set
  `$XDG_CONFIG_HOME` it wins), library data, caches, history and playlists in
  `~/.local/share/ting` — never scattered dotfiles.

### Build on Linux

```sh
# one-time, on a clean box:
sudo apt install build-essential pkg-config libasound2-dev

cargo build --release
```

### Install

```sh
./install.sh
```

The script builds both binaries, installs them into `~/.local/bin` (or
`/usr/local/bin` when run as root) and adds a menu entry so ting shows up in
your application launcher. It prints the exact PATH line to add if your
profile does not have it yet.

### Verifying a build (the exact commands)

```sh
cargo check --workspace
cargo clippy --workspace
cargo test --workspace
cargo build --release
```

All three crates are expected to check, lint, and test clean on
`x86_64-unknown-linux-gnu`.

### Packaging notes (PKGBUILD-style)

Packagers: install `target/release/ting` and `target/release/ting-art` to
`/usr/bin`, nothing else is needed at runtime; `ting` writes only to XDG
`~/.local/share/ting`. `depends=(gcc-libs alsa-lib)` mirrors what the build
needs. Alpine/`musl` builders should swap in `musl` targets the usual way.

## Settings
Stored in your platform's app data folder — `~/.local/share/ting` on Linux,
`AppData/Local/ting` on Windows (see `settings.json` there):

- `music_dirs` — folders scanned for music
- `volume` — 0.0–1.0, restored on start
- `art_cli` — optional path to a custom art renderer
- `pill.start_collapsed` — open the app already in pill mode
- `crossfade_secs` — gapless crossfade length between tracks (0 = off)
- `quality` — fetch quality from the palette: `auto` / `hi` / `balanced`
- `source_qualities` — per-source overrides keyed by generic category (video,
  audio, shared link, cloud, mixes, podcasts, direct file)
- `theme` — color preset name (`album` derives colors from cover art); `T` cycles it live
- `visualizer` — `spectrum` / `waveform` / `oscilloscope`
- `show_art` — show the album art panel (default true)
- `eq` — equalizer preset name; `E` cycles it live
- `presence_url` — optional URL that receives track changes as JSON POST

## Art CLI protocol

The player invokes the configured art tool as:

```
<art-cli> --path <media-or-image-file> --cols <w> --rows <h>
```

and renders the stdout lines. Each line is a row of half-block glyphs with an
SGR truecolor pair per cell:

```
ESC[38;2;<r>;<g>;<b>;48;2;<r>;<g>;<b>m▀ESC[0m ...
```

`ting-art` is the reference implementation: it loads an image directly or pulls the
embedded cover out of a media file's tags, then renders it.

# ting

some ting to listen to music idk

an ultra fast terminal music player with a native rust backend because apparently normal music players werent enough.

dark aesthetic, glyph driven design, instant startup, cached library and a mini pill mode that shrinks the entire app into one line. because why use 100% of your screen when you can use 1%.

## screenshot

![ting playing on linux](docs/ting-linux.png)

ting on linux: playing Flume, cover art in half blocks, live search list and spectrum strip

## features n shit

- full screen music player with a sidebar, album art, now playing, lyrics, queue and a spectrum visualizer. basically spotify but it escaped into the terminal.
- album themes that extract colours from the current album cover and apply them to the entire UI. smooth transitions, proper contrast and fallback colours when theres no cover art. fancy shit.
- splash screen with disc glyph branding, block letters, menu pills (PLAYER, VISUALIZERS, STREAMING) and a dotted waveform.
- actual music playback. play, pause, next, previous, seek, volume, shuffle, queue and gapless playback. crossfade is also supported at 2/4/8 seconds.
- works even without an audio device using a silent clock. because apparently even when theres no speakers the app refuses to give up.
- first run tour with 4 steps. skip it with esc, it remembers that youve seen it and disappears after 20 seconds.
- accessibility stuff including high contrast themes, reduced motion and ascii only cover art for terminals that cant handle fancy glyphs.
- mini pill mode. press `m` and the entire app becomes a tiny black pill with a mini spectrum and cover glyph. move it around with `,` and `.`. press `M` for a seperate always on top desktop pill window.
- music downloading. press `F` or paste a link into search and hit enter. `ratata` handles the downloading with progress and failure messages. yes the downloader is called ratata. dont question it.
- album art is handled by `ting-art`, a seperate cli that converts album covers into half block glyphs. you can replace it with literally anything that follows the same protocol.
- visualizers have gravity smoothed columns and slowly falling peak caps. because normal bars are boring apparently.
- library caching. scans in the background, starts instantly from disk cache and you can rescan whenever using `R`.

## keybinds (because clicking is apparently too mainstream)

`SPACE` play / pause

`n` / `p` next / previous

`←` / `→` seek 5 seconds

`↑` / `↓` move through lists

`ENTER` play selected track

`a` add selected track to queue

`s` smart shuffle. prioritises songs you havent heard recently. unlike your spotify shuffle which keeps playing the same 6 songs.

`TAB` switch between now playing / lyrics / queue

`Ctrl-[` / `Ctrl-]` adjust lyric sync by one second

`+` / `-` volume up / down

`=` / `:` playback speed up / down

`0` mute / unmute

`c` cycle visualizer between spectrum / waveform / oscilloscope

`V` cycle full screen visualizer style

`e` repeat off / one / all

`/` search tracks, albums, artists, playlists and commands. paste a link and hit enter to fetch it.

`j` jump straight to any song

`;` `i` or `Ctrl-P` command palette

`N` create a playlist

`P` add selected or playing track to playlist

`U` undo last playlist deletion

`Ctrl-E` / `Ctrl-Z` edit title/artist tags and undo edits

`J` / `K` move selected queue row

`x` remove selected queue row

`C` clear queue

`L` save queue as playlist

`>` change sorting between name / artist / newest

`[` / `]` switch between recent / tracks / artists

`G` / `B` filter list to current artist / album

`!` clear all filters

`g` open current track's album

`v` toggle visualizer strip

`m` mini pill mode

`M` floating desktop pill window

`,` / `.` move pill to another corner

`F` fetch music from a link

`l` look up lyrics again

`R` rescan library

`T` cycle themes

`t` sleep timer. off → 15 → 30 → 60 → 90 mins

`z` sleep at the end of current track

`d` switch output device

`E` cycle EQ presets. flat / bass boost / vocal / treble / late night

`S` listening stats

`D` discover recently added / most played / rediscover

`o` settings

`q` leave screen / quit

mouse support because we arent cavemen. click tabs, search, list rows or visualizer. scroll lists and click the wave to seek.

## building this thing

windows:

install the msvc rust toolchain first.

```bash
git clone https://github.com/NeticYTOF/ting.git
cd ting
cargo build --release
.\target\release\ting.exe
```

put `ting.exe` and `ting-art.exe` on your PATH or configure the art cli path in settings.json.

global media keys register automatically.

anywhere else (including wsl):

```bash
cargo build --release
cargo run --release --bin ting
```

`ting-art` ships in the same workspace. the player looks for it on PATH or you can set a custom path in settings.json.

there are also release scripts because typing commands is apparently a full time job.

`scripts/build-release.bat` for windows

`scripts/build-release.sh` for linux

both binaries end up in `dist/`.

## linux

yes it works on linux too. we arent discriminating.

- audio uses cpal's alsa backend, which works with pipewire and pulseaudio.
- device switching works using `d`.
- if theres no audio server it just uses the silent clock instead of exploding.
- floating pill works on x11 and xwayland.
- on wayland only setups it gracefully falls back to the in app mini pill.
- settings go into `~/.config/ting` and library data, caches, history and playlists go into `~/.local/share/ting`. no random dotfile infestation.

install dependencies:

```bash
sudo apt install build-essential pkg-config libasound2-dev
```

build:

```bash
cargo build --release
```

install:

```bash
./install.sh
```

the script builds both binaries, installs them into `~/.local/bin` or `/usr/local/bin` if run as root and adds a menu entry.

if your PATH is missing something it tells you exactly what to add. very considerate.

## testing

if youre paranoid about the build (understandable):

```bash
cargo check --workspace
cargo clippy --workspace
cargo test --workspace
cargo build --release
```

all three crates are expected to check, lint and test clean on `x86_64-unknown-linux-gnu`.

## settings

stored in the app data folder.

linux: `~/.local/share/ting`

windows: `AppData/Local/ting`

settings include:

- `music_dirs` folders to scan for music
- `volume` volume from 0.0 to 1.0
- `art_cli` custom album art renderer path
- `pill.start_collapsed` start directly in pill mode
- `crossfade_secs` crossfade duration. 0 disables it.
- `quality` download quality. auto / hi / balanced
- `source_qualities` quality overrides for different sources
- `theme` theme preset. album mode extracts colours from cover art
- `visualizer` spectrum / waveform / oscilloscope
- `show_art` show album art panel
- `eq` equalizer preset
- `presence_url` optional url that receives track changes as json POST

## ting-art protocol

the player calls the configured art tool like this:

```bash
<art-cli> --path <media-or-image-file> --cols <w> --rows <h>
```

it then renders whatever the cli prints to stdout.

each line is a row of half block glyphs with truecolor ansi codes.

`ting-art` is the reference implementation. it loads images directly or extracts embedded album covers from media file tags and renders them.

you can also make your own renderer as long as it follows the same protocol.

thats pretty much ting.

music player go brrrr.

uhh defff not made with  100% ai at all (sarcasm)
idk what else to put here its cul ig  and yaaaaasss 3d printer gooo vroooom after shipping these 50 hrs to phantom  130 in total shipped which will prob be deflated 2/3rd so i will need to ship 20 more hours to get 3d printer because 2/3rd deflation :crine: meow mrp

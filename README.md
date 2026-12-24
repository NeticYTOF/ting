# ting

some thing to listen to music.

a terminal music player in rust. it plays the music you already have and searches youtube music live at the same time, so if you type a song you don't own and hit enter, it fetches the thing and starts playing it. linux and windows.

![ting playing on linux](docs/ting-linux.png)

that's flume on linux. recently played down the side, the cover is drawn in half blocks, tabs for now playing, lyrics, queue and visual, live results underneath and the spectrum along the bottom. the whole player is that one screen.

one of the themes is album mode. it pulls its colours out of whatever cover is playing and eases into the next track's colours when the song changes. no cover, or nothing usable in it, and you get the theme's own colours instead of grey.

typing on the first tab is always a search. there's no index to build first, it asks youtube music on every keystroke and youtube fixes your spelling on the way. songs you already have come first. the rest are dimmed with a down arrow, enter on one of those fetches it, enter on a local row just plays it. paste a youtube or playlist link in the same box and it does the same thing. f opens a fetch prompt if you'd rather not touch the search box.

fetching is ratata's job, a separate cli of mine. ting pulls it down on the first fetch if it isn't on your path already, and install.sh grabs it too. covers come from ting-art, another small cli that turns an image, or the cover sitting in the file tags, into half block glyphs with truecolor. swap it for anything that follows the same protocol if you want, it gets called with --path, --cols and --rows and whatever it prints is the cover.

press m and the app collapses into a one line pill. tiny spectrum, cover glyph. comma and period move it between corners, shift m pops it out as its own always on top window. on a wayland only setup that window can't exist, so you get the in app pill and a line telling you why.

playback is real playback. play, pause, next, prev, seek, volume, shuffle, queue, crossfade in settings if you want tracks running into each other, speed from 0.5x to 2x, an eq with flat, bass boost, vocal, treble and late night, and d swaps the output device mid song. no audio device at all and it runs a silent clock instead of dying, so the ui still works without a sound card and you press d when you find one.

keys are mostly what you'd guess. space plays and pauses, n and p skip, up and down walk the lists, enter plays the row you're on, a adds it to the queue, s is a shuffle that keeps away from the songs you just heard. arrows switch tabs, ctrl plus the arrows seek five seconds. slash is search, j jumps straight to a song, semicolon or i or ctrl p is the command palette. question mark brings up the whole list, and probably half of it i have never pressed. mouse works too, click a tab, a row or the wave to seek, scroll the lists. q quits and esc walks back a screen, neither of them pulls you out while you're typing.

in the queue j and k move the row, x removes it, shift c clears it, shift l saves it as a playlist. shift n makes a playlist, shift p adds the current track to one, shift u undoes the last delete. ctrl e edits title and artist on the selected track, ctrl z undoes that edit.

shift r rescans the library, g opens the album of the current track, shift g filters the list to the artist, shift b to the album, ! clears the filters, shift t cycles the eight themes and then album mode, o is settings, shift s is your listening stats, shift d is discover. c changes what the visualizer draws, shift v changes the full screen style, w opens the full screen show. plus and minus are volume, 0 mutes, equals and colon are speed, ctrl [ and ctrl ] nudge the lyrics by a second, l looks them up again. e cycles repeat, t is the sleep timer, z sleeps at the end of the track.

building on windows. msvc rust toolchain first, then

```
cargo build --release
```

and both exes land in target/release. put ting.exe and ting-art.exe on your path, or point settings.json at the art cli. global media keys register themselves.

linux, or anywhere else. apt install build-essential pkg-config libasound2-dev, then

```
cargo build --release
./install.sh
```

install.sh builds both binaries, drops them in ~/.local/bin or /usr/local/bin if you ran it as root, adds a menu entry and fetches ratata. audio goes through cpal's alsa backend, which works on pipewire and pulseaudio. the desktop pill works on x11 and xwayland.

scripts/build-release.sh and scripts/build-release.bat build and copy everything into dist/ if you want a folder to hand out.

settings.json sits in ~/.config/ting on linux and appdata/local/ting on windows, while the library cache, playlists and history live in ~/.local/share/ting. the fields worth knowing are music_dirs for the folders it scans, volume, art_cli, theme, visualizer, eq, crossfade_secs, quality, show_art, reduced_motion, ascii_art, pill.start_collapsed, and presence_url if you want the current track posted to a url as json every time it changes.

lyrics come from the file tags, a .lrc next to the song, or lrclib if neither of those has them. hits and misses both get cached so it doesn't keep asking.

first run shows a 20 second tour. esc skips it and it stays gone. 8 themes plus the album one, shift t cycles them.

if you want to check a build yourself,

```
cargo check --workspace
cargo clippy --workspace
cargo test --workspace
```

all three crates are supposed to come out clean on x86_64 linux.

that's pretty much ting.

music player go brrrr.

uhh defff not made with 100% ai at all (sarcasm)

idk what else to put here its cul ig and yaaaaasss 3d printer gooo vrooom after shipping these 50 hrs to phantom 130 in total shipped which will prob be deflated 2/3rd so i will need to ship 20 more hours to get 3d printer because 2/3rd deflation :crine: meow mrp

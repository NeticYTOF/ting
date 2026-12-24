# ting

some ting to listen to music.

A terminal based music player in Rust. Plays the music you already have and searches YouTube Music live at the same time. So if you type in a song you don't own and hit enter it will fetch that thing and start playing it. Linux and Windows.

![ting playing on linux](docs/ting-linux.png)

That's Flume on Linux. Recently played down the side, the cover is in half blocks, tabs for now playing, lyrics, queue and visual, live results underneath and the spectrum along the bottom. That shot is from before 0.3, the spectrum sits next to the cover now. The whole player is that one screen, and 1 to 4 jump between the player, discover, stats and settings.

It starts on koi, which is a pond with fish swimming around behind the whole app while you listen. 13 of the themes are alive like that: creme is a garden, marble has gold running down its veins, porcelain is waves, sakura is petals, matcha is bamboo, dusk is a sunset, tide is a moon over the sea, rain is rain, aurora is aurora, lagoon is jellyfish, kintsugi is gold cracks and mango is a dolphin. The words stay readable on top of all of it. They do use more cpu than the plain ones, so turn on reduced motion in settings if you want the picture to hold still.

One of the themes is album mode. It takes the colours from the cover that's currently playing and then gently transitions into the colours of the next track when it changes. If there's no cover (or nothing in it that's usable) then you just get the theme's own colours rather than grey.

Typing in on the first tab is always a search. There's no index to build initially, it queries YouTube Music on every keystroke and YouTube will correct your spelling as you go. The songs you already have come first and the rest are dimmed with a down arrow. Enter on one of those to fetch it, enter on a local row to just play it. Paste in a YouTube or playlist link in that same box and it behaves exactly the same. f opens a fetch prompt if you'd rather not touch the search box.

Fetching is ratata's job (a separate cli of mine). Ting will pull it down on the first fetch if it's not already on your path, and install.sh will also grab it. Covers come from ting-art (another small cli) which takes an image or the cover that's already in the file tags and turns it into half block glyphs with truecolor. You can swap it for anything that follows the same protocol (it gets called with --path, --cols and --rows and whatever it outputs is the cover).

press m and the app collapses into a one line pill. Tiny spectrum, cover glyph. Comma and period move it between the corners, shift m pops it out as its own always on top window. On a Wayland only setup that window can't exist so you just get the in app pill and a line telling you why.

Playback is real playback. Play, pause, next, prev, seek, volume, shuffle, queue, crossfade (in settings if you want tracks playing into each other). Speed from 0.5x to 2x, an EQ with flat, bass boost, vocal, treble and late night. d swaps the output device mid song. With no audio device at all it runs a silent clock instead of dying so the UI still works without a sound card and you press d when you find one.

Keys are pretty much what you'd expect. Space plays and pauses, n and p skip, up and down walk the lists, enter plays the row you're on, a adds it to the queue, s is a shuffle that keeps you away from the songs you've just been hearing. The arrows switch tabs, ctrl plus the arrows seek five seconds. Slash is search, j takes you straight to a song, semicolon or i or ctrl p is the command palette. Question mark brings up the whole list and probably half of it I've never actually pressed. Mouse works too: click a tab, a row or a lyric line, drag the progress line or the volume, right click a song to queue it, scroll the lists. q quits and esc walks you back a screen, and neither of them pulls you out while you're typing.

in the queue enter plays the row you're on, shift j and shift k move it, x removes it, shift c clears it, shift l saves it as a playlist. shift n makes a playlist, shift p adds the current track to one, shift u undoes the last delete. ctrl e edits the title and artist on the selected track, ctrl z undoes that edit.

shift r rescans the library, g opens the album of the current track, shift g filters the list to the artist, shift b to the album, ! clears the filters, shift t cycles the themes and then album mode, o is settings, shift s is your listening stats, shift d is discover. c changes what the visualizer draws, shift v changes the full screen style, w opens the full screen show. Plus and minus are volume, 0 mutes, equals and colon are speed, comma and full stop nudge the lyrics by a second while you're on the lyrics tab, l looks them up again. e cycles repeat, t is the sleep timer, z sleeps at the end of the track.

building on windows. msvc rust toolchain first, then

```
cargo build --release
```

and both exes end up in target/release. Just put ting.exe and ting-art.exe on your path, or point settings.json at the art cli. Global media keys register themselves.

linux, or anywhere else. apt install build-essential pkg-config libasound2-dev, then

```
cargo build --release
./install.sh
```

install.sh builds both binaries, drops them in ~/.local/bin or /usr/local/bin if you ran it as root, adds a menu entry and fetches ratata. Audio goes through cpal's alsa backend (which works on both pipewire and pulseaudio). The desktop pill works on both x11 and xwayland.

scripts/build-release.sh and scripts/build-release.bat will build and copy everything into dist/ if you want a folder to hand out.

settings.json is in ~/.config/ting on Linux and appdata/local/ting on Windows. The library cache, playlists and history are in ~/.local/share/ting. The fields you're likely to be interested in are music_dirs (the directories it scans), volume, art_cli, theme, visualizer, eq, crossfade_secs, quality, show_art, reduced_motion, ascii_art, pill.start_collapsed and presence_url (if you want the current track posted to a URL as JSON every time it changes).

Lyrics come from the file tags, a .lrc next to the song or lrclib if neither of those have them. Both hits and misses get cached so it doesn't keep on asking.

First run is a 20 second tour. You can esc out of it and it stays gone. 19 themes plus the album one, shift t cycles them.

if you want to check a build yourself,

```
cargo check --workspace
cargo clippy --workspace
cargo test --workspace
```

All three crates are supposed to come out clean on x86_64 Linux.

thats pretty much ting.

music player go brrrr.

uhh defff not made with 100% ai at all (sarcasm)

idk what else to put here its cul ig and yaaaaasss 3d printer gooo vrooom after shipping these 50 hrs to phantom 130 in total shipped which will prob be deflated 2/3rd so i will need to ship 20 more hours to get 3d printer because 2/3rd deflation :crine: meow mrp

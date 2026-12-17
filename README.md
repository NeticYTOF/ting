# ting

some ting to listen to music.

a terminal music player in rust. it plays what you already have and it also searches youtube music live, so you can type a song you dont own, hit enter, and it downloads it then starts playing. linux and windows.

![ting playing on linux](docs/ting-linux.png)

thats flume on linux. recently played down the side, the cover in half blocks, tabs for now playing, lyrics, queue and visual, live results under it and the spectrum at the bottom.

the player is one screen. sidebar, cover art, now playing, lyrics, queue, spectrum strip. the tabs walk with tab and the arrows. one of the themes is album mode, and that one pulls its colours out of whatever cover is playing, easing into the next track's colours when the song changes. no cover, or nothing usable in it, and it falls back to the theme's own colours instead of going grey.

typing on the first tab is always a search. it goes straight to youtube music as you type, nothing to download or index first, and youtube fixes your spelling on the way. songs you already have come first, the rest are dimmed with a down arrow, enter on one of those fetches it, enter on a local row just plays it. paste a youtube or playlist link in the same box and it does the same thing. f opens a fetch prompt if youd rather not touch the search box.

fetching is ratata's job, a separate cli of mine. ting downloads it on the first fetch if its not already on your path, and install.sh grabs it too. covers are drawn by ting-art, another small cli that turns an image, or the cover embedded in the file tags, into half block glyphs with truecolor. you can swap it for anything that follows the same protocol, it gets called with --path, --cols and --rows and whatever it prints is the cover.

press m and the whole app collapses into a one line pill with a tiny spectrum and a cover glyph. comma and period move it between corners, shift m pops it out as its own always on top window. on a wayland only setup that window cant exist, so you get the in app pill and a line telling you why.

playback is real playback. play, pause, next, prev, seek, volume, shuffle, queue, crossfade in settings if you want tracks bleeding into each other, speed from 0.5x to 2x, an eq with flat, bass boost, vocal, treble and late night, and d swaps the output device mid song. no audio device at all and it runs a silent clock instead of dying, so the ui still works without a sound card, you just press d and pick one later.

keys are mostly what youd guess. space plays and pauses, n and p skip, up and down walk the lists, enter plays the row you are on, a adds it to the queue, s is a shuffle that keeps away from the songs you just heard. the arrows switch tabs and ctrl plus the arrows seek five seconds. tab is the box and list switch on the first tab and the tab walk everywhere else, shift tab jumps up to the strip. slash is search, j jumps straight to a song, semicolon or i or ctrl p is the command palette.

c changes what the visualizer draws, shift v changes the full screen style, w opens the full screen show. plus and minus are volume, 0 mutes, equals and colon are speed, ctrl [ and ctrl ] nudge the lyrics by a second, l looks them up again. e cycles repeat, t is the sleep timer, z sleeps at the end of the track.

in the queue j and k move the row, x removes it, shift c clears it, shift l saves it as a playlist. shift n makes a playlist, shift p adds the current track to one, shift u undoes the last delete. ctrl e edits title and artist on the selected track, ctrl z undoes that edit.

shift r rescans the library, g opens the album of the current track, shift g filters the list to the artist, shift b to the album, ! clears the filters, shift t cycles the eight themes and then album mode, o is settings, shift s is your listening stats, shift d is discover, question mark shows the whole list. mouse works too, click a tab, a row or the wave to seek, scroll the lists. q quits from the player and esc walks back a screen, neither of them yanks you out while you are typing.

building on windows. msvc rust toolchain first, then cargo build --release and both exes land in target/release. put ting.exe and ting-art.exe on your path, or point settings.json at the art cli. global media keys register themselves.

building anywhere else, linux included. apt install build-essential pkg-config libasound2-dev, then cargo build --release, or just ./install.sh which builds both binaries, drops them in ~/.local/bin or /usr/local/bin if you ran it as root, adds a menu entry and fetches ratata. audio goes through cpal's alsa backend, which works on pipewire and pulseaudio. the desktop pill works on x11 and xwayland.

scripts/build-release.sh and scripts/build-release.bat build and copy everything into dist/ if you want a folder to hand out.

settings.json sits in ~/.config/ting on linux and appdata/local/ting on windows, while the library cache, playlists and history live in ~/.local/share/ting. the fields worth knowing are music_dirs for the folders it scans, volume, art_cli, theme, visualizer, eq, crossfade_secs, quality, show_art, reduced_motion, ascii_art, pill.start_collapsed, and presence_url if you want the current track posted to a url as json every time it changes.

lyrics come from the file tags, a .lrc next to the song, or lrclib if neither of those has them. hits and misses both get cached so it doesnt keep asking.

first run shows a 20 second tour. esc skips it and it stays gone. there are 8 themes plus the album one, shift t cycles them.

if you want to check a build yourself, cargo check --workspace, cargo clippy --workspace and cargo test --workspace. all three crates are supposed to come out clean on x86_64 linux.

thats pretty much ting.

music player go brrrr.

uhh defff not made with  100% ai at all (sarcasm)
idk what else to put here its cul ig  and yaaaaasss 3d printer gooo vroooom after shipping these 50 hrs to phantom  130 in total shipped which will prob be deflated 2/3rd so i will need to ship 20 more hours to get 3d printer because 2/3rd deflation :crine: meow mrp

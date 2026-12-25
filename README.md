# ting

some ting to listen to music.

erm so its basically a terminal app that plays music bcz spotify and apple music for pcs are shit and theyre also paid or freemium and ts fetches songs from yt  music :yayayayyayay:.

![ting playing on linux](docs/ting-linux.png)

above image is palying a song on linux ig 

it starts on koi which is koi fish swimming in a pond it has 13 diff themes like rain and theres also a personal theme dedicated to me my bsf @mangoman on slack and my girl bsf for me my name written in sunset for mangoman its a mango and the dolphin is a nod to my girl bsf i doubt she'll read this why am i putting ts here gng :crine:.

oen of the themes is album mode it sees the albums cover taht ur currently listening to and then capturees its primary and secondary colors to make the theme


Fetching is ratatas job (a separate cli of mine shameless ad)ting will pull it down on the first fetch if it's not already on your path, and install.sh  will also grab it. Covers come from ting-art (another small cli) 

theres also a pill mode though its not that good press m and find out 

we also have fancy premium features like playback :thumbsup: yes thats premium feature not needed and extra

controls are pretty ez and listed in the app


building on windows msvc rust toolchain first  then

```
cargo build --release
```

and both exes end up in target/release Just put ting exe and ting-art.exe on your path, or point settings.json at the art cli global media keys register themselves bcz its madee to bee ezzz


linux  apt install build-essential pkg-config libasound2-dev, then

```
cargo build --release
./install.sh
```

install.sh builds both binaries, drops them in ~/.local/bin or /usr/local/bin if you ran it as root, adds a menu entry and fetches ratata. Audio goes through cpal's alsa backend (which works on both pipewire and pulseaudio). The desktop pill works on both x11 and xwayland.

scripts/build-release.sh and scripts/build-release.bat will build and copy everything into dist/ if you want a folder to hand out.

first run is  a 20 sec tour for ppl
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

use ting::app;

const USAGE: &str = "\
ting — Some \"ting\" to listen to music.

USAGE:
    ting [OPTIONS] [PATH...]

A fast, friendly terminal music player. Drop in and press ? any time.

OPTIONS:
    -h, --help        Show this help and exit.
    -V, --version     Show the version and exit.
    --help-keys       Print the full key list (the same one the in-app
                      help overlay shows) and exit.
    PATH...           One or more music folders (or single files). When
                      given, ting plays from these instead of your saved
                      music folders for this session; nothing is changed
                      on disk unless you later add them in settings.

FIRST RUN:
    1. Start ting — you'll land on the home screen.
    2. Press F and paste a music link, or press o to point ting at the
       folders where your music lives.
    3. Press ENTER to play. Press ? for keys. That's the whole tutorial.

DATA:
    Linux:   ~/.local/share/ting      (XDG; $XDG_DATA_HOME wins)
    Windows: AppData/Local/ting

    Everything ting saves lives there: library cache, playlists, play
    counts, lyrics cache, settings. Delete the folder and ting starts
    fresh, no territory left behind.

MORE:
    ting is keyboard-first and mouse-friendly: click the dotted progress
    line to seek, roll the wheel for volume. The in-app palette (Ctrl-P,
    ; or i) reaches every command by name.

Project: https://github.com/NeticYTOF/ting
";

const KEYS: &str = "\
KEYS, EVERYWHERE
  space        play / pause
  n / p        next / previous track
  <- / ->      seek 5 seconds
  + / -        volume up / down
  0            mute / unmute
  /            instant search
  j            jump straight to any song
  ; i Ctrl-P   command palette
  m            mini pill (in-app)      M  desktop pill
  , .          park the pill in a corner
  s            smart shuffle (unheard songs first)
  e            repeat: off / one / all
  t            sleep timer: 15 / 30 / 60 / 90 min, then off
  d            switch the output device
  o            settings screen
  N / P        new playlist / add playing track to a playlist
  G            filter the list to this artist (press again to clear)
  B            filter the list to this album
  !            clear all filters
  >            cycle sort: name / artist / newest
  F            fetch music from a link
  R            rescan your music folders
  S            listening stats
  T            cycle theme
  E            cycle EQ preset
  g            album page for the highlighted track
  ?            help (same list, plus screen-specific keys)
  q            leave the screen / quit

IN THE QUEUE TAB
  up / down    choose a queue row
  J / K        move the chosen row
  x            remove the chosen row
";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut paths: Vec<std::path::PathBuf> = Vec::new();
    for a in &args {
        match a.as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                return;
            }
            "-V" | "--version" => {
                println!("ting {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "--help-keys" => {
                print!("{USAGE}\n{KEYS}");
                return;
            }
            other if other.starts_with('-') => {
                eprintln!("ting: unknown flag {other} (try --help)");
                std::process::exit(2);
            }
            other => paths.push(std::path::PathBuf::from(other)),
        }
    }

    // Keep engine diagnostics available even when the alternate screen hides
    // the console: panics and startup line land in ting.log.
    if let Ok(dir) = ting_core::paths::ensure_ting_dir() {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(dir.join("ting.log"))
        {
            let _ = writeln!(f, "--- ting starting ---");
            let _ = f.flush();
        }
    }
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("could not start ting");
    let result = runtime.block_on(app::run_with(paths));
    if result.is_err() {
        std::process::exit(1);
    }
}

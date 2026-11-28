//! ting-art renders album/cover art as glyphs for the terminal.
//!
//! Pluggable protocol: ting invokes the art CLI as
//!   <cli> --path <art-or-media-file> --cols W --rows H
//! and reads ANSI-styled glyph lines from stdout. Lines use half-blocks:
//! each cell carries a top color (38;2) and bottom color (48;2).
//! Any tool that prints that format can be swapped in.

mod art;

use clap::Parser;

#[derive(Parser, Debug)]
#[command(name = "ting-art", about = "Render cover art as glyphs for ting")]
struct Args {
    /// Path to an image file, or a media file with embedded cover art.
    #[arg(long)]
    path: String,
    /// Target width in terminal cells.
    #[arg(long, default_value_t = 24)]
    cols: u16,
    /// Target height in terminal cells.
    #[arg(long, default_value_t = 12)]
    rows: u16,
    /// Print the dominant cover colors instead of glyph art:
    /// "accent r g b" then "bg r g b" — consumed by the album theme.
    #[arg(long)]
    palette: bool,
}
fn main() {
    let args = Args::parse();
    if args.palette {
        match art::palette_path(&args.path) {
            Ok((accent, bg)) => {
                println!("accent {} {} {}", accent.0, accent.1, accent.2);
                println!("bg {} {} {}", bg.0, bg.1, bg.2);
            }
            Err(err) => {
                eprintln!("ting-art: {err}");
                std::process::exit(1);
            }
        }
        return;
    }
    match art::render_path(&args.path, args.cols, args.rows) {
        Ok(lines) => {
            for line in lines {
                println!("{line}");
            }
        }
        Err(err) => {
            eprintln!("ting-art: {err}");
            std::process::exit(1);
        }
    }
}

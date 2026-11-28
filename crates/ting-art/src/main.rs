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
}

fn main() {
    let args = Args::parse();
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

use ting::app;

fn main() {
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
    let result = runtime.block_on(app::run());
    if result.is_err() {
        std::process::exit(1);
    }
}

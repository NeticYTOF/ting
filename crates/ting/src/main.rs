mod app;
mod audio;
mod fetch;
mod library;
mod ui;

fn main() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("could not start ting");
    if let Err(err) = runtime.block_on(app::run()) {
        eprintln!("ting hit a problem: {err}");
        std::process::exit(1);
    }
}

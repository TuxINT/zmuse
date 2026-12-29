fn main() {
    if let Err(error) = zmuse::app::run() {
        eprintln!("zmuse: {error}");
        std::process::exit(1);
    }
}

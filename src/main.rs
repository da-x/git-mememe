fn main() {
    if let Err(err) = git_mememe::run() {
        eprintln!("{err}");
        std::process::exit(1);
    }
}

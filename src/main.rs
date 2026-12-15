//! outside_guard の入口。中身は cli.rs。
fn main() {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| outside_guard::pypath::os_to_string(&a)).collect();
    std::process::exit(outside_guard::cli::cli(&args));
}

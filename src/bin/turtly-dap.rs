fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match turtly::dap::dap_command(&args) {
        Ok(code) => std::process::exit(code),
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    }
}

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        if let Ok(tokens) = turtly::lexer::lex(text) {
            let _ = turtly::parser::parse(tokens);
        }
    }
});

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let path = std::env::temp_dir().join(format!("turtly-fuzz-macho-{}.bin", std::process::id()));
    if std::fs::write(&path, data).is_ok() {
        let _ = turtly::packaging::read_embedded_payload(&path);
    }
});

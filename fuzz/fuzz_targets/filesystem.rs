#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    let _ = turtly::filesystem::resolve_path(&text);
    let _ = turtly::filesystem::validate_file_name(&text);
});

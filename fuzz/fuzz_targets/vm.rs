#![no_main]

use libfuzzer_sys::fuzz_target;
use turtly::host::InMemoryHost;
use turtly::vm::{RunConfig, Vm};
use turtly::compile;

fuzz_target!(|data: &[u8]| {
    let values = [
        "0", "1", "2", "-3", "2.5", "true", "false", "null", "\"text\"", "[1, 2]", "[\"a\": 1]",
    ];
    let operators = ["+", "-", "*", "/", "~/", "%", "**", "==", "!=", "<", "in"];
    let mut source = String::from("let a = 3;\nlet b = \"bee\";\n");
    for (index, byte) in data.iter().take(32).enumerate() {
        let value = values[(*byte as usize) % values.len()];
        let other = values[(*byte as usize >> 3) % values.len()];
        let operator = operators[(*byte as usize >> 5) % operators.len()];
        match byte % 4 {
            0 => source.push_str(&format!("output.nl({value} {operator} {other});\n")),
            1 => source.push_str(&format!("let a = {value};\n")),
            2 => source.push_str(&format!("output.nl(len({value}), \"|\", str({value}));\n")),
            _ => source.push_str(&format!("output.nl({index} + 1, \"|\", {value});\n")),
        }
    }
    if let Ok(program) = compile(&source) {
        let mut host = InMemoryHost::with_inputs(["1", "2", "yes"]);
        let _ = Vm::new(program, &mut host, RunConfig::default()).run();
    }
});

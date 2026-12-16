use turtly::compile;
use turtly::host::InMemoryHost;
use turtly::lexer;
use turtly::vm::{RunConfig, Vm};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, limit: usize) -> usize {
        (self.next() as usize) % limit
    }

    fn pick<'a>(&mut self, items: &'a [&'a str]) -> &'a str {
        items[self.below(items.len())]
    }
}

const FRAGMENTS: &[&str] = &[
    "let",
    "const",
    "path",
    "dict",
    "func",
    "if",
    "elif",
    "else",
    "while",
    "for",
    "in",
    "return",
    "break",
    "continue",
    "pass",
    "stop",
    "suppress",
    "match",
    "case",
    "_",
    "and",
    "or",
    "not",
    "true",
    "false",
    "null",
    "output",
    "output.nl",
    "input",
    "int",
    "float",
    "text",
    "random",
    "round",
    "len",
    "add",
    "remove",
    "find",
    "count",
    "contains",
    "split",
    "list",
    "file",
    "read",
    "write",
    "create",
    "trash",
    ".",
    ",",
    ":",
    ";",
    "(",
    ")",
    "[",
    "]",
    "{",
    "}",
    "=",
    "+=",
    "-=",
    "*=",
    "/=",
    "+",
    "-",
    "*",
    "/",
    "~/",
    "%",
    "**",
    "==",
    "!=",
    "<",
    "<=",
    ">",
    ">=",
    "!",
    "0",
    "1",
    "42",
    "3.5",
    "1e309",
    "9223372036854775808",
    "\"text\"",
    "'x'",
    "\"\"",
    "\"\\n\"",
    "a",
    "b",
    "x",
    "f",
    "d",
    "\\n",
    "\n",
    "    ",
    "\t",
    "//",
    "\"",
    "'",
    "\\",
    "é",
    "🚀",
    "\0",
    "[1, 2, 3]",
    "[\"a\": 1]",
    "[]",
    "()",
];

#[test]
fn random_source_never_panics_in_the_lexer_or_compiler() {
    let mut rng = Rng(0x2545_f491_4f6c_dd1d);
    for _ in 0..3000 {
        let parts = rng.below(80);
        let mut source = String::new();
        for _ in 0..parts {
            source.push_str(rng.pick(FRAGMENTS));
        }
        let _ = lexer::lex(&source);
        let _ = compile(&source);
    }
}

#[test]
fn random_expression_programs_run_or_fail_without_panicking() {
    const VALUES: &[&str] = &[
        "0",
        "1",
        "-1",
        "7",
        "2.5",
        "-0.0",
        "9223372036854775807",
        "1e308",
        "\"\"",
        "\"a\"",
        "\"hello\"",
        "true",
        "false",
        "null",
        "[1, 2, 3]",
        "[\"a\": 1, \"b\": \"two\"]",
        "[]",
    ];
    const OPS: &[&str] = &[
        "+", "-", "*", "/", "~/", "%", "**", "==", "!=", "<", "<=", ">", ">=", "and", "or", "in",
        "not in",
    ];
    const CALLS: &[&str] = &[
        "len({})",
        "int({})",
        "float({})",
        "str({})",
        "output({})",
        "output.nl({})",
        "round({})",
        "round({}[near:2])",
        "round({}[cut:2])",
        "random({})",
        "suppress({})",
    ];
    let mut rng = Rng(0x94d0_49bb_1331_11ebu64 ^ 0x1234_5678_9abc_def0);
    for _ in 0..1500 {
        let mut source = String::from(
            "let a = 3;\nlet b = \"bee\";\nlet c = [1, \"two\", 3.5];\ndict d = [\"x\": 1, 2: \"y\"];\n",
        );
        let statements = 1 + rng.below(6);
        for _ in 0..statements {
            let left = rng.pick(VALUES);
            let value = if rng.below(3) == 0 {
                let a = rng.pick(VALUES);
                let op = rng.pick(OPS);
                let b = rng.pick(VALUES);
                format!("({a} {op} {b})")
            } else if rng.below(3) == 0 {
                let template = rng.pick(CALLS);
                let inner = rng.pick(VALUES);
                template.replace("{}", inner)
            } else if rng.below(4) == 0 {
                let index = rng.below(5);
                format!("c[{index}]")
            } else if rng.below(3) == 0 {
                let keys = ["\"a\"", "\"b\"", "\"x\"", "1", "2", "null"];
                rng.pick(&keys).to_string()
            } else {
                rng.pick(VALUES).to_string()
            };
            match rng.below(8) {
                0 => source.push_str(&format!("let a = {value};\n")),
                1 => source.push_str(&format!("output.nl({left});\n")),
                2 => source.push_str(&format!("output.nl({value});\n")),
                3 => source.push_str(&format!("d[1] = {value};\n")),
                4 => source.push_str(&format!("c.add({value});\n")),
                5 => source.push_str("output.nl(c == c, \"|\", d == d);\n"),
                6 => source.push_str(&format!("if {value}:\n    output.nl({left});\n")),
                _ => source.push_str("output.nl(len(c));\n"),
            }
        }
        if let Ok(program) = compile(&source) {
            let mut host = InMemoryHost::with_inputs(["1", "2", "hello"]);
            let _ = Vm::new(program, &mut host, RunConfig::default()).run();
        }
    }
}

#[test]
fn malformed_utf8_and_bom_lines_are_handled_safely() {
    let cases = [
        "",
        "\u{feff}output.nl(1);\r\noutput.nl(2);\r",
        "output.nl(\"\\u{1f600}\");",
        "output.nl(\"unterminated);",
        "let x = 0x10;",
        "let x = 1e999999;",
        "func f(\n",
        "dict d = [1, 2, 3\n",
        "if true:\n\toutput.nl(1);\n",
        "output.nl(1); output.nl(2); output.nl(3);",
    ];
    for case in cases {
        let _ = lexer::lex(case);
        if let Ok(program) = compile(case) {
            let mut host = InMemoryHost::with_inputs(["1", "2", "hello"]);
            let _ = Vm::new(program, &mut host, RunConfig::default()).run();
        }
    }
}

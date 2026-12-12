use std::fs;
use std::path::{Path, PathBuf};

use turtly::host::InMemoryHost;
use turtly::vm::{RunConfig, Vm};
use turtly::{compile, Error};

#[test]
fn every_documentation_turtly_block_compiles_and_runs() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = vec![
        root.join("README.md"),
        root.join("DOCUMENTATION.md"),
        root.join("Tutorial.md"),
        root.join("bench/README.md"),
        root.join("bench/RESULTS.md"),
    ];
    let docs = root.join("docs");
    let mut doc_files: Vec<PathBuf> = fs::read_dir(&docs)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("md"))
        .collect();
    doc_files.sort();
    files.extend(doc_files);

    let mut total = 0usize;
    for file in files {
        if !file.is_file() {
            continue;
        }
        let text = fs::read_to_string(&file).unwrap();
        let blocks = extract_blocks(&text);
        for (line, block) in blocks {
            total += 1;
            let program = compile(&block).unwrap_or_else(|error| {
                panic!(
                    "{}:{} has a turtly block that does not compile:\n{}\n{}",
                    file.display(),
                    line,
                    block,
                    format_error(&error)
                )
            });
            let mut host = InMemoryHost::with_inputs(["Turtly", "42", "yes"]);
            Vm::new(program, &mut host, RunConfig::default())
                .run()
                .unwrap_or_else(|error| {
                    panic!(
                        "{}:{} has a turtly block that does not run:\n{}\n{}",
                        file.display(),
                        line,
                        block,
                        format_error(&error)
                    )
                });
            assert!(
                !host.stdout().is_empty(),
                "{}:{} has a turtly block that prints nothing:\n{}",
                file.display(),
                line,
                block
            );
        }
    }
    assert!(
        total >= 15,
        "expected at least 15 documentation turtly blocks, found {total}"
    );
}

fn extract_blocks(text: &str) -> Vec<(usize, String)> {
    let mut blocks = Vec::new();
    let mut current: Option<(usize, String)> = None;
    for (index, raw) in text.lines().enumerate() {
        let trimmed = raw.trim_start();
        if current.is_none() {
            if trimmed.starts_with("```turtly") {
                current = Some((index + 2, String::new()));
            }
            continue;
        }
        if trimmed.starts_with("```") {
            let (line, block) = current.take().unwrap();
            blocks.push((line, block));
            continue;
        }
        current.as_mut().unwrap().1.push_str(raw);
        current.as_mut().unwrap().1.push('\n');
    }
    assert!(current.is_none(), "a turtly block was never closed");
    blocks
}

fn format_error(error: &Error) -> String {
    format!("{error}")
}

use std::fs;
use std::path::Path;

use turtly::compile;
use turtly::host::InMemoryHost;
use turtly::vm::{RunConfig, Vm};

#[test]
fn every_example_compiles_and_runs() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    let mut files: Vec<_> = fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("trtl"))
        .collect();
    files.sort();
    assert!(files.len() >= 8);
    for file in files {
        let source = fs::read_to_string(&file).unwrap();
        let program = compile(&source)
            .unwrap_or_else(|error| panic!("{} should compile:\n{error}", file.display()));
        let inputs = if file.file_name().and_then(|name| name.to_str()) == Some("number_guess.trtl")
        {
            vec!["50", "25", "37"]
        } else {
            Vec::new()
        };
        let mut host = InMemoryHost::with_inputs(inputs);
        Vm::new(program, &mut host, RunConfig::default())
            .run()
            .unwrap_or_else(|error| panic!("{} should run:\n{error}", file.display()));
        assert!(
            !host.stdout().is_empty(),
            "{} should print something",
            file.display()
        );
    }
}

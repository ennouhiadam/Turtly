use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::ast::{Stmt, StmtKind};
use crate::compiler::{compile_with_options, CompileOptions};
use crate::error::{Error, ErrorKind};
use crate::host::InMemoryHost;
use crate::lexer::{lex, normalize_source};
use crate::parser::parse;
use crate::vm::{Coverage, RunConfig, Vm};

const BEFORE_EACH: &str = "before_each";
const AFTER_EACH: &str = "after_each";

pub fn test_command(args: &[String]) -> Result<i32, String> {
    let mut filter: Option<String> = None;
    let mut targets: Vec<PathBuf> = Vec::new();
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--filter" => {
                index += 1;
                let Some(value) = args.get(index) else {
                    return Err(
                        "Oops! `--filter` needs text to match.\nTry `turtly test --filter add tests`."
                            .to_string(),
                    );
                };
                if filter.is_some() {
                    return Err("Oops! Use `--filter` only once.".to_string());
                }
                filter = Some(value.clone());
            }
            value if value.starts_with('-') => {
                return Err(format!(
                    "Oops! I don't know the test option `{value}`.\nUse `turtly test [--filter <text>] <file.trtl|folder>...`."
                ))
            }
            value => targets.push(PathBuf::from(value)),
        }
        index += 1;
    }
    if targets.is_empty() {
        return Err(
            "Oops! Which file or folder should I test?\nTry `turtly test tests`.".to_string(),
        );
    }
    let explicit: HashSet<PathBuf> = targets
        .iter()
        .filter(|target| !target.is_dir())
        .cloned()
        .collect();
    let files = collect_test_files(&targets)?;
    if files.is_empty() {
        return Err("Oops! I couldn't find any `.trtl` files to test.".to_string());
    }

    let mut passed = 0usize;
    let mut failed = 0usize;
    let mut file_failures = 0usize;
    let mut discovered_tests = 0usize;

    for file in &files {
        let source = read_test_file(file)?;
        let normalized = normalize_source(&source);
        let program = match compile_with_options(
            &source,
            CompileOptions {
                source_path: Some(file.to_path_buf()),
                start_line: None,
            },
        ) {
            Ok(program) => program,
            Err(error) => {
                println!("FAILED {}", file.display());
                print_error_block(&error, 2);
                file_failures += 1;
                continue;
            }
        };
        let statements = match lex(&normalized).and_then(parse) {
            Ok(statements) => statements,
            Err(error) => {
                println!("FAILED {}", file.display());
                print_error_block(&error.attach_source(&normalized), 2);
                file_failures += 1;
                continue;
            }
        };
        let mut tests: Vec<String> = Vec::new();
        let mut has_before = false;
        let mut has_after = false;
        let mut seen = HashSet::new();
        let mut invalid: Option<(u32, String)> = None;
        for (name, params, line) in local_functions(&statements) {
            if name == BEFORE_EACH || name == AFTER_EACH {
                if params != 0 {
                    invalid = Some((line, format!("The `{name}` hook needs no parameters.")));
                    break;
                }
                if !seen.insert(name.clone()) {
                    invalid = Some((line, format!("Define `{name}` only once in a test file.")));
                    break;
                }
                if name == BEFORE_EACH {
                    has_before = true;
                } else {
                    has_after = true;
                }
            } else if name.starts_with("test_") {
                if params != 0 {
                    invalid = Some((line, format!("The test `{name}` needs no parameters.")));
                    break;
                }
                if !seen.insert(name.clone()) {
                    invalid = Some((
                        line,
                        format!("There is already a test called `{name}`. Rename one of them."),
                    ));
                    break;
                }
                tests.push(name);
            }
        }
        if let Some((line, message)) = invalid {
            println!("FAILED {}", file.display());
            let error = Error::new(ErrorKind::Compile, line, message).attach_source(&normalized);
            print_error_block(&error, 2);
            file_failures += 1;
            continue;
        }
        discovered_tests += tests.len();
        let selected: Vec<&String> = tests
            .iter()
            .filter(|name| {
                filter
                    .as_ref()
                    .map(|needle| name.contains(needle))
                    .unwrap_or(true)
            })
            .collect();
        if selected.is_empty() {
            if tests.is_empty() && explicit.contains(file) {
                println!("No tests found in `{}`.", file.display());
            }
            continue;
        }

        let count = selected.len();
        println!(
            "running {count} test{} in {}",
            if count == 1 { "" } else { "s" },
            file.display()
        );
        let mut coverage = Coverage::default();
        let mut setup_failed = false;

        for (index, test_name) in selected.into_iter().enumerate() {
            let mut host = InMemoryHost::new();
            let mut vm = Vm::new(program.clone(), &mut host, RunConfig::default());
            vm.enable_coverage();
            let mut errors: Vec<(&'static str, Error)> = Vec::new();
            let setup_ok = match vm.run() {
                Ok(()) => true,
                Err(error) if index == 0 => {
                    println!("FAILED {} (top-level setup)", file.display());
                    print_error_block(&error, 2);
                    file_failures += 1;
                    setup_failed = true;
                    break;
                }
                Err(error) => {
                    errors.push(("setup", error));
                    false
                }
            };
            let mut before_ok = setup_ok;
            if setup_ok && has_before {
                if let Err(error) = vm.run_function(BEFORE_EACH) {
                    errors.push((BEFORE_EACH, error));
                    before_ok = false;
                }
            }
            if before_ok {
                if let Err(error) = vm.run_function(test_name) {
                    errors.push(("test", error));
                }
            }
            if setup_ok && has_after {
                if let Err(error) = vm.run_function(AFTER_EACH) {
                    errors.push((AFTER_EACH, error));
                }
            }
            if let Some(test_coverage) = vm.coverage() {
                coverage.merge(test_coverage);
            }
            let output = host.stdout().to_string();
            if errors.is_empty() {
                passed += 1;
                println!("ok {test_name}");
            } else {
                failed += 1;
                println!("FAILED {test_name}");
                for (stage, error) in &errors {
                    if *stage == "test" {
                        print_error_block(error, 2);
                    } else {
                        println!("  in {stage}:");
                        print_error_block(error, 4);
                    }
                }
                if !output.trim().is_empty() {
                    println!("  test output:");
                    for line in output.lines() {
                        println!("    {line}");
                    }
                }
            }
        }
        if setup_failed {
            continue;
        }
        let covered = coverage.covered_instructions();
        let total = coverage.total_instructions();
        let percent = (covered * 100).checked_div(total).unwrap_or(100);
        println!("coverage: {covered}/{total} instructions ({percent}%)");
    }

    if passed == 0 && failed == 0 && file_failures == 0 {
        match &filter {
            Some(filter) if discovered_tests > 0 => {
                println!("No tests matched `--filter {filter}`.");
            }
            _ => {
                println!("I didn't find any tests. Define top-level functions named `test_...`.");
            }
        }
        return Ok(1);
    }
    if failed == 0 && file_failures == 0 {
        println!("test result: ok. {passed} passed.");
        Ok(0)
    } else {
        let mut summary = format!("test result: FAILED. {passed} passed; {failed} failed");
        if file_failures > 0 {
            summary.push_str(&format!(
                "; {file_failures} file{} failed",
                if file_failures == 1 { "" } else { "s" }
            ));
        }
        println!("{summary}.");
        Ok(1)
    }
}

fn local_functions(statements: &[Stmt]) -> Vec<(String, usize, u32)> {
    let mut functions = Vec::new();
    for statement in statements {
        match &statement.kind {
            StmtKind::Func { name, params, .. } => {
                functions.push((name.clone(), params.len(), statement.line));
            }
            StmtKind::Export { declaration } => {
                if let StmtKind::Func { name, params, .. } = &declaration.kind {
                    functions.push((name.clone(), params.len(), statement.line));
                }
            }
            _ => {}
        }
    }
    functions
}

fn print_error_block(error: &Error, indent: usize) {
    let padding = " ".repeat(indent);
    for line in format!("{error}").lines() {
        println!("{padding}{line}");
    }
}

fn read_test_file(path: &Path) -> Result<String, String> {
    if path.extension().and_then(|extension| extension.to_str()) != Some("trtl") {
        return Err(format!(
            "Oops! Turtly programs must end in `.trtl`, but `{}` does not.",
            path.display()
        ));
    }
    let bytes = fs::read(path)
        .map_err(|error| format!("Oops! I couldn't open `{}`: {error}", path.display()))?;
    String::from_utf8(bytes)
        .map_err(|_| format!("Oops! `{}` isn't valid UTF-8 text.", path.display()))
}

fn collect_test_files(targets: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    for target in targets {
        if target.is_dir() {
            collect_trtl(target, &mut files)?;
        } else {
            files.push(target.clone());
        }
    }
    files.sort();
    files.dedup();
    Ok(files)
}

fn collect_trtl(directory: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(directory).map_err(|error| {
        format!(
            "Oops! I couldn't read the folder `{}`: {error}",
            directory.display()
        )
    })?;
    let mut paths = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| {
            format!(
                "Oops! I couldn't read the folder `{}`: {error}",
                directory.display()
            )
        })?;
        paths.push(entry.path());
    }
    paths.sort();
    for path in paths {
        let metadata = fs::symlink_metadata(&path)
            .map_err(|error| format!("Oops! I couldn't inspect `{}`: {error}", path.display()))?;
        if metadata.file_type().is_symlink() {
            continue;
        }
        if metadata.is_dir() {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("");
            if name.starts_with('.') || name == "target" {
                continue;
            }
            collect_trtl(&path, files)?;
        } else if path.extension().and_then(|extension| extension.to_str()) == Some("trtl") {
            let hidden = path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with('.'));
            if !hidden {
                files.push(path);
            }
        }
    }
    Ok(())
}

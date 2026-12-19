use std::io::Write;
use std::process::{Command, Stdio};

fn turtly() -> Command {
    Command::new(env!("CARGO_BIN_EXE_turtly"))
}

fn feed(input: &str) -> std::process::Output {
    let mut child = turtly()
        .arg("repl")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("turtly repl should start");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn lines(output: &std::process::Output) -> Vec<String> {
    let mut text = String::from_utf8_lossy(&output.stdout).to_string();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    text.lines().map(|line| line.to_string()).collect()
}

#[test]
fn version_shows_the_exact_week_release() {
    let output = turtly()
        .arg("--version")
        .output()
        .expect("turtly should run");
    assert!(output.status.success());
    let package = env!("CARGO_PKG_VERSION");
    let expected = package;
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        format!("turtly {expected}")
    );
}

#[test]
fn repl_evaluates_expressions_and_prints_values() {
    let output = feed("2 + 2\n:exit\n");
    assert!(output.status.success());
    let out = lines(&output);
    assert!(out.iter().any(|line| line.trim() == "4"), "got: {out:?}");
}

#[test]
fn repl_keeps_variables_across_inputs() {
    let output = feed("let x = 5\nx * 3\n:exit\n");
    assert!(output.status.success());
    let out = lines(&output);
    assert!(out.iter().any(|line| line.trim() == "15"), "got: {out:?}");
}

#[test]
fn repl_supports_multiline_blocks() {
    let output = feed("func add(a, b):\n    return a + b;\nadd(2, 3)\n:exit\n");
    assert!(output.status.success());
    let out = lines(&output);
    assert!(out.iter().any(|line| line.trim() == "5"), "got: {out:?}");
}

#[test]
fn repl_uses_underscore_for_last_expression() {
    let output = feed("7 * 6\n_ + 1\n:exit\n");
    assert!(output.status.success());
    let out = lines(&output);
    assert!(out.iter().any(|line| line.trim() == "42"), "got: {out:?}");
    assert!(out.iter().any(|line| line.trim() == "43"), "got: {out:?}");
}

#[test]
fn repl_recovers_from_runtime_errors() {
    let output = feed("1 / 0\nlet ok = 9\nok\n:exit\n");
    assert!(output.status.success());
    let out = lines(&output);
    assert!(
        out.iter().any(|line| line.contains("can't divide by zero")),
        "got: {out:?}"
    );
    assert!(out.iter().any(|line| line.trim() == "9"), "got: {out:?}");
}

#[test]
fn repl_redefines_globals() {
    let output = feed("let a = 1\nlet a = 10\na\n:exit\n");
    assert!(output.status.success());
    let out = lines(&output);
    assert!(out.iter().any(|line| line.trim() == "10"), "got: {out:?}");
}

#[test]
fn check_json_reports_success() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let file = root.join("examples/hello.trtl");
    let output = turtly()
        .arg("check")
        .arg(&file)
        .arg("--json")
        .output()
        .expect("turtly check should run");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    let trimmed = text.trim();
    assert!(trimmed.starts_with("{\"ok\":true,"), "got: {trimmed}");
    assert!(trimmed.contains("\"errors\":[]"), "got: {trimmed}");
    assert!(trimmed.contains("\"instructions\":"), "got: {trimmed}");
    assert!(trimmed.ends_with('}'), "got: {trimmed}");
}

#[test]
fn check_json_reports_errors() {
    let dir = std::env::temp_dir().join(format!("turtly-json-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("bad.trtl");
    std::fs::write(&file, "let = 5\n").unwrap();
    let output = turtly()
        .arg("check")
        .arg(&file)
        .arg("--json")
        .output()
        .expect("turtly check should run");
    assert!(!output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    let trimmed = text.trim();
    assert!(trimmed.starts_with("{\"ok\":false,"), "got: {trimmed}");
    assert!(trimmed.contains("\"line\":1"), "got: {trimmed}");
    assert!(trimmed.contains("\"message\":"), "got: {trimmed}");
    assert!(
        trimmed.contains("can't be used as a variable"),
        "got: {trimmed}"
    );
    assert!(trimmed.ends_with('}'), "got: {trimmed}");
    std::fs::remove_dir_all(&dir).ok();
}

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("turtly-{name}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn test_runner_discovers_passing_tests_and_reports_coverage() {
    let dir = temp_dir("test-pass");
    let file = dir.join("math_test.trtl");
    std::fs::write(
        &file,
        "func add(a, b):\n    return a + b\n\nfunc test_add():\n    assert_eq(add(2, 3), 5)\n\nfunc test_truthy():\n    assert(true)\n",
    )
    .unwrap();
    let output = turtly()
        .arg("test")
        .arg(&file)
        .output()
        .expect("turtly test should run");
    assert!(
        output.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("running 2 tests in"), "got: {text}");
    assert!(text.contains("ok test_add"), "got: {text}");
    assert!(text.contains("ok test_truthy"), "got: {text}");
    assert!(text.contains("coverage: "), "got: {text}");
    assert!(text.contains("instructions ("), "got: {text}");
    assert!(text.contains("test result: ok. 2 passed."), "got: {text}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn test_runner_reports_failures_and_captured_output() {
    let dir = temp_dir("test-fail");
    let file = dir.join("math_test.trtl");
    std::fs::write(
        &file,
        "func test_fails():\n    output(\"before boom\")\n    assert_eq(1 + 1, 3)\n\nfunc test_passes():\n    assert(true)\n",
    )
    .unwrap();
    let output = turtly()
        .arg("test")
        .arg(&file)
        .output()
        .expect("turtly test should run");
    assert!(!output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("FAILED test_fails"), "got: {text}");
    assert!(
        text.contains("`assert_eq` failed: expected 3, but found 2."),
        "got: {text}"
    );
    assert!(text.contains("assert_eq(1 + 1, 3)"), "got: {text}");
    assert!(text.contains("test output:"), "got: {text}");
    assert!(text.contains("before boom"), "got: {text}");
    assert!(text.contains("ok test_passes"), "got: {text}");
    assert!(
        text.contains("test result: FAILED. 1 passed; 1 failed."),
        "got: {text}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn test_runner_filter_selects_tests_by_substring() {
    let dir = temp_dir("test-filter");
    let file = dir.join("ops_test.trtl");
    std::fs::write(
        &file,
        "func test_add():\n    assert_eq(1 + 1, 2)\n\nfunc test_subtract():\n    assert_eq(3 - 1, 2)\n",
    )
    .unwrap();
    let output = turtly()
        .arg("test")
        .arg("--filter")
        .arg("add")
        .arg(&file)
        .output()
        .expect("turtly test should run");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("ok test_add"), "got: {text}");
    assert!(!text.contains("test_subtract"), "got: {text}");
    assert!(text.contains("test result: ok. 1 passed."), "got: {text}");

    let missing = turtly()
        .arg("test")
        .arg("--filter")
        .arg("missing")
        .arg(&file)
        .output()
        .expect("turtly test should run");
    assert!(!missing.status.success());
    let missing_text = String::from_utf8_lossy(&missing.stdout);
    assert!(
        missing_text.contains("No tests matched `--filter missing`."),
        "got: {missing_text}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn test_runner_runs_hooks_and_isolates_globals_per_test() {
    let dir = temp_dir("test-hooks");
    let file = dir.join("hooks_test.trtl");
    std::fs::write(
        &file,
        "let items = [1, 2]\nlet seen = 0\n\nfunc before_each():\n    global seen\n    global items\n    let seen += 1\n    let items = [9]\n\nfunc test_one():\n    global items\n    assert_eq(seen, 1)\n    assert_eq(items, [9])\n    let items = [8, 8]\n\nfunc test_two():\n    assert_eq(seen, 1)\n    assert_eq(items, [9])\n",
    )
    .unwrap();
    let output = turtly()
        .arg("test")
        .arg(&file)
        .output()
        .expect("turtly test should run");
    assert!(
        output.status.success(),
        "stdout: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("ok test_one"), "got: {text}");
    assert!(text.contains("ok test_two"), "got: {text}");
    assert!(text.contains("test result: ok. 2 passed."), "got: {text}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn test_runner_reports_after_each_failures() {
    let dir = temp_dir("test-after");
    let file = dir.join("after_test.trtl");
    std::fs::write(
        &file,
        "func after_each():\n    assert_eq(1, 2)\n\nfunc test_body():\n    assert(true)\n",
    )
    .unwrap();
    let output = turtly()
        .arg("test")
        .arg(&file)
        .output()
        .expect("turtly test should run");
    assert!(!output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("FAILED test_body"), "got: {text}");
    assert!(text.contains("in after_each:"), "got: {text}");
    assert!(
        text.contains("`assert_eq` failed: expected 2, but found 1."),
        "got: {text}"
    );
    assert!(
        text.contains("test result: FAILED. 0 passed; 1 failed."),
        "got: {text}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn test_runner_rejects_bad_test_declarations_and_empty_files() {
    let dir = temp_dir("test-invalid");
    let bad = dir.join("bad_test.trtl");
    std::fs::write(&bad, "func test_bad(x):\n    assert(true)\n").unwrap();
    let output = turtly()
        .arg("test")
        .arg(&bad)
        .output()
        .expect("turtly test should run");
    assert!(!output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("FAILED"), "got: {text}");
    assert!(
        text.contains("The test `test_bad` needs no parameters."),
        "got: {text}"
    );

    let empty = dir.join("no_tests.trtl");
    std::fs::write(&empty, "func add(a, b):\n    return a + b\n").unwrap();
    let output = turtly()
        .arg("test")
        .arg(&empty)
        .output()
        .expect("turtly test should run");
    assert!(!output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("No tests found in `"), "got: {text}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn test_runner_scans_folders_and_reports_file_failures() {
    let dir = temp_dir("test-folder");
    let nested = dir.join("nested");
    let hidden = dir.join(".hidden");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::create_dir_all(&hidden).unwrap();
    std::fs::write(
        nested.join("good_test.trtl"),
        "func test_good():\n    assert(true)\n",
    )
    .unwrap();
    std::fs::write(dir.join("bad_test.trtl"), "func test_bad(:\n").unwrap();
    std::fs::write(
        hidden.join("skip_test.trtl"),
        "func test_skip():\n    assert(false)\n",
    )
    .unwrap();
    let output = turtly()
        .arg("test")
        .arg(&dir)
        .output()
        .expect("turtly test should run");
    assert!(!output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("ok test_good"), "got: {text}");
    assert!(text.contains("FAILED"), "got: {text}");
    assert!(!text.contains("test_skip"), "got: {text}");
    assert!(
        text.contains("test result: FAILED. 1 passed; 0 failed; 1 file failed."),
        "got: {text}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn test_runner_reports_top_level_setup_failures() {
    let dir = temp_dir("test-setup");
    let file = dir.join("setup_test.trtl");
    std::fs::write(
        &file,
        "func test_never_runs():\n    assert(true)\n\noutput(1 / 0)\n",
    )
    .unwrap();
    let output = turtly()
        .arg("test")
        .arg(&file)
        .output()
        .expect("turtly test should run");
    assert!(!output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("(top-level setup)"), "got: {text}");
    assert!(text.contains("can't divide by zero"), "got: {text}");
    assert!(!text.contains("ok test_never_runs"), "got: {text}");
    assert!(
        text.contains("test result: FAILED. 0 passed; 0 failed; 1 file failed."),
        "got: {text}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn test_runner_usage_errors_exit_with_code_two() {
    let output = turtly()
        .arg("test")
        .output()
        .expect("turtly test should run");
    assert_eq!(output.status.code(), Some(2));
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(
        text.contains("Which file or folder should I test?"),
        "got: {text}"
    );
}

#[test]
fn lint_reports_documented_warning_rules() {
    let dir = temp_dir("lint-rules");
    let lib = dir.join("lib");
    std::fs::create_dir_all(&lib).unwrap();
    std::fs::write(
        lib.join("dep.trtl"),
        "export func helper():\n    return 1\n",
    )
    .unwrap();
    let file = dir.join("main.trtl");
    std::fs::write(
        &file,
        "import \"lib/dep.trtl\";\n\
         let unused_top = 1;\n\
         let kept = 2;\n\
         let assigned = 3;\n\
         record UnusedRecord:\n\
         \x20   field\n\
         enum UnusedEnum:\n\
         \x20   alpha\n\
         func unused_func():\n\
         \x20   pass\n\
         func demo(unused_param):\n\
         \x20   global unused_global\n\
         \x20   let unused_local = 1\n\
         \x20   let same = 1;\n\
         \x20   let same = same;\n\
         \x20   return 1\n\
         func early():\n\
         \x20   return 1\n\
         \x20   output.nl(\"never\")\n\
         if false:\n\
         \x20   pass\n\
         output.nl(kept, assigned, demo(0), early());\n",
    )
    .unwrap();
    let output = turtly()
        .arg("lint")
        .arg(&file)
        .output()
        .expect("turtly lint should run");
    assert_eq!(output.status.code(), Some(1));
    let text = String::from_utf8_lossy(&output.stdout);
    for rule in [
        "unused-import",
        "unused-variable",
        "unused-parameter",
        "unused-function",
        "unused-type",
        "unused-global",
        "self-assignment",
        "unreachable-code",
        "empty-block",
    ] {
        assert!(
            text.contains(&format!("warning[{rule}]")),
            "missing {rule} in: {text}"
        );
    }
    assert!(
        text.contains("main.trtl:13:"),
        "unused global line in: {text}"
    );
    assert!(text.contains("lint: "), "missing summary in: {text}");
    assert!(
        text.contains("0 errors in 1 file"),
        "missing summary in: {text}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn lint_accepts_clean_defaults_and_imported_helpers() {
    let dir = temp_dir("lint-clean");
    let lib = dir.join("lib");
    std::fs::create_dir_all(&lib).unwrap();
    std::fs::write(
        lib.join("dep.trtl"),
        "export func helper(value):\n    return value + 1\n",
    )
    .unwrap();
    let file = dir.join("main.trtl");
    std::fs::write(
        &file,
        "import \"lib/dep.trtl\";\n\
         let _scratch = 1;\n\
         func add(a, b = helper(4)):\n\
         \x20   return a + b\n\
         func test_add():\n\
         \x20   assert_eq(add(1), 6)\n\
         output.nl(add(1));\n",
    )
    .unwrap();
    let output = turtly()
        .arg("lint")
        .arg(&file)
        .output()
        .expect("turtly lint should run");
    assert!(
        output.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("lint: clean in 1 file."), "got: {text}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn lint_json_output_has_rules_and_counts() {
    let dir = temp_dir("lint-json");
    let file = dir.join("main.trtl");
    std::fs::write(&file, "let unused = 1\n").unwrap();
    let output = turtly()
        .arg("lint")
        .arg("--json")
        .arg(&file)
        .output()
        .expect("turtly lint should run");
    assert_eq!(output.status.code(), Some(1));
    let parsed = turtly::json::Json::parse(String::from_utf8_lossy(&output.stdout).trim())
        .expect("lint --json should be JSON");
    assert_eq!(
        parsed.get("ok").and_then(turtly::json::Json::as_bool),
        Some(false)
    );
    assert_eq!(
        parsed.get("warnings").and_then(turtly::json::Json::as_i64),
        Some(1)
    );
    assert_eq!(
        parsed.get("errors").and_then(turtly::json::Json::as_i64),
        Some(0)
    );
    let files = parsed
        .get("files")
        .and_then(turtly::json::Json::as_array)
        .unwrap();
    let diagnostics = files[0]
        .get("diagnostics")
        .and_then(turtly::json::Json::as_array)
        .unwrap();
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(
        diagnostics[0]
            .get("rule")
            .and_then(turtly::json::Json::as_str),
        Some("unused-variable")
    );
    assert_eq!(
        diagnostics[0]
            .get("severity")
            .and_then(turtly::json::Json::as_str),
        Some("warning")
    );
    assert_eq!(
        diagnostics[0]
            .get("line")
            .and_then(turtly::json::Json::as_i64),
        Some(1)
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn lint_fix_removes_unused_import_and_reports_the_fix() {
    let dir = temp_dir("lint-fix");
    let lib = dir.join("dep.trtl");
    std::fs::write(&lib, "export func helper():\n    return 1\n").unwrap();
    let file = dir.join("main.trtl");
    std::fs::write(&file, "import \"dep.trtl\";\noutput.nl(\"ok\");\n").unwrap();
    let before = turtly()
        .arg("lint")
        .arg(&file)
        .output()
        .expect("turtly lint should run");
    assert_eq!(before.status.code(), Some(1));
    let text = String::from_utf8_lossy(&before.stdout);
    assert!(text.contains("(fixable with --fix)"), "got: {text}");
    let fixed = turtly()
        .arg("lint")
        .arg("--fix")
        .arg(&file)
        .output()
        .expect("turtly lint should run");
    assert!(fixed.status.success());
    let text = String::from_utf8_lossy(&fixed.stdout);
    assert!(text.contains("Fixed 1 issue."), "got: {text}");
    assert!(text.contains("lint: clean in 1 file."), "got: {text}");
    let updated = std::fs::read_to_string(&file).unwrap();
    assert!(!updated.contains("import"), "got: {updated}");
    assert!(updated.contains("output.nl"), "got: {updated}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn lint_reports_compile_errors_as_errors() {
    let dir = temp_dir("lint-error");
    let file = dir.join("bad.trtl");
    std::fs::write(&file, "let = 5\n").unwrap();
    let output = turtly()
        .arg("lint")
        .arg(&file)
        .output()
        .expect("turtly lint should run");
    assert_eq!(output.status.code(), Some(1));
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("error[compile-error]"), "got: {text}");
    assert!(text.contains("1 error in 1 file"), "got: {text}");
    let json = turtly()
        .arg("lint")
        .arg("--json")
        .arg(&file)
        .output()
        .expect("turtly lint should run");
    assert_eq!(json.status.code(), Some(1));
    let parsed = turtly::json::Json::parse(String::from_utf8_lossy(&json.stdout).trim()).unwrap();
    assert_eq!(
        parsed.get("errors").and_then(turtly::json::Json::as_i64),
        Some(1)
    );
    assert_eq!(
        parsed.get("warnings").and_then(turtly::json::Json::as_i64),
        Some(0)
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn lint_scans_folders_and_skips_hidden_and_target_folders() {
    let dir = temp_dir("lint-folder");
    for folder in ["src", ".hidden", "target"] {
        std::fs::create_dir_all(dir.join(folder)).unwrap();
    }
    std::fs::write(dir.join("src/clean.trtl"), "output.nl(1);\n").unwrap();
    std::fs::write(dir.join("src/dirty.trtl"), "let unused = 1\n").unwrap();
    std::fs::write(dir.join(".hidden/bad.trtl"), "let hidden_unused = 1\n").unwrap();
    std::fs::write(dir.join("target/bad.trtl"), "let target_unused = 1\n").unwrap();
    let output = turtly()
        .arg("lint")
        .arg(&dir)
        .output()
        .expect("turtly lint should run");
    assert_eq!(output.status.code(), Some(1));
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("dirty.trtl"), "got: {text}");
    assert!(text.contains("unused-variable"), "got: {text}");
    assert!(!text.contains("hidden_unused"), "got: {text}");
    assert!(!text.contains("target_unused"), "got: {text}");
    assert!(
        text.contains("1 warning, 0 errors in 2 files (1 clean)"),
        "got: {text}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn completions_cover_all_shells_and_reject_bad_usage() {
    let cases: [(&str, &[&str]); 4] = [
        (
            "bash",
            &["_turtly()", "complete -F _turtly turtly", "--template"],
        ),
        (
            "zsh",
            &["#compdef turtly", "_arguments", "library app game"],
        ),
        (
            "fish",
            &[
                "complete -c turtly",
                "-l template",
                "bash zsh fish powershell",
            ],
        ),
        (
            "powershell",
            &[
                "Register-ArgumentCompleter",
                "CommandName turtly",
                "library",
            ],
        ),
    ];
    for (shell, expected) in cases {
        let output = turtly()
            .args(["completions", shell])
            .output()
            .expect("turtly completions should run");
        assert!(output.status.success(), "shell {shell} failed");
        let text = String::from_utf8_lossy(&output.stdout);
        assert!(!text.trim().is_empty(), "shell {shell} produced nothing");
        for needle in expected {
            assert!(
                text.contains(needle),
                "shell {shell} completion is missing `{needle}`:\n{text}"
            );
        }
    }
    if Command::new("bash").arg("--version").output().is_ok() {
        let output = turtly().args(["completions", "bash"]).output().unwrap();
        let mut child = Command::new("bash")
            .args(["-n"])
            .stdin(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(&output.stdout)
            .unwrap();
        let checked = child.wait_with_output().unwrap();
        assert!(
            checked.status.success(),
            "bash completion syntax is invalid"
        );
    }

    let missing = turtly()
        .arg("completions")
        .output()
        .expect("turtly completions should run");
    assert_eq!(missing.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&missing.stderr)
            .contains("Which shell should I write completions for?"),
        "got: {}",
        String::from_utf8_lossy(&missing.stderr)
    );

    let unknown = turtly()
        .args(["completions", "tcsh"])
        .output()
        .expect("turtly completions should run");
    assert_eq!(unknown.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&unknown.stderr).contains("I don't know the shell `tcsh`"),
        "got: {}",
        String::from_utf8_lossy(&unknown.stderr)
    );

    let extra = turtly()
        .args(["completions", "bash", "zsh"])
        .output()
        .expect("turtly completions should run");
    assert_eq!(extra.status.code(), Some(2));
}

#[test]
fn man_page_documents_commands_and_options() {
    let output = turtly().arg("man").output().expect("turtly man should run");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    for needle in [
        ".TH TURTLY 1",
        ".SH NAME",
        ".SH COMMANDS",
        ".B lsp",
        ".B dap",
        ".B completions",
        ".B man",
        ".B new",
        "\\-\\-template",
        "console|library|app|game",
        ".SH EXIT STATUS",
    ] {
        assert!(text.contains(needle), "man page is missing `{needle}`");
    }
    let bad = turtly()
        .args(["man", "extra"])
        .output()
        .expect("turtly man should run");
    assert_eq!(bad.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&bad.stderr).contains("don't know the man option `extra`"),
        "got: {}",
        String::from_utf8_lossy(&bad.stderr)
    );
}

#[test]
fn lint_usage_errors_exit_with_code_two() {
    let output = turtly()
        .arg("lint")
        .output()
        .expect("turtly lint should run");
    assert_eq!(output.status.code(), Some(2));
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(
        text.contains("Which file or folder should I lint?"),
        "got: {text}"
    );

    let bad = turtly()
        .arg("lint")
        .arg("--unknown")
        .output()
        .expect("turtly lint should run");
    assert_eq!(bad.status.code(), Some(2));
    let text = String::from_utf8_lossy(&bad.stderr);
    assert!(
        text.contains("I don't know the lint option `--unknown`"),
        "got: {text}"
    );
}

use std::fs;
use std::path::Path;
use std::process::Command;

fn python() -> Option<&'static str> {
    ["python3", "python"].into_iter().find(|&name| {
        Command::new(name)
            .arg("--version")
            .output()
            .map(|output| output.status.success())
            .unwrap_or(false)
    })
}

#[test]
fn vscode_extension_builds_and_grammar_covers_examples() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let extension = root.join("editors/vscode");
    for relative in [
        "package.json",
        "extension.js",
        "language-configuration.json",
        "syntaxes/turtly.tmLanguage.json",
        "snippets/turtly.json",
        "fileicons/turtly-icon-theme.json",
        "fileicons/file-icon.png",
        "assets/icon.png",
        "assets/file-icon.png",
        "README.md",
        "CHANGELOG.md",
        "LICENSE",
    ] {
        assert!(
            extension.join(relative).is_file(),
            "missing extension file: {relative}"
        );
    }

    let Some(python) = python() else {
        println!("skipping VS Code extension tests: python is not installed");
        return;
    };

    let grammar = Command::new(python)
        .arg(extension.join("test/grammar_test.py"))
        .current_dir(root)
        .output()
        .expect("grammar test should start");
    assert!(
        grammar.status.success(),
        "grammar test failed:\n{}{}",
        String::from_utf8_lossy(&grammar.stdout),
        String::from_utf8_lossy(&grammar.stderr)
    );

    let output = std::env::temp_dir().join(format!("turtly-vsix-{}.vsix", std::process::id()));
    fs::remove_file(&output).ok();
    let build = Command::new(python)
        .arg("build_vsix.py")
        .arg("--out")
        .arg(&output)
        .current_dir(&extension)
        .output()
        .expect("VSIX build should start");
    assert!(
        build.status.success(),
        "VSIX build failed:\n{}{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr)
    );
    let metadata = fs::metadata(&output).expect("VSIX should exist");
    assert!(metadata.len() > 1024, "VSIX is unexpectedly small");
    fs::remove_file(&output).ok();
}

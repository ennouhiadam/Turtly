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
        "language.js",
        "language-configuration.json",
        "syntaxes/turtly.tmLanguage.json",
        "snippets/turtly.json",
        "fileicons/turtly-icon-theme.json",
        "fileicons/file-icon.png",
        "assets/icon.png",
        "assets/file-icon.png",
        "readme.md",
        "changelog.md",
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

    let node = ["node", "nodejs"].into_iter().find(|&name| {
        Command::new(name)
            .arg("--version")
            .output()
            .map(|output| output.status.success())
            .unwrap_or(false)
    });
    if let Some(node) = node {
        let js = Command::new(node)
            .arg(extension.join("test/language_test.js"))
            .current_dir(root)
            .output()
            .expect("language test should start");
        assert!(
            js.status.success(),
            "extension language tests failed:\n{}{}",
            String::from_utf8_lossy(&js.stdout),
            String::from_utf8_lossy(&js.stderr)
        );
        for script in ["extension.js", "language.js"] {
            let syntax = Command::new(node)
                .arg("--check")
                .arg(extension.join(script))
                .current_dir(root)
                .output()
                .expect("syntax check should start");
            assert!(
                syntax.status.success(),
                "extension syntax check failed for {script}:\n{}{}",
                String::from_utf8_lossy(&syntax.stdout),
                String::from_utf8_lossy(&syntax.stderr)
            );
        }
    } else {
        println!("skipping extension language tests: node is not installed");
    }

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
    let second =
        std::env::temp_dir().join(format!("turtly-vsix-{}-second.vsix", std::process::id()));
    fs::remove_file(&second).ok();
    let rebuild = Command::new(python)
        .arg("build_vsix.py")
        .arg("--out")
        .arg(&second)
        .current_dir(&extension)
        .output()
        .expect("second VSIX build should start");
    assert!(
        rebuild.status.success(),
        "second VSIX build failed:\n{}{}",
        String::from_utf8_lossy(&rebuild.stdout),
        String::from_utf8_lossy(&rebuild.stderr)
    );
    assert_eq!(
        fs::read(&output).unwrap(),
        fs::read(&second).unwrap(),
        "VSIX builds should be byte-for-byte identical"
    );
    fs::remove_file(&second).ok();
    let inspect = Command::new(python)
        .args([
            "-c",
            r#"
import json, sys, zipfile
from xml.etree import ElementTree as ET
with zipfile.ZipFile(sys.argv[1]) as archive:
    names = set(archive.namelist())
    package = json.loads(archive.read("extension/package.json"))
    root = ET.fromstring(archive.read("extension.vsixmanifest"))
namespace = {"vsix": "http://schemas.microsoft.com/developer/vsx-schema/2011"}
assets = {asset.attrib["Type"]: asset.attrib["Path"] for asset in root.findall("vsix:Assets/vsix:Asset", namespace)}
assert package["icon"] == "assets/icon.png", package["icon"]
assert "extension/assets/icon.png" in names
assert assets["Microsoft.VisualStudio.Services.Icons.Default"] == "extension/assets/icon.png", assets
for path in assets.values():
    assert path in names, path
"#,
            output.to_str().unwrap(),
        ])
        .output()
        .expect("VSIX inspection should start");
    assert!(
        inspect.status.success(),
        "VSIX manifest check failed:\n{}{}",
        String::from_utf8_lossy(&inspect.stdout),
        String::from_utf8_lossy(&inspect.stderr)
    );
    fs::remove_file(&output).ok();
}

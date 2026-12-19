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
fn sbom_records_release_metadata() {
    let Some(python) = python() else {
        println!("skipping SBOM test: python is not installed");
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let output = std::env::temp_dir().join(format!("turtly-sbom-{}.json", std::process::id()));
    fs::remove_file(&output).ok();
    let generate = Command::new(python)
        .arg("tools/sbom.py")
        .args([
            "--version",
            "26.51.3",
            "--extension",
            "0.2.2",
            "--commit",
            "testcommit",
            "--toolchain",
            "rustc test",
            "--out",
        ])
        .arg(&output)
        .current_dir(root)
        .output()
        .expect("SBOM generation should start");
    assert!(
        generate.status.success(),
        "SBOM generation failed:\n{}{}",
        String::from_utf8_lossy(&generate.stdout),
        String::from_utf8_lossy(&generate.stderr)
    );
    let validate = Command::new(python)
        .arg("-c")
        .arg(
            r#"import json, sys
with open(sys.argv[1], encoding="utf-8") as handle:
    data = json.load(handle)
assert data["bomFormat"] == "CycloneDX"
assert data["specVersion"] == "1.5"
assert data["components"] == []
component = data["metadata"]["component"]
assert component["version"] == "26.51.3"
properties = {item["name"]: item["value"] for item in component["properties"]}
assert properties["source_commit"] == "testcommit"
assert properties["extension_version"] == "0.2.2"
assert properties["rust_toolchain"] == "rustc test"
assert properties["published_binaries"] == "turtly,turtly-lsp,turtly-dap"
"#,
        )
        .arg(&output)
        .output()
        .expect("SBOM validation should start");
    fs::remove_file(&output).ok();
    assert!(
        validate.status.success(),
        "SBOM validation failed:\n{}{}",
        String::from_utf8_lossy(&validate.stdout),
        String::from_utf8_lossy(&validate.stderr)
    );
}

#[test]
fn release_workflow_checks_provenance_and_integrity() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let workflow = fs::read_to_string(root.join(".github/workflows/release.yml"))
        .expect("release workflow should exist");
    for required in [
        "refs/tags/$GITHUB_REF_NAME^{commit}",
        "does not match Cargo.toml version",
        "echo \"commit=$commit\"",
        "cargo build --release --bins",
        "for binary in turtly turtly-lsp turtly-dap",
        "Turtly-LSP-$VERSION-${{ matrix.name }}",
        "Turtly-DAP-$VERSION-${{ matrix.name }}",
        "linux-x86_64-lsp:Turtly-LSP-$VERSION-linux-x86_64",
        "linux-x86_64-dap:Turtly-DAP-$VERSION-linux-x86_64",
        "grep -q '^linux-x86_64-lsp.sha256=' turtly-manifest.txt",
        "grep -q '^linux-x86_64-dap.sha256=' turtly-manifest.txt",
        "turtly-$VERSION.sbom.cdx.json",
        "cosign sign-blob --yes --output-signature SHA256SUMS.sig --output-certificate SHA256SUMS.pem SHA256SUMS",
        "cosign verify-blob",
        "sha256sum -c SHA256SUMS",
        "fail_on_unmatched_files: true",
    ] {
        assert!(
            workflow.contains(required),
            "release workflow is missing: {required}"
        );
    }
    let cargo = fs::read_to_string(root.join("Cargo.toml")).expect("Cargo.toml should exist");
    for binary in ["turtly", "turtly-lsp", "turtly-dap"] {
        assert!(
            cargo.contains(&format!("name = \"{binary}\"")),
            "Cargo.toml is missing the {binary} binary"
        );
    }
}

#[test]
fn website_and_installer_sources_are_not_in_the_language_repo() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for private in ["site", "installer", "bot"] {
        assert!(
            !root.join(private).exists(),
            "{private}/ belongs to a separate project and must not be published here"
        );
    }
}

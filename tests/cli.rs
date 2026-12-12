use std::process::Command;

#[test]
fn version_shows_the_week_release_without_a_zero_patch() {
    let output = Command::new(env!("CARGO_BIN_EXE_turtly"))
        .arg("--version")
        .output()
        .expect("turtly should run");
    assert!(output.status.success());
    let package = env!("CARGO_PKG_VERSION");
    let expected = package.strip_suffix(".0").unwrap_or(package);
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        format!("turtly {expected}")
    );
}

use std::process::Command;

#[test]
fn version_shows_the_exact_week_release() {
    let output = Command::new(env!("CARGO_BIN_EXE_turtly"))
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

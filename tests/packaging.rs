use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(target_os = "linux")]
use turtly::packaging::EMBED_MAGIC;
use turtly::packaging::{
    decode_payload, encode_payload, executable_name, sha256_hex, AppInfo, Permissions,
};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_turtly")
}

fn unique(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "turtly-test-{}-{}-{}",
        std::process::id(),
        nanos,
        name
    ))
}

fn run(args: &[&str], cwd: &Path) -> std::process::Output {
    Command::new(bin())
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("turtly should start")
}

fn write_project(dir: &Path, source: &str) {
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join("main.trtl"), source).unwrap();
    fs::write(
        dir.join("turtly.toml"),
        "name = \"Packaged Test\"\nid = \"packaged-test\"\nversion = \"1.2.3\"\nentry = \"main.trtl\"\npermissions = [\"console\", \"input\"]\n",
    )
    .unwrap();
}

fn app_path(dir: &Path) -> PathBuf {
    dir.join(format!("app{}", std::env::consts::EXE_SUFFIX))
}

fn exec_app(path: &Path, stdin: Option<&str>) -> std::process::Output {
    let mut child = Command::new(path)
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("exported app should start");
    if let Some(input) = stdin {
        let _ = child.stdin.as_mut().unwrap().write_all(input.as_bytes());
    }
    child.wait_with_output().unwrap()
}

#[test]
fn new_scaffolds_a_runnable_project_and_refuses_to_overwrite() {
    let dir = unique("new");
    let output = run(&["new", dir.to_str().unwrap()], Path::new("."));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(dir.join("main.trtl").is_file());
    assert!(dir.join("turtly.toml").is_file());
    assert!(dir.join("README.md").is_file());

    let check = run(&["check", "main.trtl"], &dir);
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );

    let run_output = run(&["run", "main.trtl"], &dir);
    assert!(run_output.status.success());
    assert!(String::from_utf8_lossy(&run_output.stdout).contains("Hello from"));

    let again = run(&["new", dir.to_str().unwrap()], Path::new("."));
    assert!(!again.status.success());
    assert!(String::from_utf8_lossy(&again.stderr).contains("isn't empty"));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn new_templates_scaffold_runnable_projects_with_tests() {
    let root = unique("templates");
    fs::create_dir_all(&root).unwrap();

    let console = root.join("console-demo");
    let output = run(
        &["new", console.to_str().unwrap(), "--template", "console"],
        &root,
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(console.join("main.trtl").is_file());
    assert!(console.join("turtly.toml").is_file());
    assert!(console.join("README.md").is_file());
    let run_output = run(&["run", "main.trtl"], &console);
    assert!(run_output.status.success());
    assert!(String::from_utf8_lossy(&run_output.stdout).contains("Hello from Console Demo!"));

    let library = root.join("library-demo");
    let output = run(
        &["new", library.to_str().unwrap(), "--template", "library"],
        &root,
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    for file in [
        "lib.trtl",
        "main.trtl",
        "tests/lib_test.trtl",
        "turtly.toml",
        "README.md",
    ] {
        assert!(library.join(file).is_file(), "missing {file}");
    }
    let run_output = run(&["run", "main.trtl"], &library);
    assert!(
        run_output.status.success(),
        "{}",
        String::from_utf8_lossy(&run_output.stderr)
    );
    assert!(
        String::from_utf8_lossy(&run_output.stdout).contains("Hello from Library Demo, Turtly!")
    );
    let tests = run(&["test", "."], &library);
    assert!(
        tests.status.success(),
        "{}{}",
        String::from_utf8_lossy(&tests.stdout),
        String::from_utf8_lossy(&tests.stderr)
    );
    assert!(String::from_utf8_lossy(&tests.stdout).contains("ok test_add"));

    let app = root.join("app-demo");
    let output = run(&["new", app.to_str().unwrap(), "--template", "app"], &root);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    for file in [
        "greeting.trtl",
        "main.trtl",
        "tests/greeting_test.trtl",
        "turtly.toml",
        "README.md",
    ] {
        assert!(app.join(file).is_file(), "missing {file}");
    }
    let tests = run(&["test", "."], &app);
    assert!(
        tests.status.success(),
        "{}{}",
        String::from_utf8_lossy(&tests.stdout),
        String::from_utf8_lossy(&tests.stderr)
    );
    let mut child = Command::new(bin())
        .args(["run", "main.trtl"])
        .current_dir(&app)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("app template should run");
    child.stdin.as_mut().unwrap().write_all(b"Ada\n").unwrap();
    let run_output = child.wait_with_output().unwrap();
    assert!(
        run_output.status.success(),
        "{}",
        String::from_utf8_lossy(&run_output.stderr)
    );
    let text = String::from_utf8_lossy(&run_output.stdout);
    assert!(text.contains("Welcome to App Demo!"), "got: {text}");
    assert!(text.contains("Hello, Ada!"), "got: {text}");

    let game = root.join("game-demo");
    let output = run(
        &["new", game.to_str().unwrap(), "--template", "game"],
        &root,
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    for file in [
        "lib/compare.trtl",
        "main.trtl",
        "tests/compare_test.trtl",
        "turtly.toml",
        "README.md",
    ] {
        assert!(game.join(file).is_file(), "missing {file}");
    }
    let tests = run(&["test", "."], &game);
    assert!(
        tests.status.success(),
        "{}{}",
        String::from_utf8_lossy(&tests.stdout),
        String::from_utf8_lossy(&tests.stderr)
    );
    for test in ["ok test_low", "ok test_high", "ok test_equal"] {
        assert!(
            String::from_utf8_lossy(&tests.stdout).contains(test),
            "{}{}",
            String::from_utf8_lossy(&tests.stdout),
            String::from_utf8_lossy(&tests.stderr)
        );
    }
    let guesses: String = (1..=100).map(|value| format!("{value}\n")).collect();
    let mut child = Command::new(bin())
        .args(["run", "main.trtl"])
        .current_dir(&game)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("game template should run");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(guesses.as_bytes())
        .unwrap();
    let run_output = child.wait_with_output().unwrap();
    assert!(
        run_output.status.success(),
        "{}",
        String::from_utf8_lossy(&run_output.stderr)
    );
    assert!(String::from_utf8_lossy(&run_output.stdout).contains("You got it!"));

    fs::remove_dir_all(&root).ok();
}

#[test]
fn new_rejects_unknown_templates_and_missing_folders() {
    let root = unique("template-errors");
    fs::create_dir_all(&root).unwrap();
    let unknown = run(&["new", "bad-project", "--template", "unknown"], &root);
    assert_eq!(unknown.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&unknown.stderr).contains("I don't know the template `unknown`"),
        "got: {}",
        String::from_utf8_lossy(&unknown.stderr)
    );
    assert!(!root.join("bad-project").exists());

    let missing = run(&["new"], &root);
    assert_eq!(missing.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&missing.stderr).contains("What should the project be called?"),
        "got: {}",
        String::from_utf8_lossy(&missing.stderr)
    );

    let missing_value = run(&["new", "incomplete", "--template"], &root);
    assert_eq!(missing_value.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&missing_value.stderr).contains("needs a template name"),
        "got: {}",
        String::from_utf8_lossy(&missing_value.stderr)
    );
    assert!(!root.join("incomplete").exists());
    fs::remove_dir_all(&root).ok();
}

#[test]
#[cfg(target_os = "linux")]
fn install_registers_desktop_file_mime_and_icons() {
    let data = unique("xdg-data");
    let config = unique("xdg-config");
    let output = Command::new(bin())
        .arg("install")
        .env("XDG_DATA_HOME", &data)
        .env("XDG_CONFIG_HOME", &config)
        .output()
        .expect("turtly install should start");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let desktop = fs::read_to_string(data.join("applications/turtly.desktop")).unwrap();
    assert!(desktop.contains("MimeType=application/x-turtly;"));
    assert!(desktop.contains("Terminal=true"));
    assert!(desktop.contains("launch.sh"));
    assert!(desktop.contains("Exec="));
    assert!(data.join("mime/packages/turtly.xml").is_file());
    assert!(data.join("turtly/launch.sh").is_file());
    assert!(data.join("icons/hicolor/16x16/apps/turtly.png").is_file());
    assert!(data
        .join("icons/hicolor/16x16/mimetypes/application-x-turtly.png")
        .is_file());
    assert!(data.join("icons/hicolor/48x48/apps/turtly.png").is_file());
    assert!(data.join("icons/hicolor/256x256/apps/turtly.png").is_file());
    assert!(data
        .join("icons/hicolor/256x256/mimetypes/application-x-turtly.png")
        .is_file());

    let program = data.join("launcher-test.trtl");
    fs::write(&program, "output.nl(\"launcher ok\");\n").unwrap();
    let mut child = Command::new(data.join("turtly/launch.sh"))
        .arg(&program)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("launcher should start");
    child.stdin.as_mut().unwrap().write_all(b"\n").unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("launcher ok"));
    assert!(text.contains("Press Enter to close"));

    fs::remove_dir_all(&data).ok();
    fs::remove_dir_all(&config).ok();
}

#[test]
fn app_export_embeds_the_program_and_runs_without_the_source() {
    let dir = unique("app");
    write_project(&dir, "output.nl(\"packaged ok\");\n");
    let out = app_path(&dir);
    let export = run(
        &[
            "export",
            "main.trtl",
            "--format",
            "app",
            "--out",
            out.to_str().unwrap(),
        ],
        &dir,
    );
    assert!(
        export.status.success(),
        "{}",
        String::from_utf8_lossy(&export.stderr)
    );

    fs::rename(dir.join("main.trtl"), dir.join("main.trtl.hidden")).unwrap();
    let output = exec_app(&out, None);
    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout), "packaged ok\n");

    let info = run(&["info", out.to_str().unwrap()], &dir);
    assert!(info.status.success());
    let text = String::from_utf8_lossy(&info.stdout);
    assert!(text.contains("Packaged Test"));
    assert!(text.contains("Version: 1.2.3"));
    assert!(text.contains("console, input"));

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn no_input_permission_is_enforced_at_runtime() {
    let dir = unique("permissions");
    write_project(&dir, "output.nl(input());\n");
    let denied = dir.join("denied-app");
    let export = run(
        &[
            "export",
            "main.trtl",
            "--format",
            "app",
            "--no-input",
            "--out",
            denied.to_str().unwrap(),
        ],
        &dir,
    );
    assert!(export.status.success());
    let output = exec_app(&denied, Some("hello\n"));
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("wasn't given permission to read input"),
        "{stderr}"
    );

    let allowed = dir.join("allowed-app");
    let export = run(
        &[
            "export",
            "main.trtl",
            "--format",
            "app",
            "--out",
            allowed.to_str().unwrap(),
        ],
        &dir,
    );
    assert!(export.status.success());
    let output = exec_app(&allowed, Some("hello\n"));
    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout), "hello\n");
    fs::remove_dir_all(&dir).ok();
}

#[cfg(target_os = "linux")]
#[test]
fn deb_contains_app_desktop_entry_mime_association_and_icons() {
    let dir = unique("deb");
    write_project(&dir, "output.nl(\"deb ok\");\n");
    let out = dir.join("packaged.deb");
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let export = run(
        &[
            "export",
            "main.trtl",
            "--format",
            "deb",
            "--out",
            out.to_str().unwrap(),
            "--icon",
            manifest_dir.join("logo.png").to_str().unwrap(),
            "--file-icon",
            manifest_dir.join("assets/file-icon.png").to_str().unwrap(),
        ],
        &dir,
    );
    assert!(
        export.status.success(),
        "{}",
        String::from_utf8_lossy(&export.stderr)
    );
    let bytes = fs::read(&out).unwrap();
    let members = parse_ar(&bytes);
    let names: Vec<&str> = members.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["debian-binary", "control.tar", "data.tar"]);

    let control_tar = &members[1].1;
    let data_tar = &members[2].1;
    let control = parse_tar(control_tar);
    let control_text = entry(&control, "./control");
    assert!(control_text.contains("Package: packaged-test"));
    assert!(control_text.contains("Version: 1.2.3"));
    assert!(control_text.contains("Architecture:"));
    assert!(entry(&control, "./postinst").contains("update-mime-database"));

    let data = parse_tar(data_tar);
    let binary = entry_bytes(&data, "./usr/bin/packaged-test");
    assert!(binary.ends_with(EMBED_MAGIC.as_slice()));
    let desktop = entry(&data, "./usr/share/applications/packaged-test.desktop");
    assert!(desktop.contains("MimeType=application/x-turtly;"));
    assert!(desktop.contains("Exec=packaged-test %f"));
    let mime = entry(&data, "./usr/share/mime/packages/packaged-test.xml");
    assert!(mime.contains("*.trtl"));
    assert!(!entry_bytes(
        &data,
        "./usr/share/icons/hicolor/256x256/apps/packaged-test.png"
    )
    .is_empty());
    assert!(!entry_bytes(
        &data,
        "./usr/share/icons/hicolor/256x256/mimetypes/application-x-turtly.png"
    )
    .is_empty());
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn zip_contains_the_app_and_per_os_install_helpers() {
    let dir = unique("zip");
    write_project(&dir, "output.nl(\"zip ok\");\n");
    let out = dir.join("packaged.zip");
    let export = run(
        &[
            "export",
            "main.trtl",
            "--format",
            "zip",
            "--out",
            out.to_str().unwrap(),
        ],
        &dir,
    );
    assert!(
        export.status.success(),
        "{}",
        String::from_utf8_lossy(&export.stderr)
    );
    let bytes = fs::read(&out).unwrap();
    let entries = parse_zip(&bytes);
    let names: Vec<&str> = entries.iter().map(|(name, _)| name.as_str()).collect();
    let exe_name = executable_name("packaged-test");
    assert!(names.contains(&exe_name.as_str()));
    assert!(names.contains(&"README.txt"));
    assert!(names.contains(&"install-linux.sh"));
    assert!(names.contains(&"install-windows.bat"));
    assert!(names.contains(&"turtly-file.reg"));
    assert!(names.contains(&"packaged-test.desktop"));
    assert!(names.contains(&"packaged-test.xml"));
    let linux = entry(&entries, "install-linux.sh");
    assert!(linux.contains("update-mime-database"));
    let reg = entry(&entries, "turtly-file.reg");
    assert!(reg.contains("HKEY_CURRENT_USER"));
    assert!(reg.contains(".trtl"));

    let app_bytes = entry_bytes(&entries, &exe_name);
    let app = dir.join(format!("from-zip{}", std::env::consts::EXE_SUFFIX));
    fs::write(&app, app_bytes).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&app, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let output = exec_app(&app, None);
    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout), "zip ok\n");
    fs::remove_dir_all(&dir).ok();
}

#[cfg(target_os = "linux")]
#[test]
fn tar_gz_contains_the_app_associations_and_install_helper() {
    let dir = unique("targz");
    write_project(&dir, "output.nl(\"tar ok\");\n");
    let out = dir.join("packaged.tar.gz");
    let export = run(
        &[
            "export",
            "main.trtl",
            "--format",
            "tar.gz",
            "--out",
            out.to_str().unwrap(),
        ],
        &dir,
    );
    assert!(
        export.status.success(),
        "{}",
        String::from_utf8_lossy(&export.stderr)
    );
    let bytes = fs::read(&out).unwrap();
    assert_eq!(&bytes[..2], &[0x1f, 0x8b]);
    let tar = gunzip(&bytes);
    let entries = parse_tar(&tar);
    let names: Vec<&str> = entries.iter().map(|(name, _)| name.as_str()).collect();
    let exe = executable_name("packaged-test");
    assert!(names.contains(&exe.as_str()));
    assert!(names.contains(&"packaged-test.desktop"));
    assert!(names.contains(&"packaged-test.xml"));
    assert!(names.contains(&"README.txt"));
    assert!(names.contains(&"install-linux.sh"));
    assert!(names.contains(&"packaged-test.png"));
    assert!(names.contains(&"application-x-turtly.png"));
    assert!(names.contains(&"file-icon.ico"));
    assert!(entry_bytes(&entries, &exe).ends_with(EMBED_MAGIC.as_slice()));
    let desktop = entry(&entries, "packaged-test.desktop");
    assert!(desktop.contains("MimeType=application/x-turtly;"));
    assert!(desktop.contains("Exec=packaged-test %f"));
    let mime = entry(&entries, "packaged-test.xml");
    assert!(mime.contains("*.trtl"));
    assert!(mime.contains("application-x-turtly"));
    fs::remove_dir_all(&dir).ok();
}

#[cfg(target_os = "linux")]
#[test]
fn appimage_extracts_runs_and_carries_desktop_metadata() {
    if Command::new("mksquashfs").arg("-version").output().is_err() {
        eprintln!("skipping AppImage test because mksquashfs is unavailable");
        return;
    }
    let dir = unique("appimage");
    write_project(&dir, "output.nl(\"appimage ok\");\n");
    let out = dir.join("packaged.AppImage");
    let export = run(
        &[
            "export",
            "main.trtl",
            "--format",
            "appimage",
            "--out",
            out.to_str().unwrap(),
        ],
        &dir,
    );
    assert!(
        export.status.success(),
        "{}",
        String::from_utf8_lossy(&export.stderr)
    );
    let bytes = fs::read(&out).unwrap();
    assert_eq!(&bytes[..4], b"\x7fELF");
    let extract = Command::new(&out)
        .arg("--appimage-extract")
        .current_dir(&dir)
        .output()
        .expect("AppImage should start");
    assert!(
        extract.status.success(),
        "{}",
        String::from_utf8_lossy(&extract.stderr)
    );
    let root = dir.join("squashfs-root");
    assert!(root.join("AppRun").is_file());
    assert!(root.join("packaged-test.desktop").is_file());
    assert!(root.join("usr/bin/packaged-test").is_file());
    assert!(root
        .join("usr/share/mime/packages/packaged-test.xml")
        .is_file());
    assert!(root
        .join("usr/share/icons/hicolor/256x256/mimetypes/application-x-turtly.png")
        .is_file());
    let launched = Command::new(&out)
        .arg("--appimage-extract-and-run")
        .current_dir(&dir)
        .output()
        .expect("AppImage should start");
    assert!(
        launched.status.success(),
        "{}",
        String::from_utf8_lossy(&launched.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&launched.stdout), "appimage ok\n");
    fs::remove_dir_all(&dir).ok();
}

#[cfg(not(target_os = "macos"))]
#[test]
fn signing_is_rejected_off_macos() {
    let dir = unique("sign");
    write_project(&dir, "output.nl(\"sign ok\");\n");
    let export = run(
        &[
            "export",
            "main.trtl",
            "--format",
            "app",
            "--sign",
            "-",
            "--out",
            dir.join("signed-app").to_str().unwrap(),
        ],
        &dir,
    );
    assert!(!export.status.success());
    assert!(
        String::from_utf8_lossy(&export.stderr).contains("only available when exporting on macOS")
    );
    fs::remove_dir_all(&dir).ok();
}

#[cfg(target_os = "linux")]
#[test]
fn rpm_export_uses_nfpm_and_writes_an_rpm_lead() {
    let nfpm = std::env::var("TURTLY_NFPM").unwrap_or_else(|_| "nfpm".to_string());
    if Command::new(&nfpm).arg("--version").output().is_err() {
        eprintln!("skipping RPM test because nfpm is unavailable");
        return;
    }
    let dir = unique("rpm");
    write_project(&dir, "output.nl(\"rpm ok\");\n");
    let out = dir.join("packaged.rpm");
    let export = run(
        &[
            "export",
            "main.trtl",
            "--format",
            "rpm",
            "--out",
            out.to_str().unwrap(),
        ],
        &dir,
    );
    assert!(
        export.status.success(),
        "{}",
        String::from_utf8_lossy(&export.stderr)
    );
    let bytes = fs::read(&out).unwrap();
    assert_eq!(&bytes[..4], &[0xed, 0xab, 0xee, 0xdb]);
    assert!(bytes.len() > 2048);
    fs::remove_dir_all(&dir).ok();
}

#[cfg(target_os = "linux")]
#[test]
fn aur_writes_source_and_binary_recipes_with_checksums() {
    let dir = unique("aur");
    write_project(&dir, "output.nl(\"aur ok\");\n");
    let out = dir.join("recipes");
    let export = run(
        &[
            "export",
            "main.trtl",
            "--format",
            "aur",
            "--out",
            out.to_str().unwrap(),
        ],
        &dir,
    );
    assert!(
        export.status.success(),
        "{}",
        String::from_utf8_lossy(&export.stderr)
    );
    let source = out.join("packaged-test");
    let binary = out.join("packaged-test-bin");
    let source_pkgbuild = fs::read_to_string(source.join("PKGBUILD")).unwrap();
    assert!(source_pkgbuild.contains("pkgname='packaged-test'"));
    assert!(source_pkgbuild.contains("depends=('turtly' 'glibc')"));
    assert!(source_pkgbuild.contains("packaged-test.trtl"));
    assert!(source_pkgbuild.contains("application-x-turtly.png"));
    let source_sum = sha256_hex(&fs::read(source.join("packaged-test.trtl")).unwrap());
    assert!(source_pkgbuild.contains(&source_sum));
    assert!(fs::read_to_string(source.join(".SRCINFO"))
        .unwrap()
        .contains("pkgbase = packaged-test"));
    assert!(source.join("packaged-test.install").is_file());
    assert!(source.join("packaged-test.desktop").is_file());
    assert!(source.join("packaged-test.xml").is_file());
    assert!(source.join("packaged-test.png").is_file());
    assert!(source.join("application-x-turtly.png").is_file());

    let bin_pkgbuild = fs::read_to_string(binary.join("PKGBUILD")).unwrap();
    let exe = executable_name("packaged-test");
    assert!(bin_pkgbuild.contains("pkgname='packaged-test-bin'"));
    assert!(bin_pkgbuild.contains(&format!("'{exe}'")));
    let bin_sum = sha256_hex(&fs::read(binary.join(&exe)).unwrap());
    assert!(bin_pkgbuild.contains(&bin_sum));
    assert!(fs::read_to_string(binary.join(".SRCINFO"))
        .unwrap()
        .contains("pkgbase = packaged-test-bin"));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn sha256_matches_a_known_vector() {
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn payload_and_permissions_round_trip() {
    let info = AppInfo {
        name: "Round Trip".to_string(),
        id: "round-trip".to_string(),
        version: "9.9.9".to_string(),
        entry: "main.trtl".to_string(),
        permissions: Permissions {
            console: true,
            input: false,
            filesystem: true,
        },
    };
    let bytes = encode_payload(&info, "output.nl(\"round\");\n");
    let decoded = decode_payload(&bytes).unwrap();
    assert_eq!(decoded.info.name, info.name);
    assert_eq!(decoded.info.id, info.id);
    assert_eq!(decoded.info.version, info.version);
    assert!(!decoded.info.permissions.input);
    assert!(decoded.info.permissions.console);
    assert!(decoded.info.permissions.filesystem);
    assert_eq!(decoded.source, "output.nl(\"round\");\n");
    assert!(decode_payload(&bytes[..4]).is_err());
}

#[cfg(target_os = "linux")]
fn cstr(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).to_string()
}

#[cfg(target_os = "linux")]
fn octal(bytes: &[u8]) -> usize {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_matches(|c: char| c == '\0' || c == ' ');
    usize::from_str_radix(text, 8).unwrap_or(0)
}

#[cfg(target_os = "linux")]
fn parse_ar(data: &[u8]) -> Vec<(String, Vec<u8>)> {
    assert_eq!(&data[..8], b"!<arch>\n");
    let mut out = Vec::new();
    let mut pos = 8usize;
    while pos + 60 <= data.len() {
        let header = &data[pos..pos + 60];
        let name = cstr(&header[0..16]).trim().to_string();
        let size: usize = String::from_utf8_lossy(&header[48..58])
            .trim()
            .parse()
            .unwrap();
        let start = pos + 60;
        out.push((name, data[start..start + size].to_vec()));
        pos = start + size + (size % 2);
    }
    out
}

#[cfg(target_os = "linux")]
fn parse_tar(data: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos + 512 <= data.len() {
        let header = &data[pos..pos + 512];
        let name = cstr(&header[0..100]);
        if name.is_empty() {
            break;
        }
        let size = octal(&header[124..136]);
        let start = pos + 512;
        let data_end = start + size;
        if data_end > data.len() {
            break;
        }
        out.push((name, data[start..data_end].to_vec()));
        pos = data_end + (512 - size % 512) % 512;
    }
    out
}

fn entry<'a>(entries: &'a [(String, Vec<u8>)], name: &str) -> &'a str {
    std::str::from_utf8(entry_bytes(entries, name)).unwrap()
}

fn entry_bytes<'a>(entries: &'a [(String, Vec<u8>)], name: &str) -> &'a [u8] {
    entries
        .iter()
        .find(|(entry_name, _)| entry_name == name)
        .map(|(_, bytes)| bytes.as_slice())
        .unwrap_or_else(|| panic!("archive should contain `{name}`"))
}

#[cfg(target_os = "linux")]
fn gunzip(data: &[u8]) -> Vec<u8> {
    assert_eq!(&data[..2], &[0x1f, 0x8b]);
    assert_eq!(data[2], 8);
    let flags = data[3];
    let mut pos = 10usize;
    if flags & 4 != 0 {
        let extra = u16::from_le_bytes(data[pos..pos + 2].try_into().unwrap()) as usize;
        pos += 2 + extra;
    }
    if flags & 8 != 0 {
        while data[pos] != 0 {
            pos += 1;
        }
        pos += 1;
    }
    if flags & 16 != 0 {
        while data[pos] != 0 {
            pos += 1;
        }
        pos += 1;
    }
    if flags & 2 != 0 {
        pos += 2;
    }
    let mut out = Vec::new();
    loop {
        let header = data[pos];
        pos += 1;
        assert_eq!(header & 6, 0, "test helper only reads stored blocks");
        let last = header & 1 != 0;
        let len = u16::from_le_bytes(data[pos..pos + 2].try_into().unwrap()) as usize;
        let complement = u16::from_le_bytes(data[pos + 2..pos + 4].try_into().unwrap());
        assert_eq!(complement, !(len as u16));
        pos += 4;
        out.extend_from_slice(&data[pos..pos + len]);
        pos += len;
        if last {
            break;
        }
    }
    out
}

fn parse_zip(data: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos + 30 <= data.len() {
        let sig = u32::from_le_bytes(data[pos..pos + 4].try_into().unwrap());
        if sig != 0x0403_4b50 {
            break;
        }
        let size = u32::from_le_bytes(data[pos + 18..pos + 22].try_into().unwrap()) as usize;
        let name_len = u16::from_le_bytes(data[pos + 26..pos + 28].try_into().unwrap()) as usize;
        let extra_len = u16::from_le_bytes(data[pos + 28..pos + 30].try_into().unwrap()) as usize;
        let name_start = pos + 30;
        let name = String::from_utf8(data[name_start..name_start + name_len].to_vec()).unwrap();
        let data_start = name_start + name_len + extra_len;
        out.push((name, data[data_start..data_start + size].to_vec()));
        pos = data_start + size;
    }
    out
}

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::compiler::{compile, compile_file};
use crate::host::StdioHost;
use crate::packaging::{
    self, app_binary, app_info, build_appimage, build_aur, build_deb, build_rpm, build_tar_gz,
    build_zip, default_output, encode_payload, export_app_signed, read_embedded_app, readme,
    Manifest, PermissionHost, BUNDLED_APP_ICON, BUNDLED_APP_ICONS, BUNDLED_FILE_ICON,
};
use crate::vm::{RunConfig, Vm};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn version_text() -> String {
    VERSION.to_string()
}

pub fn entry() -> i32 {
    let args: Vec<String> = env::args().skip(1).collect();
    match dispatch(&args) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("{message}");
            2
        }
    }
}

fn dispatch(args: &[String]) -> Result<i32, String> {
    if args.is_empty() {
        return match run_embedded() {
            Ok(Some(code)) => Ok(code),
            Ok(None) => {
                print_help();
                Ok(0)
            }
            Err(message) => {
                eprintln!("{message}");
                Ok(1)
            }
        };
    }
    match args[0].as_str() {
        "--help" | "-h" | "help" => {
            print_help();
            Ok(0)
        }
        "--version" | "-V" | "version" => {
            println!("turtly {}", version_text());
            Ok(0)
        }
        "run" => run_command(&args[1..]),
        "check" => check_command(&args[1..]),
        "test" => crate::test_runner::test_command(&args[1..]),
        "lint" => crate::lint::lint_command(&args[1..]),
        "lsp" => crate::lsp::lsp_command(&args[1..]),
        "dap" => crate::dap::dap_command(&args[1..]),
        "new" => new_command(&args[1..]),
        "completions" => crate::completions::completions_command(&args[1..]),
        "man" => crate::completions::man_command(&args[1..]),
        "repl" => crate::repl::repl(),
        "install" => install_command(&args[1..]),
        "--update" | "update" => crate::update::run_update(),
        "export" => export_command(&args[1..]),
        "info" => info_command(&args[1..]),
        other if other.ends_with(".trtl") => run_command(args),
        other => Err(format!(
            "Oops! I don't know the command `{other}`.\nRun `turtly --help` to see the commands."
        )),
    }
}

fn run_embedded() -> Result<Option<i32>, String> {
    let exe = env::current_exe().map_err(|e| format!("Oops! I couldn't find myself: {e}"))?;
    let Some(app) = read_embedded_app(&exe)? else {
        return Ok(None);
    };
    let program = match compile(&app.source) {
        Ok(program) => program,
        Err(error) => {
            eprint!("{error}");
            return Ok(Some(1));
        }
    };
    let show_suppressed = env::var("TURTLY_SHOW_SUPPRESSED").as_deref() == Ok("1");
    let mut host = StdioHost::new();
    let mut restricted = PermissionHost::new(&mut host, app.info.permissions);
    let mut vm = Vm::new(program, &mut restricted, RunConfig { show_suppressed });
    match vm.run() {
        Ok(()) => Ok(Some(0)),
        Err(error) => {
            eprint!("{error}");
            Ok(Some(1))
        }
    }
}

fn run_command(args: &[String]) -> Result<i32, String> {
    let mut show_suppressed = env::var("TURTLY_SHOW_SUPPRESSED").as_deref() == Ok("1");
    let mut file: Option<&str> = None;
    for arg in args {
        match arg.as_str() {
            "--show-suppressed" => show_suppressed = true,
            value if value.starts_with('-') => {
                return Err(format!(
                    "Oops! I don't know the run option `{value}`.\nUse `turtly run file.trtl --show-suppressed`."
                ))
            }
            value => {
                if file.is_some() {
                    return Err(
                        "Oops! `turtly run` takes one .trtl file at a time.".to_string()
                    );
                }
                file = Some(value);
            }
        }
    }
    let Some(file) = file else {
        return Err("Oops! Which file should I run?\nTry `turtly run hello.trtl`.".to_string());
    };
    let path = Path::new(file);
    let _source = read_source(path)?;
    let program = match compile_file(path) {
        Ok(program) => program,
        Err(error) => {
            eprint!("{error}");
            return Ok(1);
        }
    };
    let mut host = StdioHost::new();
    let mut vm = Vm::new(program, &mut host, RunConfig { show_suppressed });
    match vm.run() {
        Ok(()) => Ok(0),
        Err(error) => {
            eprint!("{error}");
            Ok(1)
        }
    }
}

fn check_command(args: &[String]) -> Result<i32, String> {
    let mut file: Option<&str> = None;
    let mut json = false;
    for arg in args {
        match arg.as_str() {
            "--json" => json = true,
            _ if arg.starts_with('-') => {
                return Err(format!(
                    "Oops! I don't know the check option `{arg}`.\nUse `turtly check file.trtl [--json]`."
                ))
            }
            _ => {
                if file.is_some() {
                    return Err("Oops! `turtly check` takes one .trtl file.".to_string());
                }
                file = Some(arg);
            }
        }
    }
    let Some(file) = file else {
        return Err("Oops! Which file should I check?\nTry `turtly check hello.trtl`.".to_string());
    };
    let source = read_source(Path::new(file))?;
    let _ = source;
    match compile_file(Path::new(file)) {
        Ok(program) => {
            if json {
                println!(
                    "{{\"ok\":true,\"file\":\"{}\",\"instructions\":{},\"errors\":[]}}",
                    escape_json(file),
                    program.instruction_count()
                );
            } else {
                println!(
                    "Turtly checked `{file}` successfully ({} instructions).",
                    program.instruction_count()
                );
            }
            Ok(0)
        }
        Err(error) => {
            if json {
                let mut errors = String::new();
                errors.push_str("{\"ok\":false,\"file\":\"");
                errors.push_str(&escape_json(file));
                errors.push_str("\",\"instructions\":0,\"errors\":[");
                errors.push_str(&json_error(&error));
                errors.push(']');
                errors.push('}');
                println!("{errors}");
            } else {
                eprint!("{error}");
            }
            Ok(1)
        }
    }
}

fn json_error(error: &crate::error::Error) -> String {
    let mut out = String::new();
    out.push('{');
    out.push_str(&format!("\"line\":{},", error.line));
    match error.column {
        Some(column) => out.push_str(&format!("\"column\":{column},")),
        None => out.push_str("\"column\":null,"),
    }
    out.push_str("\"message\":\"");
    out.push_str(&escape_json(&error.message));
    out.push_str("\",\"source\":");
    match &error.source_line {
        Some(source) => {
            out.push('"');
            out.push_str(&escape_json(source));
            out.push('"');
        }
        None => out.push_str("null"),
    }
    out.push('}');
    out
}

fn escape_json(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out
}

fn new_command(args: &[String]) -> Result<i32, String> {
    let mut name: Option<&str> = None;
    let mut template = packaging::ProjectTemplate::Console;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--template" => {
                index += 1;
                let Some(value) = args.get(index) else {
                    return Err(
                        "Oops! `--template` needs a template name: console, library, app, or game."
                            .to_string(),
                    );
                };
                template = packaging::ProjectTemplate::parse(value).ok_or_else(|| {
                    format!(
                        "Oops! I don't know the template `{value}`.\nUse console, library, app, or game."
                    )
                })?;
            }
            arg if arg.starts_with('-') => {
                return Err(format!("Oops! I don't know the new option `{arg}`."));
            }
            arg => {
                if name.is_some() {
                    return Err("Oops! `turtly new` makes one project at a time.".to_string());
                }
                name = Some(arg);
            }
        }
        index += 1;
    }
    let Some(name) = name else {
        return Err(
            "Oops! What should the project be called?\nTry `turtly new my_app` or `turtly new my_game --template game`."
                .to_string(),
        );
    };
    let dir = PathBuf::from(name);
    let folder = dir
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or(name);
    let display = packaging::pretty_name(folder);
    let files = packaging::create_project_with_template(&dir, &display, template)?;
    println!(
        "Created `{}` ({} template):",
        dir.display(),
        template.name()
    );
    for file in files {
        println!("  {}", file.display());
    }
    println!("\nNext:");
    println!("  cd {}", dir.display());
    println!("  turtly run main.trtl");
    if template != packaging::ProjectTemplate::Console {
        println!("  turtly test .");
    }
    Ok(0)
}

fn install_command(args: &[String]) -> Result<i32, String> {
    if let Some(arg) = args.first() {
        return Err(format!(
            "Oops! I don't know the install option `{arg}`.\nRun `turtly install` without arguments."
        ));
    }
    let exe = env::current_exe().map_err(|e| format!("Oops! I couldn't find myself: {e}"))?;
    let exe = fs::canonicalize(&exe).unwrap_or(exe);
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "Oops! I couldn't find your home folder.".to_string())?;
    let data = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(".local/share"));
    let applications = data.join("applications");
    let mime_packages = data.join("mime/packages");
    let icon_root = data.join("icons/hicolor");
    let launcher_dir = data.join("turtly");
    for folder in [&applications, &mime_packages, &launcher_dir] {
        fs::create_dir_all(folder)
            .map_err(|e| format!("Oops! I couldn't create `{}`: {e}", folder.display()))?;
    }
    let launcher_path = launcher_dir.join("launch.sh");
    let launcher = format!(
        "#!/bin/sh\n\
         {} run \"$1\"\n\
         status=$?\n\
         printf '\\n'\n\
         if [ \"$status\" -eq 0 ]; then\n\
         \x20   printf 'Press Enter to close.'\n\
         else\n\
         \x20   printf 'Turtly stopped with exit code %s. Press Enter to close.\\n' \"$status\"\n\
         fi\n\
         read _ || true\n\
         exit \"$status\"\n",
        shell_quote(&exe.to_string_lossy())
    );
    fs::write(&launcher_path, launcher)
        .map_err(|e| format!("Oops! I couldn't write `{}`: {e}", launcher_path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = fs::metadata(&launcher_path)
            .map_err(|e| format!("Oops! I couldn't read `{}`: {e}", launcher_path.display()))?
            .permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&launcher_path, permissions).map_err(|e| {
            format!(
                "Oops! I couldn't make `{}` executable: {e}",
                launcher_path.display()
            )
        })?;
    }
    let exec_path = launcher_path
        .to_string_lossy()
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('%', "%%");
    let exec = format!("\"{exec_path}\" %f");
    let desktop_path = applications.join("turtly.desktop");
    let mime_path = mime_packages.join("turtly.xml");
    fs::write(&desktop_path, packaging::runtime_desktop_entry(&exec))
        .map_err(|e| format!("Oops! I couldn't write `{}`: {e}", desktop_path.display()))?;
    fs::write(&mime_path, packaging::mime_xml())
        .map_err(|e| format!("Oops! I couldn't write `{}`: {e}", mime_path.display()))?;
    for (size, icon) in BUNDLED_APP_ICONS {
        let apps = icon_root.join(size).join("apps");
        let mimetypes = icon_root.join(size).join("mimetypes");
        fs::create_dir_all(&apps)
            .map_err(|e| format!("Oops! I couldn't create `{}`: {e}", apps.display()))?;
        fs::create_dir_all(&mimetypes)
            .map_err(|e| format!("Oops! I couldn't create `{}`: {e}", mimetypes.display()))?;
        fs::write(apps.join("turtly.png"), icon)
            .map_err(|e| format!("Oops! I couldn't install the app icon: {e}"))?;
        fs::write(mimetypes.join("application-x-turtly.png"), icon)
            .map_err(|e| format!("Oops! I couldn't install the file icon: {e}"))?;
    }

    let mime_dir = data.join("mime");
    let mime_updated = Command::new("update-mime-database")
        .arg(&mime_dir)
        .status()
        .map(|status| status.success())
        .unwrap_or(false);
    let desktop_updated = Command::new("update-desktop-database")
        .arg(&applications)
        .status()
        .map(|status| status.success())
        .unwrap_or(false);
    let icons_updated = Command::new("gtk-update-icon-cache")
        .args(["-f", "-t"])
        .arg(&icon_root)
        .status()
        .map(|status| status.success())
        .unwrap_or(false);
    let default_set = Command::new("xdg-mime")
        .args(["default", "turtly.desktop", "application/x-turtly"])
        .status()
        .map(|status| status.success())
        .unwrap_or(false);

    println!("Installed Turtly desktop integration.");
    println!("  {}", desktop_path.display());
    println!("  {}", mime_path.display());
    println!("  {}", launcher_path.display());
    println!("  {}", icon_root.join("256x256/apps/turtly.png").display());
    println!(
        "  {}",
        icon_root
            .join("256x256/mimetypes/application-x-turtly.png")
            .display()
    );
    if !mime_updated || !desktop_updated || !icons_updated || !default_set {
        println!(
            "Run `turtly install` again after installing update-mime-database, update-desktop-database, gtk-update-icon-cache, and xdg-mime, or log out and back in to refresh associations."
        );
    } else {
        println!("Double-clicking a .trtl file now opens it with Turtly.");
    }
    Ok(0)
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn export_command(args: &[String]) -> Result<i32, String> {
    let mut file: Option<String> = None;
    let mut format = "app".to_string();
    let mut out: Option<PathBuf> = None;
    let mut name: Option<String> = None;
    let mut version: Option<String> = None;
    let mut icon: Option<PathBuf> = None;
    let mut file_icon: Option<PathBuf> = None;
    let mut sign: Option<String> = None;
    let mut no_input = false;

    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        let mut take_value = |what: &str| -> Result<String, String> {
            index += 1;
            args.get(index)
                .cloned()
                .ok_or_else(|| format!("Oops! `{what}` needs a value."))
        };
        match arg.as_str() {
            "--format" => format = take_value("--format")?,
            "--out" => out = Some(PathBuf::from(take_value("--out")?)),
            "--name" => name = Some(take_value("--name")?),
            "--version" => version = Some(take_value("--version")?),
            "--icon" => icon = Some(PathBuf::from(take_value("--icon")?)),
            "--file-icon" => file_icon = Some(PathBuf::from(take_value("--file-icon")?)),
            "--sign" => sign = Some(take_value("--sign")?),
            "--no-input" => no_input = true,
            value if value.starts_with('-') => {
                return Err(format!("Oops! I don't know the export option `{value}`."))
            }
            value => {
                if file.is_some() {
                    return Err("Oops! `turtly export` takes one .trtl file.".to_string());
                }
                file = Some(value.to_string());
            }
        }
        index += 1;
    }

    let Some(file) = file else {
        return Err(
            "Oops! Which file should I export?\nTry `turtly export main.trtl --format app`."
                .to_string(),
        );
    };
    let path = PathBuf::from(&file);
    let source = read_source(&path)?;
    let _ = source;
    if let Err(error) = compile_file(&path) {
        eprint!("{error}");
        return Ok(1);
    }
    let manifest = Manifest::near(&path)?;
    let info = app_info(
        &path,
        &manifest,
        name.as_deref(),
        version.as_deref(),
        no_input,
    )?;
    let format = match format.to_ascii_lowercase().as_str() {
        "app" | "exe" => "app".to_string(),
        "zip" => "zip".to_string(),
        "tar.gz" | "targz" | "tar" => "tar.gz".to_string(),
        "appimage" | "app-image" => "appimage".to_string(),
        "deb" | "linux" => "deb".to_string(),
        "rpm" | "fedora" => "rpm".to_string(),
        "aur" | "arch" => "aur".to_string(),
        other => {
            return Err(format!(
                "Oops! I don't know the export format `{other}`.\nUse `app`, `zip`, `tar.gz`, `appimage`, `deb`, `rpm` or `aur`."
            ))
        }
    };
    if sign.is_some() && format != "app" {
        return Err(
            "Oops! `--sign` only applies to `--format app`. Export the app first or use it without signing."
                .to_string(),
        );
    }
    let out = out.unwrap_or_else(|| default_output(&info, &format));
    let runtime =
        env::current_exe().map_err(|e| format!("Oops! I couldn't find the runtime: {e}"))?;
    let icon_bytes = load_icon(icon.as_deref(), BUNDLED_APP_ICON)?;
    let file_icon_bytes = load_icon(file_icon.as_deref(), BUNDLED_FILE_ICON)?;
    let payload = encode_payload(&info, &source);

    match format.as_str() {
        "app" => export_app_signed(&runtime, &out, &payload, sign.as_deref())?,
        "zip" => {
            let binary = app_binary(&runtime, &payload)?;
            let archive = build_zip(&info, &binary, Some(&icon_bytes), Some(&file_icon_bytes));
            write_output(&out, &archive)?;
        }
        "tar.gz" => {
            let binary = app_binary(&runtime, &payload)?;
            let archive = build_tar_gz(&info, &binary, Some(&icon_bytes), Some(&file_icon_bytes));
            write_output(&out, &archive)?;
        }
        "appimage" => {
            let binary = app_binary(&runtime, &payload)?;
            build_appimage(
                &info,
                &binary,
                Some(&icon_bytes),
                Some(&file_icon_bytes),
                &out,
            )?;
        }
        "deb" => {
            let binary = app_binary(&runtime, &payload)?;
            let control = readme(&info, "a Debian package");
            let archive = build_deb(
                &info,
                &binary,
                Some(&icon_bytes),
                Some(&file_icon_bytes),
                &control,
            );
            write_output(&out, &archive)?;
        }
        "rpm" => {
            let binary = app_binary(&runtime, &payload)?;
            let control = readme(&info, "an RPM package");
            build_rpm(
                &info,
                &binary,
                Some(&icon_bytes),
                Some(&file_icon_bytes),
                &control,
                &out,
            )?;
        }
        "aur" => {
            let binary = app_binary(&runtime, &payload)?;
            let dirs = build_aur(
                &info,
                &binary,
                &source,
                Some(&icon_bytes),
                Some(&file_icon_bytes),
                &out,
            )?;
            println!("Exported `{}` as AUR recipes.", info.name);
            for dir in dirs {
                println!("  {}", dir.display());
            }
            println!("Upload each folder as its own AUR package after filling in the release URL and checksums.");
            return Ok(0);
        }
        _ => return Err(format!("Oops! I don't know the export format `{format}`.")),
    }

    println!("Exported `{}` as {}.", info.name, format_name(&format));
    println!("  {}", out.display());
    if format == "app" {
        println!("Run it with `./{}` (or double-click it).", out.display());
    }
    Ok(0)
}

fn format_name(format: &str) -> &'static str {
    match format {
        "zip" => "a portable ZIP",
        "tar.gz" => "a portable Linux archive",
        "appimage" => "an AppImage",
        "deb" => "a Debian installer",
        "rpm" => "an RPM package",
        "aur" => "AUR recipes",
        _ => "a standalone app",
    }
}

fn load_icon(explicit: Option<&Path>, default: &[u8]) -> Result<Vec<u8>, String> {
    match explicit {
        Some(path) => fs::read(path)
            .map_err(|e| format!("Oops! I couldn't read icon `{}`: {e}", path.display())),
        None => Ok(default.to_vec()),
    }
}

fn write_output(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Oops! I couldn't create `{}`: {e}", parent.display()))?;
        }
    }
    fs::write(path, bytes).map_err(|e| format!("Oops! I couldn't write `{}`: {e}", path.display()))
}

fn info_command(args: &[String]) -> Result<i32, String> {
    if args.len() != 1 {
        return Err("Oops! `turtly info` takes one app or .trtl file.".to_string());
    }
    let path = PathBuf::from(&args[0]);
    match read_embedded_app(&path) {
        Ok(Some(app)) => {
            println!("Turtly app: {} ({})", app.info.name, app.info.id);
            println!("Version: {}", app.info.version);
            println!("Entry: {}", app.info.entry);
            println!("Permissions: {}", app.info.permissions.names().join(", "));
            println!("Source: {} bytes", app.source.len());
            Ok(0)
        }
        Ok(None) if path.extension().and_then(|e| e.to_str()) == Some("trtl") => {
            let source = read_source(&path)?;
            let _ = source;
            match compile_file(&path) {
                Ok(program) => {
                    println!("Turtly source: {}", path.display());
                    println!("Instructions: {}", program.instruction_count());
                    println!("Functions: {}", program.functions.len());
                    println!("Globals: {}", program.global_count);
                    Ok(0)
                }
                Err(error) => {
                    eprint!("{error}");
                    Ok(1)
                }
            }
        }
        Ok(None) => Err(format!(
            "Oops! `{}` doesn't contain an embedded Turtly app.",
            path.display()
        )),
        Err(message) => Err(format!("Oops! {message}")),
    }
}

fn read_source(path: &Path) -> Result<String, String> {
    if path.extension().and_then(|e| e.to_str()) != Some("trtl") {
        return Err(format!(
            "Oops! Turtly programs must end in `.trtl`, but `{}` does not.",
            path.display()
        ));
    }
    let bytes =
        fs::read(path).map_err(|e| format!("Oops! I couldn't open `{}`: {e}", path.display()))?;
    String::from_utf8(bytes)
        .map_err(|_| format!("Oops! `{}` isn't valid UTF-8 text.", path.display()))
}

fn print_help() {
    println!(
        "Turtly {} — friendly programs for desktop apps and 2D games\n\
         \n\
         Usage:\n\
           turtly run <file.trtl> [--show-suppressed]\n\
           turtly check <file.trtl> [--json]\n\
           turtly test [--filter <text>] <file.trtl|folder>...\n\
           turtly lint [--json] [--fix] <file.trtl|folder>...\n\
           turtly lsp\n\
           turtly dap [--stdio]\n\
           turtly repl\n\
           turtly new <folder> [--template console|library|app|game]\n\
           turtly completions <bash|zsh|fish|powershell>\n\
           turtly man\n\
           turtly install\n\
           turtly export <file.trtl> [--format app|zip|tar.gz|appimage|deb|rpm|aur] [--out path]\n\
           turtly info <file>\n\
           turtly --update\n\
           turtly <file.trtl>\n\
           turtly --version\n\
         \n\
         `turtly export` copies the runtime and embeds the program, so an\n\
         exported app runs on its own. Use --no-input to remove the input\n\
         permission. RPM export needs nfpm; AppImage export needs mksquashfs.\n\
         `turtly test` runs top-level functions named `test_...`; use\n\
         `--filter <text>` to pick tests by name.\n\
         `turtly lint` checks style and unused code; `--fix` applies safe fixes.\n\
         macOS app exports are ad-hoc signed by default; use --sign identity\n\
         to choose a Developer ID. Set TURTLY_SHOW_SUPPRESSED=1 to see caught errors.",
        version_text()
    );
}

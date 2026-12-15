# Turtly documentation

This guide covers the command line, project files, desktop integration, the
Rust API, packaging, testing, and the repository layout. To install Turtly,
follow the Install section of [readme.md](readme.md#install). The language
itself is specified in [docs/spec.md](docs/spec.md), and the tutorial starts in
[tutorial.md](tutorial.md).

## Command line

```text
turtly run <file.trtl> [--show-suppressed]
turtly check <file.trtl>
turtly new <folder>
turtly install
turtly export <file.trtl> [--format <format>] [--out <path>]
              [--name <name>] [--version <version>]
              [--icon <png>] [--file-icon <png>]
              [--sign <identity>] [--no-input]
turtly info <file>
turtly --update
turtly --help
turtly --version
```

Running `turtly <file.trtl>` without a command is the same as `turtly run
<file.trtl>`. When the binary contains an embedded app and is started without
arguments, it runs that app. Running the binary with arguments still uses the
normal command line.

`--show-suppressed` prints errors caught by `suppress` blocks to stderr. The
environment variable `TURTLY_SHOW_SUPPRESSED=1` has the same effect.

Exit codes are `0` for success, `1` for a Turtly compile or runtime error, and
`2` for a command-line usage error.

`turtly --update` reads `turtly-manifest.txt` from the latest GitHub release.
The manifest records the newest Turtly version, the editor extension version,
each platform's asset filename, and the SHA-256 checksum of every download.
Turtly compares the manifest version with the running executable, downloads the
asset for the current platform, verifies its checksum, and replaces only the
installed executable. An up-to-date install, a missing asset, a download error,
or a checksum mismatch leaves the installed executable untouched. The `update`
spelling is an alias for `--update`.

## Project files

`turtly new my_app` creates:

```text
my_app/
  main.trtl
  turtly.toml
  README.md
```

`main.trtl` is the entry program. `turtly.toml` is optional for export:

```toml
name = "My App"
id = "my-app"
version = "0.1.0"
entry = "main.trtl"
permissions = ["console", "input", "filesystem"]
```

Fields:

- `name` is the display name. It defaults to a title-cased version of the file
  stem.
- `id` is the package and executable identifier. It is sanitised to lowercase
  letters, digits, and hyphens.
- `version` is the package version. It defaults to `0.1.0`.
- `entry` records the entry filename in package metadata.
- `permissions` is a list containing `console`, `input`, and/or `filesystem`.
  An omitted list means `console` and `input`. `console` is always required for
  the console runtime. `--no-input` removes input permission for an export.
  `filesystem` is off unless listed, and it enables the path file methods.

The TOML reader accepts one `key = value` pair per line. Text values use single
or double quotes. The permissions value is a bracketed list of quoted names.
Unknown keys are ignored.

## Language in one page

```turtly
let name = "Turtly";
let count = 3;
let ready = true;
let nothing = null;

func double(n):
    return n * 2;

if ready and count > 0:
    output.nl(name + " is ready: " + double(count));
else:
    output.nl("Not ready");

dict items = ["apple", 2, null];
for item in items:
    output(item, " ");
output.nl();

let index = 0;
while index < 3:
    let index += 1;
    if index == 2:
        continue;
    output(index);
output.nl();

output.nl(round(52.1396[near:2]));
output.nl(round(-52.1396[cut:2]));
```

Use `pass` for an empty block. `break` leaves a loop. `continue` starts the next
iteration. `stop` ends the whole program immediately.

Whole numbers are `int` and decimal numbers are `float`. `/` always gives a
decimal number, `~/` is whole division, and `**` keeps a whole result when both
sides are whole and the exponent is not negative. Dictionaries use plain names:
after `dict fruits = ["apple"];`, write `fruits`, `fruits[1]`, and
`fruits.add("pear")`. Positions start at 1, and negative positions count from
the end. Keyed dictionaries use `["name": value]` literals and
`fruits["name"]` lookups. `const name = value;` makes a read-only binding, and
a constant dictionary is deeply read-only. Text methods return new text, for
example `"hello".up()` and `"banana".count("an")`.

The built-ins are `output`, `output.nl`, `input`, `len`, `str`, `int`, `float`,
`flt`, `bool`, `boolean`, `abs`, `floor`, `ceil`, `sqrt`, `min`, `max`,
`range`, `round`, `sleep`, and `random`. Built-in names cannot be used for user
functions.

`round(value)` rounds to the nearest whole number. `round(value[near:n])`
rounds to the nearest `n` decimal places. `round(value[cut:n])` drops digits
after the `n`th decimal place, toward zero, and keeps the shortest correct
decimal form. The precision must be a whole number from 0 to 1000.

## Desktop integration on Linux

Turtly programs use the `application/x-turtly` MIME type, the `*.trtl` file
pattern, and the Turtly logo. Install the association and icons for the current
user with:

```sh
turtly install
```

The command:

- writes `turtly.desktop` to `$XDG_DATA_HOME/applications` (by default
  `~/.local/share/applications`);
- writes `turtly.xml` to `$XDG_DATA_HOME/mime/packages`;
- installs the app icon and file icon at 16, 24, 32, 48, 64, 128, and 256
  pixels under `$XDG_DATA_HOME/icons/hicolor`;
- writes `launch.sh` to `$XDG_DATA_HOME/turtly` and points the desktop entry at
  it, so a double-clicked program keeps its terminal open after output and
  errors;
- refreshes the MIME, desktop, and icon caches with `update-mime-database`,
  `update-desktop-database`, and `gtk-update-icon-cache` when those tools are
  available;
- makes Turtly the default handler with `xdg-mime default turtly.desktop application/x-turtly`.

The desktop entry uses the absolute path of the running `turtly` binary and
opens a terminal, because the runtime is a console program. Run `turtly install`
again after moving the binary. Exported apps also include desktop entries, MIME
XML, and install helpers in their packages.

## Editor support

The VS Code and VSCodium extension lives in [editors/vscode](editors/vscode). It
provides TextMate syntax highlighting, snippets, a Turtly file icon theme, and
Run and Check commands that call the real `turtly` binary in the integrated
terminal. The extension checks `PATH` and common per-user install locations; set
`turtly.executablePath` when the binary lives somewhere else.

The [latest Turtly
installer](https://github.com/ennouhiadam/Turtly/releases/latest) downloads the
release VSIX, verifies its SHA-256 value, and installs it with `codium` or
`code` when either command is available. If neither is found, it saves the VSIX
in your Downloads folder so you can install it later.

To install the extension by hand, build the package with the Python standard
library and pass it to the editor:

```sh
cd editors/vscode
python3 build_vsix.py
code --install-extension dist/turtly-0.1.3.vsix
```

For VSCodium, use `codium --install-extension dist/turtly-0.1.3.vsix`. When
VSCodium is installed from Flatpak, use:

```sh
flatpak run com.vscodium.codium --install-extension dist/turtly-0.1.3.vsix
```

VSCodium searches [Open VSX](https://open-vsx.org), not the Visual Studio
Marketplace. The extension is published there as
[`ennouhiadam.turtly`](https://open-vsx.org/extension/ennouhiadam/turtly), so
VSCodium users can search for Turtly in the Extensions view. The installer also
works without a registry listing by installing the release VSIX. Publishing an
update requires the VSIX built by `editors/vscode/build_vsix.py`; see
[editors/vscode/readme.md](editors/vscode/readme.md#publish-to-open-vsx) for the
commands. The `ennouhiadam` namespace currently has contributor rights, so the
listing shows Open VSX's unverified-publisher warning; request ownership with
the namespace issue template at
[EclipseFdn/open-vsx.org](https://github.com/EclipseFdn/open-vsx.org/issues)
to remove the warning. The extension README documents the file icon
theme. `tests/vscode.rs` runs the grammar test over every example and builds a
VSIX when Python is available.

## Rust API

The library exposes `compile`, `run_source`, `Vm`, `RunConfig`, `Value`, `Host`,
`InMemoryHost`, `Error`, and the parser, compiler, bytecode, and host modules.

Embedding a program with the in-memory host:

```rust
use turtly::{run_source, InMemoryHost, RunConfig};

fn main() {
    let mut host = InMemoryHost::new();
    run_source(
        "output.nl(\"hello from the library\");",
        &mut host,
        RunConfig::default(),
    )
    .expect("the program should run");
    print!("{}", host.stdout());
}
```

For more control, compile once and run the bytecode program:

```rust
use turtly::host::StdioHost;
use turtly::vm::{RunConfig, Vm};
use turtly::compile;

fn main() {
    let program = compile("output.nl(6 * 7);").expect("the program should compile");
    let mut host = StdioHost::new();
    Vm::new(program, &mut host, RunConfig::default())
        .run()
        .expect("the program should run");
}
```

`InMemoryHost` records stdout, stderr, prompts, and queued input. `StdioHost`
uses the real terminal. Any other front end implements `Host`:

```rust
pub trait Host {
    fn write(&mut self, text: &str) -> Result<(), String>;
    fn read_line(&mut self, prompt: &str) -> Result<Option<String>, String>;
    fn write_stderr(&mut self, text: &str) -> Result<(), String>;
}
```

The VM never performs I/O directly. A GUI, a test harness, or a game loop can
provide its own host without changing the language core.

## Packaging

`turtly export` compiles the source to check it, reads the nearby
`turtly.toml`, and embeds the source, manifest data, and permissions in a copy of
the runtime binary. On Linux and Windows the payload is appended and ends with a
checked trailer holding its length and CRC32, then a reserved word and the
marker `TURTLYEMBED0001`. On macOS the payload lives in a read-only `__TURTLY`
Mach-O segment so the finished executable can be signed as a whole.

Formats:

- `app` copies the current runtime and embeds the payload. The result is one
  executable file. `--out` defaults to the sanitised app id.
- `zip` contains the runnable binary, `README.txt`, desktop and MIME files,
  Linux and Windows install helpers, the app icon, the turtle document icon, and
  a Windows icon file.
- `tar.gz` contains the Linux binary, desktop entry, MIME XML, README, install
  script, app icon, turtle document icon, and Windows icon. It is written with
  the repository's own stored-block gzip writer, so no external archiver is
  needed.
- `AppImage` builds an AppDir, runs `mksquashfs`, and prepends the pinned x86_64
  AppImage runtime stored in `packaging/appimage/runtime-x86_64`.
- `deb` writes a `debian-binary`, `control.tar`, and `data.tar` ar archive with
  the app binary, desktop entry, MIME XML, README, icons, and maintainer scripts
  that refresh MIME and desktop databases when available.
- `rpm` prepares the same file set and calls `nfpm` with a generated `nfpm.yaml`
  configuration. Install `nfpm` or set `TURTLY_NFPM`.
- `aur` writes two folders: `<id>` with a source PKGBUILD and `<id>-bin` with a
  prebuilt-binary PKGBUILD. Each folder has `.SRCINFO`, an install script, the
  desktop entry, MIME XML, both icons, and the source or binary it packages. Add
  release download URLs before uploading a recipe to AUR.

The MIME type is `application/x-turtly`, the glob is `*.trtl`, and the MIME icon
name is `application-x-turtly`. The app icon uses the sanitised app id. The
Windows registry helper points `.trtl` files at the installed app and uses the
turtle `.ico` file for the file type.

On macOS, `turtly export` removes any existing signature from the runtime,
inserts the payload in a `__TURTLY,__payload` segment before `__LINKEDIT`,
updates the affected load-command offsets, and then signs the finished file with
`codesign --force --sign -`. Signing happens last, so the signature covers the
payload and the whole Mach-O image. Pass `--sign "Developer ID Application:
..."` with `--format app` to use a real identity. `--sign` is valid only for app
exports on macOS. An unsigned or ad-hoc app downloaded from the internet must be
allowed in System Settings, Privacy & Security.

`turtly info <file>` prints the embedded app name, id, version, entry, and
granted permissions. It also reports the instruction count for a plain `.trtl`
source file.

Permissions are enforced at run time by `PermissionHost`. Without `input`
permission, `input()` returns a friendly error. Without `console`, writing to
stdout or stderr is denied. Export always grants console because the runtime is
a console program; `--no-input` is the available restriction.

## Desktop installer

The desktop installer is a separate Rust project outside this repository. It is
not part of the MIT-licensed Turtly source, no license is granted for it, and
Turtly's CI does not build it. The GUI uses `eframe` and `egui`; Turtly itself
still has no third-party dependencies.

One universal installer works with every Turtly release. It does not embed a
runtime or a fixed version. On launch it reads `turtly-manifest.txt` from the
latest GitHub release, downloads the runtime and editor VSIX for the current
platform, verifies each SHA-256 value, and installs them for the current user.
It installs the latest release rather than a version chosen at build time.

The installer writes `turtly` to `~/.local/bin` on Linux and macOS, or to
`%LOCALAPPDATA%\Turtly\bin` on Windows. It runs `codium` or `code` with
`--install-extension` when available and otherwise saves the VSIX in your
Downloads folder. On Linux it runs the same desktop, MIME, and icon
registration as `turtly install`. On Windows it asks before appending the
install folder to `HKCU\Environment\Path` and does not touch the system `PATH`.
Rust is optional: the installer can download the official rustup installer,
verify its SHA-256 checksum, and run a minimal stable-profile install.

When Turtly is already installed, the installer shows the installed version and
offers **Repair/Update**, **Uninstall**, and **Cancel**. **Repair/Update**
restores the runtime, extension, desktop integration, and selected options.
**Uninstall** removes the executable, Turtly user data, and Linux desktop
integration, and leaves the editor extension installed because the editor owns
that package.

`--silent` performs the same install or update without the window.
`--silent --uninstall`, `--rust`, `--no-extension`, and `--help` are the other
command-line options. The installer never requests administrator rights. The
universal assets use stable names, so
`releases/latest/download/Turtly-Installer-linux-x86_64.tar.gz` and the matching
Windows and macOS names keep working across releases. The Linux build needs
glibc 2.35 or newer.

## Repository layout

```text
src/
  lexer.rs        UTF-8 lexer with indentation, CRLF, and multiline text
  parser.rs       recursive-descent parser with a depth limit
  ast.rs          syntax tree types
  compiler.rs     bytecode compiler
  bytecode.rs     instructions, built-ins, functions, constants
  vm.rs           bytecode interpreter, superinstructions, runtime errors
  value.rs        values, display rules, equality, path normalisation
  host.rs         Host trait, StdioHost, InMemoryHost
  filesystem.rs   path create, read, write, list, and trash support
  error.rs        friendly error type
  limits.rs       call, parse, dictionary, and text limits
  cli.rs          command-line dispatch and export orchestration
  update.rs       release manifest, checksum verification, self-update
  packaging.rs    embedded apps, archives, desktop/MIME metadata, packaging
  lib.rs          public library surface
tests/
  language.rs     language and VM integration tests
  examples.rs     runs every example
  docs.rs         extracts and runs every turtly block in the docs
  packaging.rs    app, archive, installer, and recipe tests
  vscode.rs       grammar and VSIX tests
  repository_hygiene.rs  comment scan and full-history privacy scan
examples/         runnable example programs
bench/            benchmark programs, harness, method, and results
assets/           embedded app and file icons
editors/vscode/   VS Code and VSCodium extension
packaging/        pinned AppImage runtime and its license
docs/             specification, safety, icons, and app-layer design
changelog.md      release change record
.githooks/        pre-commit and pre-push hygiene checks
.github/          CI and release workflows
```

The desktop installer is distributed separately and is not source code in
this repository.

## Tests

```sh
cargo test
cargo test --test language
cargo test --test packaging
cargo test --test repository_hygiene
cargo test --test docs
```

The packaging tests export a real app and inspect the bytes. They run on every
supported operating system where the format is meaningful. AppImage and RPM
tests skip when `mksquashfs` or `nfpm` is missing. The update tests cover
manifest parsing, version comparison, and SHA-256 verification. The repository
hygiene test scans every tracked file type for comments and scans the complete
git history for secrets, private keys, personal paths, and unapproved email
addresses.

Run the full check before committing:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Troubleshooting

If an exported app says it was not given permission to read input, re-export
without `--no-input`.

If an AppImage fails to build, install `mksquashfs` from squashfs-tools. The
runtime itself is already stored in the repository.

If RPM export cannot find `nfpm`, install it from
`https://nfpm.goreleaser.com` or set `TURTLY_NFPM` to its full path.

If a `.trtl` file does not open with Turtly, run `turtly install` again and make
sure `xdg-mime`, `update-mime-database`, and `update-desktop-database` are
installed. Logging out and back in refreshes file manager caches.

If an exported Linux app does not appear in the file manager, run the bundled
`install-linux.sh` or install the deb/rpm package. The install helpers refresh
the desktop and MIME databases when those tools exist.

If a macOS app is blocked after download, open System Settings, Privacy &
Security, and allow the app. Current macOS builds are ad-hoc signed unless a
developer supplies their own signing identity with the `--sign` option.

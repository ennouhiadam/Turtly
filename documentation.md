# Turtly documentation

This page is the reference for the command line, projects, editor support,
exports, updates, and the Rust API. It does not teach the language.

- New to Turtly? Start with the [tutorial](tutorial.md).
- Need exact language behaviour? Read the
  [language specification](docs/spec.md).
- Installing for the first time? Use the [latest release](https://github.com/ennouhiadam/Turtly/releases/latest).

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

`turtly <file.trtl>` without a command is the same as `turtly run <file.trtl>`.
When a binary contains an embedded app and is started without arguments, it
runs that app. Passing arguments still uses the normal command line.

`--show-suppressed` prints errors caught by `suppress` blocks to stderr.
`TURTLY_SHOW_SUPPRESSED=1` has the same effect.

Exit codes are `0` for success, `1` for a Turtly compile or runtime error, and
`2` for a command-line usage error.

`turtly check` reports lexer, parser, and compile errors without running the
program. It cannot report runtime errors or suppressed errors.

`turtly --update` reads the release manifest, compares its version with the
running executable, downloads the asset for the current platform, verifies its
SHA-256 value, and replaces only the installed executable. An up-to-date
install, missing asset, download error, or checksum mismatch leaves the
installed executable untouched. `turtly update` is an alias.

## Projects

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

## Editor support

The VS Code and VSCodium extension lives in
[editors/vscode](editors/vscode). Version 0.2.2 provides:

- TextMate syntax highlighting, snippets, and a Turtly file icon theme covering
  lists, records, enums, modules, `try/catch`, and the expanded standard
  library;
- completion and hover help for keywords, built-ins, methods, functions,
  parameters, and local variables, filtered by the current scope;
- hover help, signature help, go-to-definition, find references, rename,
  document symbols, folding, and scope-aware highlighting;
- compile-time diagnostics from `turtly check` on a temporary copy of the
  buffer, debounced by 300 ms;
- quick fixes for `colour` to `color` and a single comparison `=` to `==`;
- **Turtly: Run File**, **Turtly: Check File**, and **Turtly: Show Output**
  commands.

Diagnostics cover lexer, parser, and compile errors. Runtime errors appear in
the terminal when the program runs, not inline in the editor. The extension
checks `PATH` and common per-user install locations; set
`turtly.executablePath` when the binary lives somewhere else. Set
`turtly.diagnostics.enabled` to `false` to turn diagnostics off.

Install the extension from [Open VSX](https://open-vsx.org/extension/ennouhiadam/turtly),
from the VSIX attached to a release, or by building it:

```sh
cd editors/vscode
python3 build_vsix.py
code --install-extension dist/turtly-0.2.2.vsix
```

For VSCodium, replace `code` with `codium`. When VSCodium is installed from
Flatpak:

```sh
flatpak run com.vscodium.codium --install-extension dist/turtly-0.2.2.vsix
```

VSCodium searches Open VSX, not the Visual Studio Marketplace. Build and publish
instructions are in
[editors/vscode/development.md](editors/vscode/development.md).

## Exporting

`turtly export` compiles the source to check it, reads the nearby
`turtly.toml`, and embeds the source, manifest data, and permissions in a copy
of the runtime binary. On Linux and Windows the payload is appended and ends
with a checked trailer holding its length and CRC32, then a reserved word and
the marker `TURTLYEMBED0001`. On macOS the payload lives in a read-only
`__TURTLY` Mach-O segment so the finished executable can be signed as a whole.

| Format | Result |
| --- | --- |
| `app` | One executable file containing the program and runtime |
| `zip` | Runnable binary, README, desktop/MIME files, install helpers, icons |
| `tar.gz` | Linux binary, desktop entry, MIME XML, README, install script, icons |
| `AppImage` | AppDir built with `mksquashfs` and a pinned x86_64 runtime |
| `deb` | Debian package with binary, metadata, icons, and maintainer scripts |
| `rpm` | RPM built through `nfpm` from a generated configuration |
| `aur` | Source and binary PKGBUILD folders ready for review |

`--out` defaults to the sanitised app id. The MIME type is
`application/x-turtly`, the glob is `*.trtl`, and the MIME icon name is
`application-x-turtly`. The app icon uses the sanitised app id.

On macOS, `turtly export` removes any existing signature, inserts the payload
before `__LINKEDIT`, updates the affected load-command offsets, and signs the
finished file with `codesign --force --sign -`. Pass
`--sign "Developer ID Application: ..."` with `--format app` to use a real
identity. `--sign` is valid only for app exports on macOS. An unsigned or
ad-hoc app downloaded from the internet must be allowed in System Settings,
Privacy & Security.

`turtly info <file>` prints the embedded app name, id, version, entry, and
granted permissions. It also reports the instruction count for a plain `.trtl`
source file.

Permissions are enforced at run time by `PermissionHost`. Without `input`
permission, `input()` returns a friendly error. Without `console`, writing to
stdout or stderr is denied. Export always grants console because the runtime is
a console program; `--no-input` is the available restriction. File access is
opt-in with `filesystem` and is not a sandbox. See
[docs/safety.md](docs/safety.md).

`turtly install` registers the Linux desktop entry, MIME type, icons, and a
terminal launcher for the current user. Run it again after moving the binary.
Exported Linux packages include their own desktop files and install helpers.

## Updates and release integrity

The updater reads `turtly-manifest.txt` from the latest GitHub release. The
manifest records the version, editor extension version, source commit, release
page, each platform's filename, and the SHA-256 checksum of every download.

Release assets include runtime builds for Linux x86_64, Windows x86_64, macOS
arm64, and macOS x86_64, plus the editor VSIX, the universal installer assets,
the manifest, a CycloneDX SBOM, `SHA256SUMS`, and a keyless Sigstore signature
of the checksums. The release workflow verifies that the tag matches the built
commit and the version in `Cargo.toml`.

The full release policy, verification commands, reproducible-build steps, and
the historical `v26.51` provenance note are in
[docs/releases.md](docs/releases.md). Version support and deprecation rules are
in [docs/versioning.md](docs/versioning.md). Known limits are in
[docs/limitations.md](docs/limitations.md).

## Lists, records, and enums

Use `list` for ordered mutable values, `record` for named fields, and `enum`
for named alternatives:

```text
list scores = [10, 20, 30];
record User:
    name
    age
enum Result:
    ok
    error
```

Text methods include `split`, `join`, `trim`, `replace`, `starts_with`, and
`ends_with`. Lists support `add`, `insert`, `remove`, `pop`, `sort` on
numbers-only or text-only lists, `sum`, `contains`, `count`, `find`, and
`enumerate`. Keyed dictionaries provide `keys()` and `values()` lists;
positional dictionaries reject those keyed-only methods. Records use positional
constructor values in field order, fields are read and written with dot syntax,
and `const` deeply freezes reachable lists and records. Enum values are matched
with patterns such as `case Result.ok:`. `map`, `filter`, and `reduce` are
reserved until closures are implemented and currently return a friendly runtime
error. Numeric built-ins include `sin`, `cos`, `tan`, `log`, `exp`, `clamp`, and
`now`.

## Modules and first-class functions

A file imports exported top-level functions from another source file:

```text
import "lib/math.trtl";
output.nl(double(4));
```

The module declares:

```text
export func double(value):
    return value * 2;
```

Top-level functions may be assigned, passed, stored, and called dynamically.
Nested functions and lexical captures are not implemented.

## Recoverable errors

Use `try/catch` for runtime and host failures:

```text
try:
    output.nl(10 / 0);
catch error:
    output.nl(error["message"]);
```

The catch variable is a keyed dictionary with `message`, `line`, `kind`, and
`stack`. Lexer, parser, and unresolved-name compile errors cannot be caught.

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
  robustness.rs   deterministic malformed-input tests
  vscode.rs       grammar, helper, syntax, and VSIX tests
  repository_hygiene.rs  comment scan and full-history privacy scan
examples/         runnable example programs
bench/            benchmark programs, harness, method, and results
assets/           embedded app and file icons
editors/vscode/   VS Code and VSCodium extension
packaging/        pinned AppImage runtime and its license
docs/             specification, safety, icons, and app-layer design
roadmap.md        ordered plan from 26.51 to 1.0
changelog.md      release change record
fuzz/             cargo-fuzz targets for lexer, parser, compiler, VM, and packaging
tools/            release tooling such as the SBOM generator
.github/          CI, fuzzing, and release workflows
```

The desktop installer is distributed separately and is not source code in
this repository.

## Tests

```sh
cargo test
cargo test --test language
cargo test --test packaging
cargo test --test docs
cargo test --test repository_hygiene
node editors/vscode/test/language_test.js
```

The packaging tests export real apps and inspect the bytes. They run on every
supported operating system where the format is meaningful. AppImage and RPM
tests skip when `mksquashfs` or `nfpm` is missing. The update tests cover
manifest parsing, version comparison, and SHA-256 verification. The robustness
tests feed deterministic malformed input to the lexer, parser, compiler, VM,
filesystem helpers, and Mach-O reader. The repository hygiene test scans every
tracked file type for comments and scans the complete Git history for secrets,
private keys, personal paths, and unapproved email addresses.

Run the full check before committing:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for the complete contributor workflow
and [docs/releases.md](docs/releases.md) for release steps.

## Troubleshooting

If an exported app says it was not given permission to read input, re-export
without `--no-input`.

If an AppImage fails to build, install `mksquashfs` from `squashfs-tools`. The
runtime itself is stored in the repository.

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

## Documentation index

- [readme.md](readme.md) — project overview and install link.
- [tutorial.md](tutorial.md) — guided beginner course.
- [docs/spec.md](docs/spec.md) — exact language reference.
- [docs/limitations.md](docs/limitations.md) — scope and honest claims.
- [docs/safety.md](docs/safety.md) — permissions and host boundary.
- [docs/versioning.md](docs/versioning.md) — support and deprecation policy.
- [docs/releases.md](docs/releases.md) — release integrity and checklists.
- [docs/app_syntax.md](docs/app_syntax.md) — future window/widget design.
- [docs/icons.md](docs/icons.md) — icon assets and naming.
- [roadmap.md](roadmap.md) — ordered plan from 26.51 to 1.0.
- [changelog.md](changelog.md) — release change record.
- [CONTRIBUTING.md](CONTRIBUTING.md) — development and review workflow.
- [SECURITY.md](SECURITY.md) — private vulnerability reporting.
- [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) — community expectations.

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
turtly check <file.trtl> [--json]
turtly test [--filter <text>] <file.trtl|folder>...
turtly lint [--json] [--fix] <file.trtl|folder>...
turtly lsp [--stdio]
turtly dap [--stdio]
turtly repl
turtly new <folder> [--template console|library|app|game]
turtly completions <bash|zsh|fish|powershell>
turtly man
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

Exit codes are `0` for success, `1` for a Turtly compile or runtime error, a
failing test run, or lint diagnostics, and `2` for a command-line usage error.

`turtly check` reports lexer, parser, and compile errors without running the
program. It cannot report runtime errors or suppressed errors. With `--json`
it prints one JSON object on stdout instead of the friendly message:
`{"ok": true, "file": "...", "instructions": 13, "errors": []}` on success,
or `{"ok": false, "file": "...", "instructions": 0, "errors": [{"line": 1,
"column": null, "message": "...", "source": "..."}]}` on failure. The exit
code is still `0` or `1`; the JSON is for editors and tools that need
machine-readable diagnostics.

`turtly repl` starts an interactive session. Type a Turtly statement or
expression and press Enter. An expression prints its value, and `_` holds the
last expression's value. A block header that ends with `:` continues on the
next line until the block is complete. Commands: `:exit` leaves the session
and `:help` shows the help. History is saved between sessions in
`~/.local/share/turtly/repl_history` (or `$TURTLY_REPL_HISTORY`). When stdin
is not a terminal the prompts are omitted, so `turtly repl < commands.trtl`
runs the file as a session script.

`turtly --update` reads the release manifest, compares its version with the
running executable, downloads the asset for the current platform, verifies its
SHA-256 value, and replaces only the installed executable. An up-to-date
install, missing asset, download error, or checksum mismatch leaves the
installed executable untouched. `turtly update` is an alias.

## Testing

`turtly test [--filter <text>] <file.trtl|folder>...` discovers top-level
functions named `test_...` with no parameters and runs each one in a fresh VM.
Folders are searched recursively for `.trtl` files; hidden folders and files,
`target`, and symbolic links are skipped. Every test starts from a fresh run of
the file's top-level statements, so top-level globals and collections do not
leak between tests. A file's optional `before_each()` and `after_each()` hooks
must also take no parameters; `before_each` runs before each test and
`after_each` runs after it. If `before_each` fails, the test body is skipped.

```turtly
func add(a, b):
    return a + b

func test_add():
    assert_eq(add(2, 3), 5)

output.nl(add(2, 3))
```

`assert(condition)` fails when the condition is falsy, `assert(condition,
message)` fails with that text message, and `assert_eq(actual, expected)` fails
with both values when they are not equal. A failure is a friendly runtime
error with its source line and call stack. Test output is captured and shown
only when a test fails. `--filter <text>` runs only tests whose names contain
`<text>`. Each file prints `ok <name>` or `FAILED <name>`, then an instruction
coverage line such as `coverage: 42/50 instructions (84%)`. The run ends with a
summary, exits `0` when every selected test passes, and exits `1` when a test,
file, or selection fails. Selecting no tests prints a message and exits `1`.

## Linting

`turtly lint [--json] [--fix] <file.trtl|folder>...` compiles each file and
reports style and dead-code warnings without running the program. Folders are
scanned recursively for `.trtl` files, skipping hidden entries, `target`, and
symbolic links, just like `turtly test`. A file that does not compile reports
one `compile-error` error and skips the remaining rules. Each warning prints as
`warning[rule] path:line: message`; `--fix` marks and applies the fixes listed
below. Exit code is `0` when every file is clean, `1` when any warning or error
is reported, and `2` for usage or file-read errors.

The documented rule set:

| Rule | What it reports | Fixable |
| --- | --- | --- |
| `compile-error` | Lexer, parser, import, or compiler errors. | No |
| `unused-variable` | A top-level or local variable or constant is declared but never read. | No |
| `unused-parameter` | A function parameter is never read in the function body. | No |
| `unused-function` | A non-exported top-level function is never referenced. `test_...`, `before_each`, `after_each`, and `_`-prefixed names are exempt. | No |
| `unused-type` | A record or enum declaration is never referenced. | No |
| `unused-import` | An imported module exports no functions or none of its exports are used in this file. | Yes: removes the import line |
| `unused-global` | A `global` declaration is never used in its function. | No |
| `unreachable-code` | The first statement after `return`, `break`, `continue`, or `stop` in a block. | No |
| `empty-block` | A control-flow block contains only `pass`. | No |
| `self-assignment` | `let name = name;` assigns a variable to itself. | No |

Names starting with `_` are ignored by the unused-name rules. A function used
only in a parameter default, and an import used only from a parameter default,
counts as used. `--fix` applies safe fixes in place and re-lints the file;
`--json` prints one object on stdout:

```text
{"ok": false, "fixed": 0, "warnings": 1, "errors": 0,
 "files": [{"file": "main.trtl", "diagnostics": [
   {"rule": "unused-variable", "severity": "warning", "line": 1,
    "column": null, "message": "...", "fixable": false}]}]}
```

## Language server

`turtly lsp [--stdio]` speaks the Language Server Protocol over stdin and
stdout using `Content-Length` framed JSON-RPC 2.0. It is std-only and needs no
Node.js or external packages. Clients send `initialize`, `initialized`,
`textDocument/didOpen`, `textDocument/didChange` (full document sync),
`textDocument/didSave`, and `textDocument/didClose`. The server publishes
`textDocument/publishDiagnostics` after open, change, save, and close; the
diagnostics combine compile errors and the lint rules from `turtly lint`, and
closing a document clears them. If the client supplies a file URI, relative
imports resolve from that file just like `turtly run` and `turtly check`.

Supported requests:

| Request | Behaviour |
| --- | --- |
| `textDocument/completion` | Keywords, reserved words, built-ins, methods, symbols in scope, record fields and enum cases after `.`, and `output.` members. |
| `textDocument/hover` | Signatures and documentation for user symbols, keywords, built-ins, and methods. |
| `textDocument/signatureHelp` | Function parameter labels and active parameter for user functions, built-ins, and methods. |
| `textDocument/definition` | Same-document declarations, including locals; exported functions in relative imported modules. |
| `textDocument/references` | Identifier occurrences in the open document, optionally excluding the declaration. |
| `textDocument/prepareRename` and `textDocument/rename` | Rename occurrences of the identifier in the open document. Invalid or reserved new names return a `-32602` error. |
| `textDocument/documentSymbol` | Top-level records, enums, functions, variables, and constants with nested fields, cases, parameters, and locals. |
| `textDocument/documentHighlight` | Same-document identifier occurrences, optionally filtered by kind. |
| `textDocument/foldingRange` | Indented statement blocks, including functions, loops, conditionals, `try/catch`, records, and enums. |
| `textDocument/formatting` | Trims trailing spaces and tabs outside strings and comments and ensures a final newline. It does not re-indent code. |
| `textDocument/codeAction` | Quick fixes that remove an unused import, change `colour` to `color`, and change a lone `=` comparison to `==`. |

Unknown requests return JSON-RPC error `-32601`; malformed or out-of-order
parameters return `-32602`. The server exits with code `0` after a `shutdown`
request followed by `exit`, and `1` if `exit` or end-of-file arrives first.
References, rename, and formatting work on the current document only, and
rename matches identifier text rather than resolving every scope.

## Debugger

`turtly dap [--stdio]` speaks the Debug Adapter Protocol over stdin and stdout
using the same `Content-Length` framed JSON-RPC 2.0 transport. It is std-only.
The client sends `initialize`, `setBreakpoints`, and `configurationDone`, then a
`launch` request with a `program` path, optional `cwd` for a relative program
path, and optional `stopOnEntry`. The server answers `setExceptionBreakpoints`,
`threads`, `continue`, `next`, `stepIn`, `stepOut`, `pause`, `terminate`,
`disconnect`, `stackTrace`, `scopes`, `variables`, `evaluate`, and `source`.
`attach` and unsupported requests fail with a friendly DAP error.

Debugging runs one program on one thread named `main`. Breakpoints are matched
by source path and line. When execution stops, `stackTrace` reports the call
stack with ids, names, source path, and line; `scopes` exposes `Locals` and
`Globals`; `variables` expands lists, dictionaries, records, and globals; and
`evaluate` compiles and runs a Turtly expression in the paused frame. Program
stdout and stderr are emitted as `output` events. A runtime failure emits its
stderr text, then `exited` with code `1` and `terminated`; a successful run
emits `exited` with code `0` and `terminated`. `input()` reads no input while
debugging and returns no value.

`--stdio` is the only supported transport and is accepted for editor clients;
the adapter does not open a network socket.

## Shell completions and man page

`turtly completions <bash|zsh|fish|powershell>` writes a completion script for
the named shell to stdout. `turtly man` writes a roff man page to stdout. Both
are std-only and reject unknown shells, unknown options, or extra arguments with
exit code `2`. Redirect the output into your shell's completion directory or
`man` path.

## Projects

`turtly new <folder> [--template console|library|app|game]` creates a project
from a template. The default template is `console`. Every template writes
`turtly.toml` and `README.md` with its commands and file list:

- `console`: `main.trtl` with a greeting and `output.nl`.
- `library`: exported `greet` and `add` functions in `lib.trtl`, a demo
  `main.trtl` that imports it, and `tests/lib_test.trtl` with assertions.
- `app`: a `greeting(name)` export in `greeting.trtl`, a `main.trtl` that reads
  a name with `input()`, and `tests/greeting_test.trtl`.
- `game`: a number-guessing game with `compare(guess, target)` in
  `lib/compare.trtl`, a `main.trtl` loop using `random` and `input`, and
  `tests/compare_test.trtl`.

The generated READMEs show `turtly test .` for templates with tests. An unknown
template name, missing template value, or non-empty existing folder exits with
code `2` and a friendly message.

A console project from `turtly new my_app` contains:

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
[editors/vscode](editors/vscode). Version 0.2.2 keeps its extension version
while the unreleased developer-tooling work moves it onto the language server
and debug adapter:

- TextMate syntax highlighting, snippets, and a Turtly file icon theme covering
  lists, records, enums, modules, `try/catch`, and the expanded standard
  library;
- completion, hover, signature help, go-to-definition, find references,
  rename, quick-fix code actions, document highlights, folding, document
  symbols, formatting, and live diagnostics forwarded to `turtly lsp --stdio`
  through a dependency-free plain-JavaScript JSON-RPC client;
- debugging through `turtly dap --stdio`: launch the current file, set
  breakpoints, step in/over/out, pause, inspect the call stack, scopes, and
  variables, evaluate watches, and terminate;
- **Turtly: Run Current File**, **Turtly: Check Current File**,
  **Turtly: Show Output**, and **Turtly: Restart Language Server** commands.

Diagnostics publish compile and lint findings from the language server and
update as the editor buffer changes; runtime failures appear in the debug
console or terminal. The extension checks `PATH` and common per-user install
locations; set `turtly.executablePath` when the binary lives somewhere else.
Set `turtly.diagnostics.enabled` to `false` to turn diagnostics off. A launch
configuration uses `"type": "turtly"`, `"request": "launch"`, `"program"`,
and optional `"stopOnEntry"`.

The extension needs a Turtly build that includes `turtly lsp` and `turtly dap`.
The same commands are published as reusable `turtly-lsp` and `turtly-dap`
binaries by the release workflow.

Other editor packages in this repository are unreleased skeletons:

- [editors/neovim](editors/neovim): a Lua package that registers `*.trtl` and
  starts `turtly lsp --stdio` with Neovim's built-in LSP client.
- [editors/jetbrains](editors/jetbrains): plugin metadata plus LSP4IJ
  instructions for `turtly lsp --stdio`; not yet a built Marketplace plugin.
- [editors/zed](editors/zed): extension metadata, `turtly` language
  configuration, highlight queries, and LSP settings; a published tree-sitter
  grammar is still required before distribution.
- [editors/sublime](editors/sublime): a Sublime Text syntax definition and
  LSP package settings for `turtly lsp --stdio`.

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
  json.rs         dependency-free JSON parser and renderer for tool output
  lint.rs         lint rules, folder scanning, JSON diagnostics, and fixes
  lsp.rs          stdio language server (diagnostics and editor features)
  dap.rs          stdio debug adapter (breakpoints, stepping, variables)
  completions.rs  shell completions and the roff man page
  repl.rs         interactive session with persistent history
  test_runner.rs  test discovery, hooks, assertions, and coverage
  update.rs       release manifest, checksum verification, self-update
  packaging.rs    embedded apps, archives, desktop/MIME metadata, templates
  bin/            turtly-lsp and turtly-dap reusable binary entry points
  lib.rs          public library surface
tests/
  language.rs     language and VM integration tests
  examples.rs     runs every example
  docs.rs         extracts and runs every turtly block in the docs
  cli.rs          CLI commands, REPL, tests, lint, completions, and man page
  lsp.rs          language server protocol integration tests
  dap.rs          debug adapter protocol integration tests
  packaging.rs    app, archive, installer, recipe, and template tests
  release.rs      SBOM and release workflow checks
  robustness.rs   deterministic malformed-input tests
  vscode.rs       grammar, helper, syntax, and VSIX tests
  editors.rs      Neovim, JetBrains, Zed, and Sublime package tests
  repository_hygiene.rs  comment scan and full-history privacy scan
examples/         runnable example programs
bench/            benchmark programs, harness, method, and results
assets/           embedded app and file icons
editors/vscode/   VS Code and VSCodium extension
editors/neovim/   Neovim language server package
editors/jetbrains/ JetBrains plugin skeleton and LSP4IJ notes
editors/zed/      Zed syntax and LSP package skeleton
editors/sublime/  Sublime Text syntax package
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
cargo test --test lsp
cargo test --test dap
cargo test --test vscode
cargo test --test editors
cargo test --test release
cargo test --test repository_hygiene
node editors/vscode/test/language_test.js
TURTLY_BIN=/path/to/turtly node editors/vscode/test/lsp_test.js
```

The packaging tests export real apps, inspect the bytes, and scaffold each
`turtly new` template and run its tests. They run on every supported operating
system where the format is meaningful. AppImage and RPM tests skip when
`mksquashfs` or `nfpm` is missing. The LSP and DAP tests speak framed JSON-RPC
over stdio to the adaptive commands and the standalone binaries. The release
tests check the SBOM and workflow provenance checks. The editor tests cover the
VS Code extension build and the Neovim, JetBrains, Zed, and Sublime package
files. The update tests cover manifest parsing, version comparison, and SHA-256
verification. The robustness tests feed deterministic malformed input to the
lexer, parser, compiler, VM, filesystem helpers, and Mach-O reader. The
repository hygiene test scans every tracked file type for comments and scans
the complete Git history for secrets, private keys, personal paths, and
unapproved email addresses.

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

# Turtly

Turtly is a friendly programming language for small desktop apps and 2D games.
It combines an indentation-based syntax with a bytecode compiler, a fast virtual
machine, and tools that turn a single `.trtl` file into a standalone Linux,
macOS, or Windows executable.

The runtime is written in Rust with no third-party crates. Programs are compiled
to bytecode before they run, all input and output goes through a small host
interface, and errors are written for people: every message names the line and
shows the source that caused it.

## Features

- Clean indentation-based syntax with semicolons and paired `//` comments.
- `int` and `float` number types with clear division and rounding rules.
- One collection type, the dictionary, with positional values and keyed
  `key: value` entries.
- `const` bindings, including deeply read-only constant dictionaries.
- Functions with defaults and named arguments, recursion, loops, and `match`.
- Friendly compile-time and runtime errors with source lines.
- A bytecode VM with no tree walking and no Rust recursion for Turtly calls.
- A standard-library-only Rust runtime that builds offline.
- App export to portable binaries, ZIP, tar.gz, AppImage, deb, rpm, and AUR.
- A dependency-free VS Code and VSCodium extension.

## Install

Turtly needs a stable Rust toolchain.

```sh
git clone https://github.com/ennouhiadam/Turtly.git
cd Turtly
cargo build --release
install -m 755 target/release/turtly ~/.local/bin/turtly
```

Make sure `~/.local/bin` is on your `PATH`, then check the installation:

```sh
turtly --version
```

On Linux, register the `.trtl` file type and Turtly icons for the current user:

```sh
turtly install
```

Double-clicking a `.trtl` file then opens it with Turtly, and file managers show
the Turtly logo for `.trtl` files. A double-clicked program keeps its terminal
open after it finishes, so you can read output and errors. The command writes
only to XDG user directories and does not need root access.

## Hello, Turtly

Create `hello.trtl`:

```turtly
let greeting = "Hello";
let audience = "world";
output.nl(greeting + ", " + audience + "!");
```

Run it:

```sh
turtly run hello.trtl
```

Or build a standalone program with the source embedded:

```sh
turtly export hello.trtl --format app
./hello
```

## A quick tour

```turtly
func greet(name, punctuation="!"):
    return "Hello, " + name + punctuation;

output.nl(greet("Turtly"));

dict fruits = ["apple", "grape", "melon"];
for fruit in fruits:
    output.nl(fruit);

const dict scores = ["Turtly": 10, "you": 9];
output.nl(scores["Turtly"]);

let total = 0;
let number = 0;
while number < 5:
    let total += number;
    let number += 1;
output.nl("Total: " + total);
```

Turtly uses `let` for assignment, `func` for functions, and `return` to give a
value back. `output` writes without a newline; `output.nl` writes with one.
Whole numbers keep an `int` type, decimal numbers use `float`, and `/` always
produces a decimal answer. Use `~/` for whole division.

## Projects

```sh
turtly new my_app
cd my_app
turtly run main.trtl
```

`turtly new` writes `main.trtl`, `turtly.toml`, and a short `README.md`. It
refuses to write into a folder that already contains files.

`turtly.toml` records the display name, package id, version, entry file, and
permissions used by `turtly export`.

## Command line

```text
turtly run <file.trtl> [--show-suppressed]
turtly check <file.trtl>
turtly new <folder>
turtly install
turtly export <file.trtl> [--format <format>] [--out <path>]
turtly info <file>
turtly --help
turtly --version
```

Running `turtly <file.trtl>` without a command is the same as `turtly run
<file.trtl>`. An exported app runs its embedded program when started without
arguments.

`turtly check` compiles a file without running it. `turtly info` prints the
instructions in a source file or the metadata inside an exported app.

## Export

| Format     | Output                                                    | Requirement       |
| ---------- | --------------------------------------------------------- | ----------------- |
| `app`      | One runnable file with the program embedded                | None              |
| `zip`      | Portable ZIP with Linux and Windows install helpers        | None              |
| `tar.gz`   | Portable Linux archive with desktop and MIME files         | None              |
| `AppImage` | One-file Linux application                                 | `mksquashfs`      |
| `deb`      | Debian/Ubuntu installer with `.trtl` association           | None              |
| `rpm`      | Fedora/RHEL installer with `.trtl` association             | `nfpm`            |
| `aur`      | Source and prebuilt-binary AUR recipe folders              | None              |

Examples:

```sh
turtly export examples/hello.trtl --format app
turtly export examples/hello.trtl --format tar.gz
turtly export examples/hello.trtl --format appimage
turtly export examples/hello.trtl --format deb
```

Use `--name`, `--version`, `--icon`, and `--file-icon` to customise an export.
`--no-input` removes the `input` permission. On macOS, app exports are ad-hoc
signed by default; `--sign identity` chooses a Developer ID for app exports.
See [documentation.md](documentation.md) for every format and option.

## Documentation

- [tutorial.md](tutorial.md) teaches the language from the beginning.
- [docs/spec.md](docs/spec.md) is the complete language specification.
- [documentation.md](documentation.md) covers the CLI, Rust API, packaging, and
  repository layout.
- [docs/safety.md](docs/safety.md) explains permissions and the host boundary.
- [docs/decisions.md](docs/decisions.md) records design decisions.
- [docs/app_syntax.md](docs/app_syntax.md) is the reference design for the app
  layer and local save data.
- [docs/icons.md](docs/icons.md) lists the icon identifiers used by the app
  layer.
- [bench/readme.md](bench/readme.md) explains the benchmark method, and
  [bench/results.md](bench/results.md) reports measured results.
- [trademarks.md](trademarks.md) explains use of the Turtly name and logos.

## Editor support

The extension in [editors/vscode](editors/vscode) provides syntax highlighting,
snippets, a Turtly file icon theme, and Run and Check commands for VS Code and
VSCodium. Build the VSIX with:

```sh
cd editors/vscode
python3 build_vsix.py
code --install-extension dist/turtly-0.1.2.vsix
```

For VSCodium, use `codium --install-extension dist/turtly-0.1.2.vsix`. When
VSCodium is installed from Flatpak, use:

```sh
flatpak run com.vscodium.codium --install-extension dist/turtly-0.1.2.vsix
```

## Build and test

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

The test suite covers the lexer, parser, compiler, VM, examples, documentation
code blocks, every packaging format, the editor grammar, and repository
hygiene. AppImage and RPM tests skip with a message when `mksquashfs` or `nfpm`
is not installed.

## Performance

Turtly is measured against CPython, Lua, QuickJS, and Node.js on the same
machine, with process startup included. The complete method, environment, and
results are in [bench/results.md](bench/results.md).

## Platform support

The runtime builds and is tested on Linux, macOS, and Windows. Linux packaging
covers portable archives, AppImage, deb, rpm, and AUR recipes. macOS app exports
use ad-hoc signing unless a Developer ID is supplied. Windows exports include a
portable ZIP and a per-user registry helper for `.trtl` association.

## License

The source code, documentation, examples, and packaging scripts are MIT
licensed. The Turtly name and logos are brand assets; see
[trademarks.md](trademarks.md).

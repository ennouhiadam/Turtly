<div align="center">

<img src="logo.png" alt="Turtly logo" width="140" />

<h1>Turtly</h1>

<p><strong>A friendly programming language for learning and small tools, built in Rust.</strong></p>

<p>
  <a href="https://github.com/ennouhiadam/Turtly/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/ennouhiadam/Turtly/ci.yml?branch=main&amp;label=CI&amp;logo=github"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-green.svg"></a>
  <a href="https://www.rust-lang.org"><img alt="Rust 1.82+" src="https://img.shields.io/badge/rust-1.82%2B-orange.svg"></a>
  <a href="Cargo.toml"><img alt="Dependencies: 0" src="https://img.shields.io/badge/dependencies-0-brightgreen.svg"></a>
  <a href="https://github.com/ennouhiadam/Turtly/releases"><img alt="Version 26.51" src="https://img.shields.io/badge/version-26.51-blue.svg"></a>
</p>
<p>
  <a href="https://ko-fi.com/ennouhiadam"><img alt="Ko-Fi" src="https://ko-fi.com/img/githubbutton_sm.svg"></a>
</p>

<p>
  <a href="#install">Install</a> ·
  <a href="tutorial.md">Tutorial</a> ·
  <a href="docs/spec.md">Language specification</a> ·
  <a href="documentation.md">Documentation</a> ·
  <a href="bench/results.md">Benchmarks</a>
</p>

<p>
  <a href="https://github.com/ennouhiadam/Turtly/"><img alt="GitHub" src="https://img.shields.io/badge/GitHub-ennouhiadam%2FTurtly-181717.svg?logo=github&amp;logoColor=white"></a>
  <a href="https://ko-fi.com/ennouhiadam/"><img alt="Ko-fi" src="https://img.shields.io/badge/Ko--fi-support%20Turtly-FF5E5B.svg?logo=kofi&amp;logoColor=white"></a>
  <a href="https://youtube.com/@ennouhiadam/"><img alt="YouTube" src="https://img.shields.io/badge/YouTube-%40ennouhiadam-FF0000.svg?logo=youtube&amp;logoColor=white"></a>
</p>

<p>
  Questions, bug reports, and feature ideas are welcome on
  <a href="https://github.com/ennouhiadam/Turtly/issues">GitHub Issues</a>.
</p>

</div>

## About

Turtly is a programming language designed for small desktop apps and 2D games.
It uses indentation-based syntax that reads like English, compiles source to
bytecode, and runs on a virtual machine written in Rust with no third-party
crates. Version 26.51 is a console language and toolchain; the visual app layer
is in design. A single `.trtl` file can be checked, run, or exported as a
standalone program on Linux, macOS, and Windows.

Turtly is designed to be learned in an afternoon without hiding the ideas that
make larger programs work: real functions, local scope, dictionaries, constants,
friendly errors, and a clear boundary between a program and the computer it runs
on.

> **Status:** version 26.51 ships the language, bytecode VM, command line,
> desktop integration, editor extension, and packaging tools. The visual app
> builder described in [docs/app_syntax.md](docs/app_syntax.md) is a design
> preview for a later release, not part of 26.51.

## Features

- Indentation-based blocks, paired `//` comments, semicolons, and `match`.
- `int` and `float` values with clear rules for `/`, `~/`, `**`, and rounding.
- One collection type: dictionaries with positional values or keyed entries.
- Positions start at 1, negative positions count from the end, and ranges
  include both bounds.
- `const` bindings, including dictionaries that are read-only all the way down.
- Path methods for listing folders and creating, reading, writing, and trashing
  files, gated by a `filesystem` permission in exported apps.
- Functions with defaults and named arguments, recursion, loops, and early exit.
- Friendly compile-time and runtime errors with the line and source that caused
  them.
- A bytecode VM with superinstructions and no Rust recursion for Turtly calls.
- A standard-library-only runtime that builds offline with zero dependencies.
- App export to standalone binaries, ZIP, tar.gz, AppImage, deb, rpm, and AUR
  recipes.
- A dependency-free VS Code and VSCodium extension with syntax highlighting,
  snippets, file icons, and Run and Check commands.
- A self-update command that verifies the new executable against the release
  manifest before replacing the installed copy.

## Install

Download the installer for your computer from the
[latest Turtly release](https://github.com/ennouhiadam/Turtly/releases/latest):

| Platform | Installer |
| --- | --- |
| Linux x86_64 | `Turtly-Installer-linux-x86_64.tar.gz` |
| Windows x86_64 | `Turtly-Installer-windows-x86_64.exe` |
| macOS Apple Silicon | `Turtly-Installer-macos-arm64.tar.gz` |
| macOS Intel | `Turtly-Installer-macos-x86_64.tar.gz` |

One installer works with every Turtly release. It asks GitHub for the newest
version when it starts, checks the release manifest's SHA-256 values, and then
installs or updates the runtime and editor extension. The filenames above do not
change between releases.

Extract the `.tar.gz` files and run the installer. On Windows, run the `.exe`.
The installer needs no administrator password and installs only for the current
user:

- Linux and macOS put `turtly` in `~/.local/bin`.
- Windows puts `turtly.exe` in `%LOCALAPPDATA%\Turtly\bin` and asks before
  adding that folder to your user `PATH`.
- The VS Code / VSCodium extension from the release is installed when `code` or
  `codium` is found. Otherwise the installer saves the VSIX for manual
  installation.
- On Linux, `.trtl` files are registered with the desktop, so double-clicking a
  program opens it in a terminal that stays open after the program exits.
- Rust is optional. The installer can fetch the official rustup installer with
  a verified checksum for development work; Turtly itself does not need Rust.

The Linux installer needs glibc 2.35 or newer (Ubuntu 22.04, Debian 12, Linux
Mint 21, and later releases).

Check the install:

```sh
turtly --version
```

The output is `turtly 26.51`. On macOS, right-click the installer and choose
**Open** once if Gatekeeper asks for confirmation.

To build from source instead, use a stable Rust toolchain (1.82 or newer):

```sh
git clone https://github.com/ennouhiadam/Turtly.git
cd Turtly
cargo build --release
install -m 755 target/release/turtly ~/.local/bin/turtly
```

On Linux, `turtly install` registers `.trtl` files, the Turtly icons, and the
terminal launcher for the current user. It writes only to XDG user directories
and does not need root access.

The installer is maintained as a separate project outside this MIT-licensed
repository. Its source is not part of this repository and no license is granted
for it.

## Updating

Ask Turtly to update itself:

```sh
turtly --update
```

Turtly reads the newest release manifest from GitHub, compares its version with
the running executable, downloads the build for your platform, verifies its
SHA-256 checksum, and replaces only the installed executable. If the checksum
does not match, the old executable is kept. If you are already current, it says
so and exits without changing anything.

You can also open the installer and choose **Repair/Update**. That restores the
runtime, editor extension, desktop integration, and any optional Rust or Windows
`PATH` setup. **Uninstall** removes Turtly; **Cancel** closes the installer
without changing anything.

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

The output is:

```text
Hello, world!
```

`output` writes without a newline. `output.nl` writes with one. `turtly check
hello.trtl` compiles the file without running it.

## Projects

Start a project with one command:

```sh
turtly new my_app
cd my_app
turtly run main.trtl
```

`turtly new` writes `main.trtl`, `turtly.toml`, and a short `README.md`. The
manifest records the display name, package id, version, entry file, and
permissions used by `turtly export`.

## Editor support

The extension in [editors/vscode](editors/vscode) adds syntax highlighting,
snippets, a Turtly file icon theme, and Run and Check commands to VS Code and
VSCodium. It is published on
[Open VSX](https://open-vsx.org/extension/ennouhiadam/turtly) as
`ennouhiadam.turtly` and its VSIX is also attached to every GitHub release. It
finds Turtly on `PATH` or in common per-user install locations. Build and
install instructions are in
[documentation.md](documentation.md#editor-support).

## Documentation

- [tutorial.md](tutorial.md) teaches the language from the first program to
  packaging and troubleshooting.
- [documentation.md](documentation.md) is the command-line, project, API,
  packaging, testing, and repository reference.
- [docs/spec.md](docs/spec.md) is the complete language specification.
- [docs/safety.md](docs/safety.md) explains permissions, limits, and the host
  boundary.
- [changelog.md](changelog.md) lists the changes in this release.
- [docs/app_syntax.md](docs/app_syntax.md) describes the app layer and local
  save design planned beyond 26.51.
- [docs/icons.md](docs/icons.md) lists the icon identifiers used by the app
  layer.
- [bench/readme.md](bench/readme.md) explains the benchmark method, and
  [bench/results.md](bench/results.md) reports measured results.
- [trademarks.md](trademarks.md) explains use of the Turtly name and logos.

## Platform support

Turtly builds and is tested on Linux, macOS, and Windows. Linux packaging covers
portable archives, AppImage, deb, rpm, and AUR recipes. macOS app exports are
ad-hoc signed unless a Developer ID is supplied; Windows exports include a
portable ZIP and a per-user registry helper for `.trtl` association.

## License

The source code, documentation, examples, and packaging scripts in this
repository are MIT licensed. The Turtly name and logos are brand assets; see
[trademarks.md](trademarks.md).

The desktop installer is distributed separately and is not source code in this
repository.

<div align="center">

<img src="logo.png" alt="Turtly logo" width="140" />

<h1>Turtly</h1>

<p><strong>A friendly programming language for learning and small tools, built in Rust.</strong></p>

<p>
  <a href="https://github.com/ennouhiadam/Turtly/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/ennouhiadam/Turtly/ci.yml?branch=main&amp;label=CI&amp;logo=github"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-green.svg"></a>
  <a href="https://www.rust-lang.org"><img alt="Rust 1.82+" src="https://img.shields.io/badge/rust-1.82%2B-orange.svg"></a>
  <a href="Cargo.toml"><img alt="Dependencies: 0" src="https://img.shields.io/badge/dependencies-0-brightgreen.svg"></a>
  <a href="https://github.com/ennouhiadam/Turtly/releases"><img alt="Version 26.50" src="https://img.shields.io/badge/version-26.50-blue.svg"></a>
</p>

<p>
  <a href="#install">Install</a> ·
  <a href="tutorial.md">Tutorial</a> ·
  <a href="docs/spec.md">Language specification</a> ·
  <a href="documentation.md">Documentation</a> ·
  <a href="bench/results.md">Benchmarks</a>
</p>

</div>

## About

Turtly is a programming language designed for small desktop apps and 2D games.
It uses indentation-based syntax that reads like English, compiles source to
bytecode, and runs on a virtual machine written in Rust with no third-party
crates. Version 26.50 is a console language and toolchain; the visual app layer
is in design. A single `.trtl` file can be checked, run, or exported as a
standalone program on Linux, macOS, and Windows.

Turtly is designed to be learned in an afternoon without hiding the ideas that
make larger programs work: real functions, local scope, dictionaries, constants,
friendly errors, and a clear boundary between a program and the computer it runs
on.

> **Status:** version 26.50 ships the language, bytecode VM, command line,
> desktop integration, editor extension, and packaging tools. The visual app
> builder described in [docs/app_syntax.md](docs/app_syntax.md) is a design
> preview for a later release, not part of 26.50.

## Features

- Indentation-based blocks, paired `//` comments, semicolons, and `match`.
- `int` and `float` values with clear rules for `/`, `~/`, `**`, and rounding.
- One collection type: dictionaries with positional values or keyed entries.
- `const` bindings, including dictionaries that are read-only all the way down.
- Functions with defaults and named arguments, recursion, loops, and early exit.
- Friendly compile-time and runtime errors with the line and source that caused
  them.
- A bytecode VM with superinstructions and no Rust recursion for Turtly calls.
- A standard-library-only runtime that builds offline with zero dependencies.
- App export to standalone binaries, ZIP, tar.gz, AppImage, deb, rpm, and AUR
  recipes.
- A dependency-free VS Code and VSCodium extension with syntax highlighting,
  snippets, file icons, and Run and Check commands.

## Install

Turtly needs a stable Rust toolchain (1.82 or newer). There are no published
binary installers yet, so build from source:

```sh
git clone https://github.com/ennouhiadam/Turtly.git
cd Turtly
cargo build --release
install -m 755 target/release/turtly ~/.local/bin/turtly
```

Make sure `~/.local/bin` is on your `PATH`, then check the version:

```sh
turtly --version
```

The output is `turtly 26.50`.

On Windows, build with `cargo build --release` and copy
`target\release\turtly.exe` to a folder on your `PATH`.

On Linux, register `.trtl` files, the Turtly icons, and the terminal launcher
for the current user:

```sh
turtly install
```

After that, double-clicking a `.trtl` file opens it with Turtly, and the
terminal stays open after the program finishes so you can read its output and
errors. The command writes only to XDG user directories and does not need root
access.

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
VSCodium. It finds Turtly on `PATH` or in common per-user install locations.
Build and install instructions are in
[documentation.md](documentation.md#editor-support).

## Documentation

- [tutorial.md](tutorial.md) teaches the language from the first program to
  packaging and troubleshooting.
- [documentation.md](documentation.md) is the command-line, project, API,
  packaging, testing, and repository reference.
- [docs/spec.md](docs/spec.md) is the complete language specification.
- [docs/safety.md](docs/safety.md) explains permissions, limits, and the host
  boundary.
- [docs/app_syntax.md](docs/app_syntax.md) describes the app layer and local
  save design planned beyond 26.50.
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

The source code, documentation, examples, and packaging scripts are MIT
licensed. The Turtly name and logos are brand assets; see
[trademarks.md](trademarks.md).

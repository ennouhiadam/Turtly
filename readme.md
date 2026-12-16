<div align="center">

<img src="logo.png" alt="Turtly logo" width="140" />

<h1>Turtly</h1>

<p><strong>A friendly programming language for learning and small desktop apps.</strong></p>

<p>
  <a href="https://github.com/ennouhiadam/Turtly/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/ennouhiadam/Turtly/ci.yml?branch=main&amp;label=CI&amp;logo=github"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-green.svg"></a>
  <a href="https://github.com/ennouhiadam/Turtly/releases"><img alt="Version 26.51" src="https://img.shields.io/badge/version-26.51-blue.svg"></a>
  <a href="https://open-vsx.org/extension/ennouhiadam/turtly"><img alt="Open VSX" src="https://img.shields.io/badge/Open%20VSX-turtly-purple.svg"></a>
</p>

<p>
  <a href="tutorial.md">Tutorial</a> ·
  <a href="docs/spec.md">Language</a> ·
  <a href="roadmap.md">Roadmap</a> ·
  <a href="documentation.md">Docs</a>
</p>

</div>

## What is Turtly?

Turtly is a small, indentation-based language written in Rust. It compiles
`.trtl` source to bytecode and runs it on a stack VM. Programs can be exported
as standalone apps for Linux, macOS, and Windows.

Version 26.51 is a console language and toolchain. The windowed app layer is a
design preview, not part of this release. The honest list of what is still
missing is in [roadmap.md](roadmap.md).

## Install

Download the installer for Linux, Windows, or macOS from the
[latest release](https://github.com/ennouhiadam/Turtly/releases/latest). It
installs for the current user, needs no
administrator password, and can also set up the editor extension and Rust.

## Hello, Turtly

```turtly
output.nl("Hello, world!");
```

```sh
turtly run hello.trtl
```

## What works today

- Functions with defaults and named arguments, recursion, dictionaries,
  constants, loops, `match`, and friendly errors.
- A bytecode VM with no third-party runtime crates.
- `run`, `check`, `new`, `export`, `info`, and `update`.
- Exports as a standalone binary, ZIP, tar.gz, AppImage, deb, rpm, or AUR
  recipe.
- A VS Code/VSCodium extension with syntax highlighting, snippets, file icons,
  and Run/Check commands, published on
  [Open VSX](https://open-vsx.org/extension/ennouhiadam/turtly).
- Linux x86_64, Windows x86_64, macOS Apple Silicon, and macOS Intel builds.

## Learn more

- [Tutorial](tutorial.md) — start here.
- [Language specification](docs/spec.md) — exact behaviour.
- [Documentation](documentation.md) — CLI, projects, export, editor, and Rust API.
- [Roadmap](roadmap.md) — what comes next, in order.
- [Safety and permissions](docs/safety.md).
- [App layer design](docs/app_syntax.md) — the future window/widget layer.
- [Changelog](changelog.md).

## License

The source, documentation, examples, and packaging scripts are MIT licensed. The
Turtly name and logos are brand assets; see [trademarks.md](trademarks.md). The
desktop installer is distributed separately and is not source code in this
repository.

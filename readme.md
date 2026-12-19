<div align="center">

<img src="logo.png" alt="Turtly logo" width="140" />

<h1>Turtly</h1>

<p><strong>A friendly programming language for learning and small desktop apps.</strong></p>

<p>
  <a href="https://github.com/ennouhiadam/Turtly/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/ennouhiadam/Turtly/ci.yml?branch=main&amp;label=CI&amp;logo=github"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-green.svg"></a>
  <a href="https://github.com/ennouhiadam/Turtly/releases"><img alt="Version 26.51.3" src="https://img.shields.io/badge/version-26.51.3-blue.svg"></a>
  <a href="https://open-vsx.org/extension/ennouhiadam/turtly"><img alt="Open VSX" src="https://img.shields.io/badge/Open%20VSX-turtly-purple.svg"></a>
</p>

<p>
  <a href="tutorial.md">Tutorial</a> ·
  <a href="docs/spec.md">Language</a> ·
  <a href="documentation.md">Docs</a> ·
  <a href="roadmap.md">Roadmap</a>
</p>

</div>

## What is Turtly?

Turtly is a small, indentation-based language written in Rust. It compiles
`.trtl` source to bytecode and runs it on a stack VM. The same source can be
exported as a standalone console app on Linux, macOS, and Windows.

Version 26.51.3 is a console language and toolchain. The windowed app layer is
a design preview, not part of this release. The honest list of what is missing
is in [docs/limitations.md](docs/limitations.md).

## Install

Download the installer for Linux, Windows, or macOS from the
[latest release](https://github.com/ennouhiadam/Turtly/releases/latest). It
installs for the current user, needs no
administrator password, and can also set up the editor extension and Rust.

You can also download the runtime and VSIX directly from the
[latest release](https://github.com/ennouhiadam/Turtly/releases/latest). The
Linux build needs glibc 2.35 or newer.

## Hello, Turtly

```turtly
output.nl("Hello, world!");
```

```sh
turtly run hello.trtl
```

New to programming? The [tutorial](tutorial.md) starts from an empty folder and
builds up one idea at a time.

## What works today

This page describes the unreleased developer-tooling work in addition to the
published 26.51.3 scope.

- Functions with defaults and named arguments, recursion, positional and keyed
  dictionaries, real `list` values, `record` and `enum` declarations, constants,
  loops, `match`, and friendly errors with a runtime call stack.
- Modules with relative imports, explicit exports for top-level functions,
  first-class top-level function values, and recoverable `try/catch` errors.
- Text methods `split`, `join`, `trim`, `replace`, `starts_with`, and
  `ends_with`; list methods `add`, `insert`, `remove`, `pop`, `sort`, `sum`,
  `contains`, `count`, `find`, and `enumerate`; keyed dictionary `keys()` and
  `values()`; and numeric functions `sin`, `cos`, `tan`, `log`, `exp`, `clamp`,
  and `now`.
- A bytecode VM with no third-party runtime crates.
- A `turtly test` runner with `test_...` discovery, `before_each`/`after_each`
  hooks, `assert`/`assert_eq`, `--filter`, and instruction coverage.
- A `turtly lint` linter with documented rules, `--json` output, and safe fixes.
- A stdio language server (`turtly lsp`) with diagnostics, completion, hover,
  signature help, navigation, rename, highlights, symbols, folding,
  formatting, and quick fixes.
- A stdio debug adapter (`turtly dap`) with breakpoints, stepping, call stacks,
  scopes, expandable variables, watches, and expression evaluation.
- `turtly new` templates for console programs, libraries, apps, and games;
  shell completions for bash, zsh, fish, and PowerShell; and a roff `man` page.
- `run`, `check` (including `--json`), `test`, `lint`, `lsp`, `dap`, `repl`,
  `new`, `completions`, `man`, `install`, `export`, `info`, and `--update`.
- Exports as a standalone binary, ZIP, tar.gz, AppImage, deb, rpm, or AUR
  recipe.
- A dependency-free VS Code/VSCodium extension with syntax highlighting,
  snippets, language-server completion, hover, signatures, diagnostics,
  navigation, rename, symbols, folding, formatting, quick fixes, and debugger
  integration, plus Neovim, JetBrains, Zed, and Sublime packages. Install the
  published extension from
  [Open VSX](https://open-vsx.org/extension/ennouhiadam/turtly) or the release
  VSIX.
- Reusable `turtly-lsp` and `turtly-dap` binaries alongside `turtly`.
- Linux x86_64, Windows x86_64, macOS Apple Silicon, and macOS Intel builds.

## Learn more

- [Tutorial](tutorial.md) — a sequential beginner course.
- [Language specification](docs/spec.md) — exact behaviour.
- [Documentation](documentation.md) — CLI, projects, editor, export, and Rust API.
- [Roadmap](roadmap.md) — what comes next, in order.
- [Limitations](docs/limitations.md) — scope, tested claims, and release provenance.
- [Safety and permissions](docs/safety.md).
- [App layer design](docs/app_syntax.md) — the future window/widget layer.
- [Changelog](changelog.md).
- [Contributing](CONTRIBUTING.md) and [security policy](SECURITY.md).

## License

The source, documentation, examples, and packaging scripts are MIT licensed.
The desktop installer is distributed separately and is not source code in this
repository. The Turtly name and logos are brand assets; see
[trademarks.md](trademarks.md).

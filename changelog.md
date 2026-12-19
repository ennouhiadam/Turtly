# Changelog

## Unreleased — Developer tooling: REPL, tests, lint, and machine-readable checks

### Command line

- Added `turtly test [--filter <text>] <file.trtl|folder>...`. It discovers
  zero-argument top-level functions named `test_...`, recursively scans folders
  for `.trtl` files (skipping hidden entries, `target`, and symlinks), runs
  optional `before_each()` and `after_each()` hooks, and executes each test in a
  fresh VM with a fresh run of the file's top-level setup so globals and
  collections do not leak between tests. `--filter` selects tests by name
  substring. Failures report the friendly runtime error with source line and
  call stack, captured test output, and per-file instruction coverage from the
  VM. Exit code is `0` when all selected tests pass and `1` when a test, file,
  or selection fails. No new dependencies; the runner reuses the compiler and
  VM.
- Added the `assert(condition, message?)` and `assert_eq(actual, expected)`
  built-ins with friendly failure messages for tests and ordinary programs.
- Added `turtly repl`, an interactive session with expression evaluation,
  multiline input, `_` for the last expression value, friendly error recovery,
  and persistent history in `~/.local/share/turtly/repl_history`. Prompts are
  omitted when stdin is not a terminal, so `turtly repl < script.trtl` runs a
  session from a file. No new dependencies; the REPL reuses the compiler and
  VM with a persistent name-keyed global session.
- Added `turtly check --json` for machine-readable diagnostics: one JSON
  object on stdout with `ok`, `file`, `instructions`, and `errors` (each with
  `line`, `column`, `message`, and `source`). Exit codes are unchanged. This
  is the diagnostics foundation for the language server and test runner.
- Added `turtly lint [--json] [--fix] <file.trtl|folder>...` with documented
  rules `compile-error`, `unused-variable`, `unused-parameter`,
  `unused-function`, `unused-type`, `unused-import`, `unused-global`,
  `unreachable-code`, `empty-block`, and `self-assignment`. Folders are scanned
  recursively while skipping hidden entries, `target`, and symlinks. `--fix`
  removes unused imports in place; `--json` reports `ok`, `fixed`, `warnings`,
  `errors`, and per-file diagnostics with stable rule names and `fixable`
  flags. Exit codes are `0` for clean, `1` for diagnostics, and `2` for usage
  errors. No new dependencies; the linter reuses the lexer, parser, compiler,
  and the new std-only JSON module.
- Added `turtly lsp [--stdio]`, a dependency-free Language Server Protocol
  server over stdio with `Content-Length` framing. It publishes compile and
  lint diagnostics on open, change, save, and close; answers completion, hover,
  signature help, definition (including relative imported module exports),
  references, prepareRename/rename, document symbols, document highlights,
  folding ranges, formatting, and code actions; and returns standard JSON-RPC
  errors for unknown methods and invalid parameters. Formatting trims trailing
  whitespace and adds a final newline; references, highlights, rename, and
  formatting work on the current document.
- Added `turtly dap [--stdio]`, a std-only Debug Adapter Protocol server over
  stdio. It supports launch with `program`, relative `cwd`, and `stopOnEntry`,
  source breakpoints, configurationDone, stepping (`next`, `stepIn`, `stepOut`,
  `continue`, `pause`), terminate and disconnect, stack traces, locals and
  globals scopes, expandable list/dictionary/record variables, expression
  evaluation in the paused frame, source lookup, and output events for stdout
  and stderr. Runtime errors emit output, `exited(1)`, and `terminated`;
  `attach` and unsupported requests return errors. VM debug hooks drive pause,
  breakpoints, frame locals, and global access without new dependencies.
- Added `--template console|library|app|game` to `turtly new`. Console remains
  the default scaffold; library, app, and game templates add starter source
  files, `turtly.toml`, a README with commands, and `tests/` files runnable
  with `turtly test .`. Unknown templates, missing values, and non-empty
  folders fail with exit code `2`.
- Added `turtly completions <bash|zsh|fish|powershell>` and `turtly man`. The
  completion scripts cover all commands and options, and the roff man page
  documents the command line. Both are std-only and return usage errors for
  unknown shells, options, or extra arguments.
- Added standalone `turtly-lsp` and `turtly-dap` binaries in `src/bin/` and
  `Cargo.toml`, sharing the `turtly lsp` and `turtly dap` handlers. The release
  workflow now builds `--bins`, publishes and checksums all three binaries per
  platform, checks glibc compatibility for each binary, records
  `linux-x86_64-lsp.sha256` and `linux-x86_64-dap.sha256` manifest keys, and
  lists `turtly,turtly-lsp,turtly-dap` as published binaries in the SBOM.
- Updated the unreleased VS Code/VSCodium extension to spawn `turtly lsp
  --stdio` through a dependency-free plain-JavaScript JSON-RPC client for
  completion, hover, signatures, definition, references, rename, highlights,
  symbols, folding, code actions, formatting, and diagnostics; added a `turtly`
  debugger type backed by `turtly dap --stdio`, a **Turtly: Restart Language
  Server** command, `onDebug` activation, and Node tests for LSP framing and a
  live server round trip. The extension version remains `0.2.2`.
- Added unreleased editor package skeletons: a Neovim Lua package registering
  `*.trtl` and starting `turtly lsp --stdio`, JetBrains plugin metadata with
  LSP4IJ setup notes, a Zed extension configuration and highlight queries
  pending a published tree-sitter grammar, and a Sublime Text syntax definition
  with LSP package settings.
- Updated documentation, specification section 20, limitations, roadmap,
  README, release notes, and tests for these tools. Runtime version remains
  `26.51.3`; no release was cut or version bumped.

## 26.51.3 — Comment closure errors

### Language

- Unclosed comments now report only that the comment must be closed with `//`.
  The error no longer suggests keeping the comment on one line, because comments
  remain closure-dependent: `//` opens a comment that stays open until the next
  `//`, even across many lines.

### Editor extension 0.2.2

- Updated the extension metadata and documentation for Turtly 26.51.3.
- Rebuilt the VSIX for extension 0.2.2; editor behavior is unchanged from
  0.2.1. The 0.2.2 VSIX is attached to the 26.51.3 release.

## 26.51.2 — Modules, data types, and standard library

### Language foundation

- Added module parsing and file loading for explicit exported top-level
  functions with relative paths, missing-module errors, and cycle detection.
- Added first-class top-level function values: functions can be assigned,
  passed, stored, and called through variables or dictionary entries.
- Added `try/catch` for runtime and host failures. The catch dictionary exposes
  `message`, `line`, `kind`, and `stack`; lexer, parser, compile, and
  unresolved-name errors are not catchable.
- Deferred nested functions and lexical closures with captured mutable
  variables.

### Data types and standard library

- Added real ordered mutable `list` values with 1-based and negative indexing,
  mutation, iteration, `add`, `insert`, `remove`, `pop`, `sort`, `sum`,
  `contains`, `count`, `find`, and `enumerate`.
- Added `record` declarations with positional constructors, mutable named
  fields, deep `const` freezing, and cycle-safe display and equality.
- Added `enum` declarations with namespaced values such as `Result.ok` and
  enum `match` patterns; match exhaustiveness is not checked.
- Added keyed dictionary `keys()` and `values()` returning lists;
  `enumerate()` returns `[index, item]` pair dictionaries for lists and
  positional dictionaries and `[key, value]` pairs for keyed dictionaries.
- Added text methods `split`, `join`, `trim`, `replace`, `starts_with`, and
  `ends_with`.
- Added numeric functions `sin`, `cos`, `tan`, `log`, `exp`, `clamp`, and
  `now`.
- Added deep `const` freezing for dictionaries, lists, and records and made
  list and record display and equality cycle-safe.
- Reserved list `map`, `filter`, and `reduce` methods validate a function
  argument and return a friendly runtime error until closures are implemented.

### Editor extension 0.2.1

- Extended syntax highlighting, snippets, completion, and hover documentation
  for lists, records, enums, modules, `try/catch`, the expanded standard
  library, and the new grammar keywords.
- Updated the extension helpers, language tests, package metadata, README, and
  changelog for the Phase 2 features.
- The 0.2.1 VSIX is attached to the 26.51.2 release; install that file if the
  Open VSX listing has not caught up.

### Remaining

- Lexical closures and nested functions with captured mutable variables.
- List `map`, `filter`, and `reduce` after closures are implemented.
- Text indexing, slicing, and formatting/interpolation.
- Numeric constants, formatting, and safe conversion rules.
- Date/time values, program arguments, environment access, and the remaining
  filesystem operations.
- Full module conformance and Phase 2 conformance suites.

## 26.51.1

16 December 2026

### Reliability

- Made dictionary display and equality cycle-safe, including self-referential
  dictionaries. Cyclic output uses `<cycle>` markers; depth guards stop
  extremely deep display and equality work with a friendly result instead of a
  Rust stack overflow.
- Added a Turtly call stack to runtime errors. Errors show the failing function
  frames and call sites, keep at most 20 frames, and report how many older
  frames were omitted.
- Audited panic paths in the lexer, parser, compiler, VM, CLI, filesystem
  helpers, and packaging code. Malformed input now becomes a friendly error
  instead of a Rust backtrace.
- Added deterministic robustness tests and `cargo-fuzz` targets for the lexer,
  parser, compiler, VM, filesystem path helpers, and Mach-O reader, plus a
  scheduled fuzzing workflow.
- Added malformed Mach-O and path/name tests to the packaging and filesystem
  suites.

### Release integrity

- The release workflow now verifies that the pushed tag, the checked-out
  commit, the `Cargo.toml` version, and the extension version agree before
  building anything.
- The release manifest records the full source commit as `commit=<sha>`.
  Existing 26.51 update clients ignore the new key.
- Added a CycloneDX SBOM generator in `tools/sbom.py` and publish the SBOM with
  every release.
- The release workflow signs `SHA256SUMS` with keyless Sigstore signing, verifies
  the signature, and publishes the signature and certificate with the release.
- Linux x86_64 builds are compiled twice and compared byte-for-byte. The
  workflow also fails if the Linux runtime needs a glibc newer than 2.35.
- Documented the historical `v26.51` provenance mismatch in
  `docs/limitations.md` and `docs/releases.md` instead of claiming the tag and
  every refreshed asset came from one commit. From 26.51.1 onward, tags are not
  moved or refreshed in place.

### Editor extension 0.2.0

- Added dependency-free completion for keywords, built-ins, methods, functions,
  parameters, and local variables, filtered by scope.
- Added hover help, signature help, go-to-definition, find references,
  scope-aware highlighting, rename validation, document symbols, and folding
  ranges.
- Added compile-time diagnostics from `turtly check` on a temporary copy of the
  current buffer, with a 300 ms debounce, cancellation, and stale-result
  protection.
- Added quick fixes for `colour` to `color` and a single comparison `=` to `==`,
  plus a **Turtly: Show Output** command and output channel.
- Made VSIX builds byte-for-byte reproducible by fixing ZIP timestamps and
  ordering, and added extension syntax checks, helper tests, and a rebuild
  comparison to `tests/vscode.rs`.
- Updated the extension package, README, development notes, changelog, builder,
  and VSIX tests for 0.2.0. The 0.2.0 VSIX is attached to the release; install
  that file if the Open VSX listing has not caught up.

### Governance and documentation

- Added `docs/limitations.md`, `docs/versioning.md`, and `docs/releases.md` with
  scope, support, deprecation, release-integrity, reproducible-build, SBOM,
  signing and installer-release guidance.
- Added `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, issue templates,
  and a pull request template.
- Allowed only those three standard governance Markdown filenames to use
  uppercase; every other Markdown filename remains lowercase.
- Rewrote `tutorial.md` as a sequential 15-chapter beginner course and reduced
  `documentation.md` to a command, project, editor, export, API, and index
  reference so it no longer duplicates the tutorial or the specification.
- Kept public release documentation and installer links in GitHub.
- Shortened the README into a landing page with accurate 26.51.1 scope and
  links to limitations, contributing, and security.
- Added the ordered plan from 26.51 to 1.0 in `roadmap.md`.
- Bumped the runtime version to 26.51.1.

## 26.51

15 December 2026

### Self-update

- Added `turtly --update` (and the `turtly update` alias). It reads the newest
  release manifest from GitHub, compares versions, downloads the asset for the
  current platform, checks its SHA-256 value, and replaces the running
  executable in place.
- An up-to-date install reports the current version and the release page instead
  of downloading anything.
- A missing manifest, unsupported platform, download error, or checksum mismatch
  leaves the installed executable untouched and prints a friendly message.
- Added the manifest parser, platform selection, download helpers, checksum
  verification, and executable replacement in `src/update.rs`, with tests for
  parsing, version comparison, and SHA-256.
- The temporary download is written next to the executable and removed if any
  step fails. Windows keeps a backup until the new executable is in place.

### Installer

- Rebuilt the installer as one universal program for every Turtly release. It
  no longer embeds a runtime or a fixed version number.
- On launch, the installer fetches the newest release manifest and verifies
  every download against its published SHA-256 value.
- Redesigned the native GUI with a dark palette, clearer cards, progress
  feedback, a live log, and a layout that fits the default window.
- The existing-install screen now shows the installed version and install
  folder, and offers **Repair/Update**, **Uninstall**, and **Cancel**.
- **Repair/Update** restores the runtime, editor extension, desktop integration,
  and the selected Rust and PATH options. **Uninstall** removes the executable,
  Turtly user data, and Linux desktop integration, and leaves the editor
  extension in place because the editor owns that package.
- Added silent repair/update and uninstall flows. `--silent` updates an existing
  install or creates a new one; `--silent --uninstall` removes it.
- Added a hidden `--preview` switch for checking each screen without changing
  files.
- The installer still needs no administrator password, still asks before adding
  Turtly to the Windows user `PATH` (default yes), and still offers Rust as an
  optional development tool.
- Universal installers use stable filenames:
  `Turtly-Installer-linux-x86_64.tar.gz`,
  `Turtly-Installer-windows-x86_64.exe`,
  `Turtly-Installer-macos-arm64.tar.gz`, and
  `Turtly-Installer-macos-x86_64.tar.gz`.

### Release pipeline

- Replaced the version-pinned installer workflow with a release workflow that
  builds the runtime for Linux x86_64, Windows x86_64, macOS Apple Silicon, and
  macOS Intel, builds the editor VSIX, writes `turtly-manifest.txt`, and
  publishes `SHA256SUMS`.
- The manifest records the Turtly version, extension version, release page, and
  each platform's filename and SHA-256 value.
- The release workflow carries the universal installer assets forward from the
  newest earlier release, fails if any of the four is missing, and records their
  hashes. These are separate-project builds, not outputs of this repository, and
  the release notes distinguish them from the binaries built from the tag.
- Linux release builds run on Ubuntu 22.04 and fail if the runtime needs a glibc
  newer than 2.35.

### Language and editor

- Positions in lists and dictionaries are 1-based. Negative positions count from
  the end, and `find` returns a 1-based position or `-1`.
- `range(start, stop)` now includes both ends.
- Added `const path` values and directory-scoped file methods:
  `folder.list()`, `folder.file.create()`, `folder.file.trash()`,
  `file.read()`, and `file.write()`.
- Exported apps opt into file access with the `filesystem` permission; custom
  hosts deny it by default.
- Extension 0.1.3 highlights the path methods and adds snippets for them, and
  its VSIX uses the standard asset metadata and normalized icon path required by
  Open VSX.
- Extension 0.1.3 is published on Open VSX as `ennouhiadam.turtly`.

### Repository and documentation

- Kept the runtime and tooling public under the MIT License. Installer builds
  and installer-specific automation remain outside this repository.
- Installer-specific build and test automation remains outside core runtime CI.
- Documented `turtly --update`, the universal installer, the release manifest,
  and checksum verification.
- Added this changelog.

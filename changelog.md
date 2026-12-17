# Changelog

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

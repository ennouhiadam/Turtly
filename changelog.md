# Changelog

## Unreleased

- Added `roadmap.md`, the ordered plan from 26.51 to 1.0.
- Shortened the README into a landing page with a single install link.
- Shortened the editor extension README and description for Open VSX.
- Bumped the extension to 0.1.4 and published it on Open VSX as
  `ennouhiadam.turtly`.
- Moved extension build and publish instructions to
  `editors/vscode/development.md`.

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
- The release workflow carries forward the universal installer assets when they
  are available, so `releases/latest/download` stays usable.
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

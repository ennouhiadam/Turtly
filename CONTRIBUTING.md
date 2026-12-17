# Contributing to Turtly

Turtly is a small language and toolchain for learning and small desktop
programs. Contributions are welcome: bug reports, documentation fixes,
language tests, editor support, and focused implementation changes. Please open
an issue or discussion before a large change so scope can be agreed first.

## Ground rules

- Be respectful and follow [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).
- Report security issues privately as described in [SECURITY.md](SECURITY.md),
  not in a public issue.
- This repository is MIT licensed. By contributing, you agree your changes are
  provided under the same license. Do not add code or assets you cannot license
  under MIT.
- The desktop installer is distributed separately and is not source code in
  this repository. Do not add its code, secrets, or configuration here.
- Follow the current roadmap scope in [roadmap.md](roadmap.md), including the
  remaining Milestone 2 checklist; ask before starting work planned for a later
  milestone.

## Development setup

Install Rust 1.82 or newer (the project is developed and tested with current
stable, currently 1.100.1), Python 3 for extension and SBOM tooling, and Node.js
for the extension helper tests. Linux packaging tests also use
`squashfs-tools` and optionally `nfpm`. No third-party Rust crates are used by
the runtime.

```sh
cargo build
cargo test
python3 editors/vscode/build_vsix.py
```

The VS Code / VSCodium extension is in `editors/vscode`. Its source and tests
use only Node.js built-ins and Python's standard library; build instructions
and settings are in [editors/vscode/development.md](editors/vscode/development.md).

## Checks before opening a pull request

Run all of these and fix every failure:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
python3 editors/vscode/test/grammar_test.py
node editors/vscode/test/language_test.js
```

`cargo test` includes:

- `tests/language.rs` for language and VM behavior;
- `tests/examples.rs` for every example program;
- `tests/docs.rs`, which compiles, runs, and checks output for every `turtly`
  code block in every Markdown file in the repository;
- `tests/packaging.rs` for payloads, archives, permissions, and formats;
- `tests/robustness.rs` for deterministic malformed-input fuzz tests;
- `tests/vscode.rs` for grammar coverage, extension helper tests, syntax
  checks, and a reproducible VSIX build;
- `tests/repository_hygiene.rs` for comment and filename rules and full-history
  privacy checks.

## Repository style

- Source files contain no comments: Rust, Turtly, Python, shell, YAML, TOML,
  XML, Batch, and registry files are checked by the hygiene test. Explain
  intent with names, small functions, tests, and documentation instead.
  Documentation Markdown must not contain comments inside `turtly` or `rust`
  code blocks.
- Markdown filenames are lowercase. The only exceptions are the standard
  governance files `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, and `SECURITY.md`.
  Use lowercase names for issue templates, pull request templates, and other
  documentation.
- Markdown files may contain `turtly` code blocks only when they compile, run,
  and print something using the test inputs `["Turtly", "42", "yes"]`. Use
  `text` or `sh` blocks for output, error displays, and instructions.
- Never commit secrets, private keys, personal access tokens, private paths, or
  personal email addresses. The hygiene test scans the full Git history, so
  removing a file in a later commit is not enough; tell a maintainer first if
  something sensitive is committed.
- Keep public claims aligned with tests and [docs/limitations.md](docs/limitations.md).
  Do not describe the app layer design preview as shipped.

## What a feature change needs

Every language or user-visible feature change should include:

1. A specification update in [docs/spec.md](docs/spec.md) when behavior changes.
2. Tests in the appropriate test file, including error paths and limits.
3. Documentation updates: the [tutorial](tutorial.md) if learners need it and
   [documentation.md](documentation.md) for reference changes.
4. A [changelog.md](changelog.md) entry under the next version or Unreleased.
5. A friendly diagnostic for invalid input rather than a panic or Rust
   backtrace. Run or extend the robustness tests when touching parsing,
   compilation, value display, equality, filesystem helpers, or packaging.
6. Updates to editor helpers in `editors/vscode/language.js` and its tests if
   the language adds keywords, built-ins, methods, or syntax.

## Commit and pull request guidance

- Keep commits focused and use clear messages in the imperative mood, such as
  `Fix cyclic dictionary equality crash`.
- Describe the problem, the change, and the checks run in the pull request
  template.
- Update generated files only when the source changed; do not commit build
  artifacts, `dist/`, `target/`, fuzz corpora, or VSIX files.
- If a change affects releases, packaging, or the release manifest, update
  [docs/releases.md](docs/releases.md) and explain the impact in the pull
  request.

## Reporting bugs

Use the bug report template and include your Turtly version, operating system,
a minimal `.trtl` program or command, expected behavior, and observed output.
Never include secrets or personal data in reports.

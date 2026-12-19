# Known limitations and honest claims

Turtly 26.51.3 is a console language and toolchain written in Rust. This page
lists what is deliberately not part of the release, what is still a design
preview, and where each public claim is checked. If a page ever disagrees with
the tests or [spec.md](spec.md), treat it as a documentation bug and report it.

## Scope of 26.51.3

Shipped and tested:

- the Turtly language, lexer, parser, compiler, bytecode VM, friendly errors,
  runtime call stacks, and cycle-safe dictionary, list, and record display and
  equality;
- modules with relative imports and explicit top-level function exports,
  first-class top-level function values, and recoverable `try/catch` errors;
- real ordered mutable `list` values, `record` declarations, `enum`
  declarations, and enum `match` patterns;
- text methods `split`, `join`, `trim`, `replace`, `starts_with`, and
  `ends_with`, plus numeric functions `sin`, `cos`, `tan`, `log`, `exp`,
  `clamp`, and `now`;
- the command line: `run`, `check` (including `--json`), `test`, `lint`, `lsp`,
  `dap`, `repl`, `new` with `console`/`library`/`app`/`game` templates,
  `completions`, `man`, `install`, `export`, `info`, `--update`, `--version`,
  and `--help`;
- the `turtly test` runner with zero-argument `test_...` discovery, `--filter`,
  `before_each`/`after_each` hooks, `assert`/`assert_eq`, fresh top-level setup
  per test, failure output capture, and per-file instruction coverage;
- a stdio debug adapter (`turtly dap`) with launch, breakpoints, stepping,
  pause, call stack, locals and globals scopes, expandable variables,
  expression evaluation, and source lookup;
- shell completions for bash, zsh, fish, and PowerShell, a roff man page, and
  reusable `turtly-lsp` and `turtly-dap` binaries;
- exports as an app binary, ZIP, tar.gz, AppImage, deb, rpm, and AUR recipe;
- a narrow permission model for `console`, `input`, and `filesystem`;
- the VS Code / VSCodium extension with highlighting, snippets,
  language-server features, diagnostics, and debug adapter integration, plus
  Neovim, JetBrains, Zed, and Sublime package skeletons;
- Linux x86_64, Windows x86_64, macOS arm64, and macOS x86_64 builds.

Not shipped in 26.51.3:

- no windowed runtime, GPU windows, visual app builder, styling engine, or
  local save API; [app_syntax.md](app_syntax.md) is a design preview and its
  syntax is not accepted by the current compiler;
- only top-level functions can be exported from modules; package registries and
  module namespaces are not available;
- nested functions, lexical closures, and captured mutable variables are not
  implemented; list `map`, `filter`, and `reduce` are reserved and return a
  friendly runtime error until closures exist;
- no text indexing, slicing, or formatting/interpolation; no date/time values
  beyond the `now()` Unix-seconds number, program arguments, environment
  access, or numeric constants and formatting rules;
- `try/catch` catches runtime and host failures; lexer, parser, compile, and
  unresolved-name errors cannot be caught;
- no classes, inheritance, tuple, or set types, and no stable package format;
- the REPL (`turtly repl`), machine-readable checks (`turtly check --json`),
  the test runner (`turtly test`), the linter (`turtly lint`), the stdio
  language server (`turtly lsp`), and the stdio debug adapter (`turtly dap`)
  exist; there is no general formatter yet;
- no network, process spawning, environment access, clipboard access, or
  threads in programs;
- the desktop installer is distributed separately and is not source code in
  this repository.

## Language and runtime limits

- A program may be split across files with relative `import` statements and
  explicitly exported top-level functions. Top-level functions are first-class
  values and may be stored or passed. Nested functions and lexical closures are
  not implemented, so functions cannot capture local variables.
- Dictionaries, lists, records, and enums are distinct value types. Positional
  and keyed dictionaries cover ordered items and keyed lookup, lists are
  ordered mutable collections, records have named fields, and enums have named
  cases. There is no tuple, set, class, or inheritance type.
- Text is immutable and has no indexing or slicing. Repeated concatenation
  copies the growing text and is slower than Python, Lua, QuickJS, and Node.js
  in the published text benchmark. Repetition is limited to 64 MiB.
- Whole numbers are signed 64-bit integers. Overflow is a friendly error that
  suggests `float(...)`; there are no big integers or decimal types.
- The parser allows at most 400 nested levels. Calls nest at most 1000 deep. A
  dictionary or list holds at most 10,000,000 items. Output accepts at most 255
  values. Rounding precision is at most 1000.
- Lookups of missing keys, out-of-range positions, division by zero, and
  uninitialised variables are runtime errors, not `null`. `suppress` catches
  runtime and unresolved-name failures one statement at a time, or for a whole
  function or main program with `suppress();`; it never hides syntax or lexer
  errors. `try/catch` catches runtime and host failures, not compile errors.
- Cyclic dictionaries, lists, and records are displayed with `<cycle>` markers
  and compared with cycle detection. Display stops at depth 64 and equality
  stops at depth 256, so extremely deep or cyclic structures may display
  `[...]` or compare unequal rather than crash. There is no garbage collector
  for unreachable cyclic collections, although programs run once and exit.
- `random` is seeded from the clock and process and is suitable for games and
  examples, not passwords, tokens, or security decisions.
- `sleep` blocks the single console thread. Long sleeps do not release the
  terminal and are not a timer or animation loop.
- `turtly test` reports per-file instruction coverage, not branch coverage, and
  runs tests sequentially. Top-level setup is re-run for every test so state
  stays isolated; there are no fixtures, mocks, or test grouping beyond name
  filters.
- `turtly lint` is a single-pass static check, not a type checker: unused-code
  rules are name-based, `unreachable-code` reports only the first statement
  after a block terminator, and only `unused-import` has an automatic fix.
  Diagnostic columns are not filled except for compiler errors.
- `turtly lsp` formatting only trims trailing whitespace and adds a final
  newline; it does not re-indent. References and rename match identifier text in
  the current document rather than resolving every scope, definition follows
  same-document declarations and relative imported function exports, and there
  is no workspace-wide index, semantic highlighting, or inlay hint support yet.
- `turtly dap` runs the whole program from the start; it cannot attach to a
  process, restart on the fly, evaluate conditional or hit-count breakpoints,
  set variables, or step backwards. Locals are shown for the selected paused
  frame, and `input()` returns no value while debugging.
- The editor packages are at different maturity levels: the VS Code extension
  is built and tested, the Neovim package is a Lua setup module, the JetBrains
  directory is metadata plus LSP4IJ instructions rather than a built plugin,
  and Zed needs a published tree-sitter grammar before distribution. Only the
  Sublime syntax definition is standalone; its language server support comes
  from the separate LSP package.
- `turtly new` scaffolds starter templates, not a dependency manager; package
  installation, lockfiles, and registries remain out of scope until later
  milestones.

## Files and permissions

- Filesystem access is opt-in with the `filesystem` permission. A program with
  that permission can read and write anything the user running it can access.
  The path methods narrow common mistakes but are not a security sandbox.
- The path methods are deliberately small: `list`, `file.create`, `file.trash`,
  `read`, and `write`. There is no append, folder creation, rename, copy,
  permanent delete, recursive walk, metadata, or permission change.
- `file.trash` moves one regular file to the system trash; it does not delete
  folders. Reading refuses folders, invalid UTF-8, and files over 64 MiB.
- Export permissions cover `console`, `input`, and `filesystem` only. An
  exported app always has a console and never gains a hidden ability.
- See [safety.md](safety.md) for the host boundary and the threat model.

## Editor, packaging, and platform limits

- The editor extension talks to `turtly lsp --stdio` for completion, hover,
  signatures, navigation, rename, highlights, symbols, folding, formatting,
  code actions, and diagnostics, and to `turtly dap --stdio` for debugging.
  Diagnostics publish compile and lint findings; runtime errors appear as
  debug output or in the terminal. Unreleased tooling requires a Turtly build
  with `turtly lsp` and `turtly dap`.
- Language-server features are single-document: completion, hover, signatures,
  definition, references, rename, symbols, highlights, folding, formatting,
  and code actions do not replace the compiler. Rename only accepts valid
  non-reserved names, and quick fixes cover unused import removal, `colour` to
  `color`, and a single comparison `=` to `==`.
- The debug adapter handles one program on one thread and expands values by
  index or key; it does not support attach, restart, conditional breakpoints,
  variable mutation, or reverse stepping.
- Other editor packages are skeletons: Neovim starts the language server from
  Lua, JetBrains ships plugin metadata and LSP4IJ setup notes, Zed records a
  language configuration but needs a published tree-sitter grammar, and Sublime
  includes syntax highlighting plus LSP package settings.
- Exported apps on Windows are unsigned, and macOS builds are ad-hoc signed by
  default unless `--sign` supplies a Developer ID. Gatekeeper and SmartScreen
  warnings are expected. Ad-hoc signing is not notarization.
- Linux release builds require glibc 2.35 or newer and are tested on Ubuntu
  22.04 runners. AppImage export requires `mksquashfs`; rpm export requires
  `nfpm`. AUR export produces recipe folders, not published packages.
- `turtly --update` replaces only the runtime executable after verifying the
  release manifest and SHA-256 value. It does not update the editor extension,
  desktop integration, or optional Rust setup; the separate installer's
  Repair/Update flow handles those.
- Exported apps do not have an automatic update mechanism.

## Benchmark scope

The numbers in [bench/results.md](../bench/results.md) were measured on one
development laptop on 11 December 2026 with Turtly 26.50. They are a
reproducible comparison, not a promise for every machine or for 26.51.3. Turtly
wins recursion, loops, and startup against the tested interpreters, is close on
collections, and loses on repeated text concatenation and to Node.js on
compute-heavy cases. Report the machine, runtime versions, and command when
quoting them.

## Release provenance and fuzzing

- Historical exception: the `v26.51` tag points to commit `2dd3876`, while the
  0.1.3 extension packaging fix was committed later as `c2458e4` and refreshed
  into the published release assets without moving the tag. The published
  `SHA256SUMS` and manifest match the refreshed files, but those files do not
  all come from the tagged commit. This is recorded rather than hidden. From
  26.51.2 onward the release workflow verifies that the tag points to the exact
  built commit, checks the tag against `Cargo.toml`, records the commit in the
  manifest and SBOM, and signs `SHA256SUMS`. See [releases.md](releases.md).
- The scheduled fuzz workflow runs libFuzzer targets for the lexer, parser,
  compiler, VM, filesystem helpers, and Mach-O reader for a bounded time each
  week. CI also runs deterministic pseudo-random robustness tests on every
  platform. Fuzzing reduces risk; it cannot prove the absence of bugs.
- Linux x86_64 release builds are rebuilt in the release workflow and compared
  byte-for-byte. Other platform builds use the same release profile and source,
  but runner and toolchain differences can change bytes. Always verify
  `SHA256SUMS` and its signature before installing.

## Claims and evidence

| Claim | Evidence |
| --- | --- |
| Language rules match implementation | [spec.md](spec.md), `tests/language.rs`, `tests/docs.rs` |
| Malformed input does not panic | `tests/robustness.rs`, fuzz targets, `fuzz/` workflow |
| Exports and payloads work | `tests/packaging.rs`, Linux packaging smoke tests in CI |
| No third-party runtime crates | `Cargo.toml`, generated SBOM, release workflow |
| Editor features work | `editors/vscode/test/language_test.js`, `tests/vscode.rs`, `tests/editors.rs` |
| Test discovery, hooks, and assertions work | `documentation.md`, `tests/cli.rs` |
| Lint rules, JSON output, and fixes work | `documentation.md`, `tests/cli.rs` |
| Language server protocol features work | `documentation.md`, `tests/lsp.rs`, `editors/vscode/test/lsp_test.js` |
| Debug adapter protocol features work | `documentation.md`, `tests/dap.rs` |
| Templates, completions, and man page work | `documentation.md`, `tests/packaging.rs`, `tests/cli.rs` |
| Benchmarks are reproducible | [bench/readme.md](../bench/readme.md), [bench/results.md](../bench/results.md) |
| Release integrity | [releases.md](releases.md), `.github/workflows/release.yml` |
| Versioning and support | [versioning.md](versioning.md) |
| Permissions and host boundary | [safety.md](safety.md), `tests/packaging.rs` |

The Open VSX listing is maintained separately from the GitHub release. If the
latest extension publication is delayed, install the VSIX attached to the
release or build it from `editors/vscode`; the extension changelog records what
was published.

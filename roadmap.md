# Turtly Roadmap

This is the ordered plan from Turtly 26.51 to Turtly 1.0. It is scope-based, not
date-based: a milestone ships when its exit criteria pass, not when a calendar
says so.

## What “complete” means

Turtly 1.0 should let someone:

- install Turtly and the editor support on a supported desktop;
- write a multi-file program with tests and recoverable errors;
- get completion, diagnostics, formatting, and debugging in the editor;
- build a windowed app with accessible widgets and local save data;
- package, sign, install, update, and roll back that app;
- find documentation, examples, and a support policy without guessing.

Turtly is a language for learning and small desktop apps. “Complete” does not
mean “a general-purpose replacement for Python or JavaScript.”

## How we work

- One milestone at a time. Do not start the next milestone until the current
  exit criteria pass.
- Every feature needs four things before it is done: a specification update,
  tests, documentation, and a changelog entry.
- Bugs, security issues, and broken releases jump the queue.
- Each milestone ends with a release, a short retrospective, and updated
  documentation.
- Version numbers are assigned when a milestone’s scope is locked. The numbers
  below are targets, not promises.

## Milestones at a glance

| # | Milestone | Outcome | Size | Depends on |
| --- | --- | --- | --- | --- |
| 0 | Trustworthy 26.x | No known crash; honest, reproducible releases | S | — |
| 1 | Language foundation | Modules, closures, and recoverable errors | L | 0 |
| 2 | Data and standard library | Lists, records, enums, and a useful stdlib | L | 1 |
| 3 | Developer tooling | Edit, run, test, format, and debug in the editor | L | 1, 2 |
| 4 | App layer MVP | One real window, core widgets, save data, accessibility | XL | 2, 3 |
| 5 | App layer complete | Full widget set, media, network-gated extras, audits | XL | 4 |
| 6 | Distribution | Signed installers, package channels, safe updates | L | 4 |
| 7 | Ecosystem and 1.0 | Packages, docs site, governance, security review | L | 1–6 |

---

## Milestone 0 — Trustworthy 26.x

**Goal:** make the current release safe to recommend. No new language features.

Completed in 26.51.2. The deterministic robustness suite runs on every CI build;
the scheduled fuzz workflow runs the libFuzzer targets on its weekly cadence.

- [x] Fix the self-referential dictionary crash:
      `dict d = []; d.add(d); output.nl(d);` must produce a friendly error, not a
      Rust stack overflow. Add cycle-safe display/equality or a depth guard.
- [x] Add a Turtly call stack to runtime errors: function names and call sites,
      not just the failing line.
- [x] Add fuzz targets for the lexer, parser, compiler, VM, filesystem paths, and
      Mach-O reader. Run them in CI on a schedule.
- [x] Audit every panic path. Internal failures must become friendly errors; no
      Rust backtraces in normal use.
- [x] Write `docs/limitations.md` and make every public claim link to tested
      behaviour.
- [x] Fix release provenance: the tag must match the source used for every
      published asset. Document or eliminate the current `v26.51` mismatch.
- [x] Sign release checksums, publish an SBOM, and document reproducible builds.
- [x] Add a versioning, support, and deprecation policy.
- [x] Keep installer releases under the separate installer project and its own checklist.
- [x] Add `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, and issue/PR
      templates.

**Done when:** no known reproducible crash remains, fuzzing is green, the tag
and assets match, and a new contributor can find the rules.

---

## Milestone 1 — Language foundation

**Goal:** a program larger than one file should not need hacks.

- [x] Write and review one language RFC covering modules, closures, and
      recoverable errors.
- [x] Add modules and imports: explicit exports, relative paths, cycle errors,
      and multi-file projects.
- [x] Add first-class top-level function values, passing functions to functions,
      and storing them in collections.
- [ ] Add lexical closures and nested functions with captured mutable variables.
- [x] Add recoverable `try`/`catch` errors with message, line, kind, and stack.
- [ ] Add a conformance suite for the new syntax and semantics.
- [x] Update the specification and tutorial for every change.

**Done when:** a multi-file program can be split into libraries, pass functions
around, and recover from errors without restarting the process.

---

## Milestone 2 — Data and standard library

**Goal:** ordinary programs should not need hand-written helpers for everyday
data.

- [x] Decide the collection model: add a real ordered `list` type and keep
      `dict` for keyed data, with 26.x dictionary compatibility.
- [x] Add records and enums with pattern matching. Classes and inheritance remain
      out of scope.
- [x] Add text library methods: `split`, `join`, `trim`, `replace`,
      `starts_with`, and `ends_with`.
- [ ] Add text indexing, slicing, and formatting/interpolation.
- [x] Add list and dictionary library methods: `sort`, `sum`, `keys`, `values`,
      and `enumerate`.
- [ ] Add list `map`, `filter`, and `reduce` after closures are implemented.
- [x] Add numeric functions: `sin`, `cos`, `tan`, `log`, `exp`, `clamp`, and
      `now`.
- [ ] Add numeric constants, formatting, and safe conversion rules. Decide
      whether big integers or decimals belong in 1.0.
- [ ] Add date/time, program arguments, and environment access.
- [ ] Add the rest of the filesystem operations: append, mkdir, rename, copy,
      permanent delete, and metadata, each behind an explicit permission where
      needed.
- [ ] Add a conformance suite for every Phase 2 feature and update the
      specification for every feature.

**Done when:** a roughly 1,000-line program can model real data with lists,
records, enums, text, dates, and files without external libraries.

---

## Milestone 3 — Developer tooling

**Goal:** the edit–run–test–debug loop works without leaving the editor.

- [x] `turtly repl` with history, multiline input, and expression evaluation.
- [ ] `turtly fmt`: stable, idempotent formatter with a configuration file.
- [x] `turtly lint`: warnings, fixes, and a documented rule set.
- [x] `turtly test`: assertions, test discovery, filters, setup/teardown, and
      coverage output.
- [x] Language server: diagnostics, completion, hover, signature help,
      go-to-definition, find references, rename, formatting, and code actions.
- [x] Debug adapter: breakpoints, stepping, variables, call stack, watches, and
      expression evaluation.
- [x] Editor support: VS Code/VSCodium migrated to the language server and
      debugger, plus Neovim, JetBrains, Zed, and Sublime packages and notes.
- [x] `turtly new` templates for console programs, libraries, apps, and games.
- [x] Machine-readable CLI output (`--json`): `turtly check --json` and
      `turtly lint --json` are done; shell completions and a man page are done.
- [x] Publish the language server and debug adapter as reusable binaries.

**Done when:** a user can write, run, test, format, and debug a program without
opening a terminal or reading source to find an error.

Status: the debug adapter, editor packages, templates, completions, man page,
and reusable binaries are implemented on the supervised branch and remain
unreleased; the optional `turtly fmt` item remains deferred.

---

## Milestone 4 — App layer MVP

**Goal:** ship the core app layer, not the full widget catalogue.

- [ ] Compile the MVP subset of `docs/app_syntax.md`: one window, pages, core
      layouts, core widgets, styles, state, and events.
- [ ] Build the host: one window, one event loop, high-DPI scaling, keyboard
      navigation, focus rings, screen-reader labels, RTL text, and reduced
      motion.
- [ ] Add the `gui` permission and the one-window limiter.
- [ ] Add app-scoped save/load with atomic writes, versioning, migration, and
      recovery.
- [ ] Ship the core widgets: text, button, input, checkbox, radio, dropdown,
      slider, progress, image, row, column, grid, scroll, tabs, dialog, and
      popup.
- [ ] Add GUI error paths such as `window app > page home > button start`.
- [ ] Test parser, compiler, layout, accessibility, and platform behaviour.
- [ ] Build example apps: todo, notes, calculator, and one small game.

**Done when:** a real app can be built, packaged, and used with a keyboard and a
screen reader on Linux, macOS, and Windows.

---

## Milestone 5 — App layer complete

**Goal:** finish the design in `docs/app_syntax.md`.

- [ ] Add charts, circle charts, blur, audio players, custom maps, signatures,
      and freeform drawing.
- [ ] Add optional widgets: video, YouTube, PDF, static/live maps, and place
      picker, each gated by `network` and/or `storage`.
- [ ] Add states, animations, components, `yield`, themes, custom fonts, and
      mixed-direction text.
- [ ] Add `audio`, `storage`, and `network` permissions with host mediation and
      clear denial messages.
- [ ] Audit accessibility, high contrast, reduced motion, and RTL on every
      widget.
- [ ] Package app assets, icons, and signed/notarized builds.
- [ ] Complete the widget reference and platform parity tests.

**Done when:** the widget reference is complete, every widget has an
accessibility test, and the same app behaves the same on all supported
platforms.

---

## Milestone 6 — Distribution

**Goal:** install, update, and recover without guessing.

- [ ] Build Linux x86_64 and arm64 (glibc and musl), Windows x86_64 and arm64,
      and macOS arm64 and x86_64.
- [ ] Add cross-compilation or a native CI matrix for every target.
- [ ] Sign and notarize installers and exported apps; document SmartScreen and
      Gatekeeper behaviour.
- [ ] Publish official channels: Homebrew, winget, apt/rpm repositories, AUR,
      Snap, and Flatpak. Choose the subset that can be maintained.
- [ ] Add stable/beta update channels, pinned versions, rollback, and a fully
      offline installer.
- [ ] Add opt-in crash reporting with a privacy policy.
- [ ] Publish SBOMs, provenance attestations, and signed checksums.
- [ ] Test install, upgrade, downgrade, repair, and uninstall on every platform.

**Done when:** one command installs, updates, and rolls back Turtly on every
supported platform, and every artifact is signed.

---

## Milestone 7 — Ecosystem and 1.0

**Goal:** make Turtly maintainable by more than one person.

- [ ] Ship a package registry for Turtly libraries with `turtly add`, a
      lockfile, semantic versioning, and checksum verification.
- [ ] Build a documentation site with search, API reference, cookbook,
      migration guides, and translations.
- [ ] Adopt governance: maintainer roles, an RFC process, a release cadence, and
      a support/deprecation policy.
- [ ] Add issue/PR templates, good-first-issues, a showcase, and a support
      rotation.
- [ ] Add performance benchmarks and regression gates to CI.
- [ ] Run a security review, an accessibility audit, and a full cross-platform
      QA pass.
- [ ] Publish the 1.0 specification and compatibility promise.

**Done when:** an external contributor can land a feature without private
context, a security report has a documented path, and 1.0 passes the release
audit.

---

## Not building for 1.0

These are deliberate boundaries, not forgotten features:

- a general-purpose HTML, CSS, or JavaScript runtime;
- arbitrary native plugins, FFI, or shared libraries;
- a database, query engine, or multi-user backend;
- mobile and web targets (revisit after 1.0);
- the Visual Studio Marketplace before Open VSX is solid;
- user-level threads; apps get one event loop;
- a package registry before modules and versions are stable.

## Immediate queue

1. Add lexical closures and nested functions with captured mutable variables.
2. Add list `map`, `filter`, and `reduce` on top of closures.
3. Add text indexing, slicing, and formatting/interpolation.
4. Complete numeric constants, formatting, and safe conversion rules.
5. Add date/time, program arguments, and environment access.
6. Add the remaining permission-gated filesystem operations.
7. Build the conformance suite for modules, collections, records, enums, and
   the standard library.
8. Build the REPL, formatter, linter, test runner, language server, and debug
   adapter.

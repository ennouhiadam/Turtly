# Design decisions

This document records the architecture, dependency, packaging, and release
decisions that shape Turtly. Each decision states the choice and the reason, so
future changes can be judged against the original intent.

## 1. Stable Rust, one library and one binary

Turtly uses stable Rust and the edition and minimum version declared in
`Cargo.toml`. The crate is both a library (`turtly`) and a binary (`turtly`).
The library exposes the compiler, VM, host trait, values, and packaging helpers
so tests and other front ends can embed the language.

## 2. No third-party Rust crates

The runtime has no dependencies. The lexer, parser, compiler, bytecode VM,
value model, error type, CRC32, SHA-256, tar writer, ar writer, ZIP writer,
stored-block gzip writer, desktop metadata, embedded payload, and test helpers
are implemented with the Rust standard library.

Reasons:

- A friendly language should be easy to audit and build offline.
- Dependency drift and supply-chain risk stay out of the runtime.
- The binary remains small and portable.
- Implementing the formats used here is practical and keeps behaviour
  consistent across operating systems.

Tools outside the Rust build are allowed where a format is too large or
platform-specific to implement reasonably. Every such tool is listed below.

## 3. Bytecode VM, not a tree walker

Source is compiled to bytecode before execution. The VM uses a value stack,
heap-allocated call frames, inline dispatch for hot instructions, and
superinstructions for common sequences. Turtly recursion does not use the Rust
call stack. The parser is recursive descent, protected by a depth limit of 400.

Reasons:

- Predictable execution and clear separation between syntax and runtime.
- Better performance than walking the tree for every operation.
- Friendly runtime errors can point at the bytecode instruction's source line.
- A fixed bytecode interface leaves room for new front ends.

## 4. All program I/O goes through Host

The VM writes output, reads input, and reports suppressed errors only through
the `Host` trait. The command line supplies `StdioHost`; tests supply
`InMemoryHost`; desktop and game hosts can supply their own implementation.

Reasons:

- Testability without global process state.
- One place to enforce permissions.
- Portable front ends for terminal, desktop, and embedded apps.
- Safety review can focus on a small boundary.

## 5. Permissions are explicit and minimal

Current permissions are `console` and `input`. Export always grants `console`
because the runtime is a console program. `--no-input` removes input
permission. A denied operation produces a friendly runtime error.

No permission grants process control, filesystem deletion, network access, or
the ability to close or change another process. A new permission requires a
design and a separate decision.

## 6. Round modes are near and cut

The original `[positive:n]` and `[negative:n]` names were misleading. They were
replaced by:

- `[near:n]`, round to the nearest value with `n` decimal places;
- `[cut:n]`, drop digits after `n` decimal places toward zero.

`round(x)` remains nearest-whole-number rounding with halves away from zero.
`cut` preserves the shortest correct decimal form, so `0.29[cut:2]` is `0.29`
and `2.00[cut:2]` displays as `2`.

## 7. One collection type

Dictionaries are the only collection type. They use square brackets, support
nesting, negative indexes, `add`, `remove`, and item assignment. There are no
tuples, sets, or brace literals. This keeps the language small and the error
messages direct.

Dictionary names are plain. `dict fruits = [...]` declares `fruits`, and the
name is used directly for reading, indexing, adding, and removing.

## 8. Databases are out of scope

Database features are not part of Turtly. A database may become a separate
product later. Turtly keeps only the app-scoped local save design described in
`docs/app_syntax.md`.

## 9. No comments in committed source

Every committed Rust, Turtly, example, script, YAML, TOML, XML, desktop,
registry, batch, and generated recipe file is comment-free. The rule also
covers documentation code samples. Shebang lines are allowed in executable
scripts.

Reasons:

- The repository is intended to be publishable at any time.
- Generated catalogues and tutorials can present clean source.
- The hygiene test and git hooks make the rule mechanical instead of relying on
  review.

The language still supports comments for users. The rule applies to this
repository's files, not to programs written by Turtly users.

## 10. Friendly errors, never raw panics

Language errors use one error type with a kind, line, message, and source line.
The CLI prints a short `Oops!` message and an exit code. Internal invariants are
still checked in Rust, but user-facing paths convert failures into friendly
errors. Limits on call depth, parse depth, dictionary size, and text repetition
prevent common runaway cases.

## 11. Packaging written in Rust where practical

The following formats are produced entirely by this crate:

- standalone app with an embedded payload and CRC32;
- ZIP archive;
- Debian ar archive with control and data tars;
- tar.gz archive with a stored-block gzip writer;
- desktop entries, MIME XML, install scripts, and Windows registry helpers;
- AUR source and binary recipe skeletons with SHA-256 checksums and `.SRCINFO`.

Reasons:

- No build dependency for the common Linux formats.
- Tests can inspect bytes without shelling out.
- Output is deterministic enough to verify.
- The formats are small and well understood.

## 12. AppImage uses a pinned runtime and mksquashfs

AppImage is an ELF runtime followed by a SquashFS filesystem. The runtime is
pinned at `packaging/appimage/runtime-x86_64` (SHA-256
`617aa77314d57c8b8e4fae9c3f0b35af7b30d5529cb69e98f64f92510ed98a46`) and its
MIT license is stored beside it. The filesystem is built with `mksquashfs` from
squashfs-tools.

Reasons:

- Reimplementing SquashFS would be large and error-prone.
- The runtime is stable and small enough to vendor with its license.
- `mksquashfs` is a standard, widely available Linux packaging tool.

The bundled runtime is x86_64 only. Other architectures need a matching pinned
runtime before AppImage export is enabled for them.

## 13. RPM uses nfpm

RPM export generates an `nfpm.yaml` manifest and calls `nfpm`, an external
Go-based packager. The tested version is 2.49.1. Turtly looks for `nfpm` on
`PATH` or at `TURTLY_NFPM`.

Reasons:

- The RPM header, signature area, dependency tags, and compressed cpio payload
  are substantially more complex than deb or tar.
- `nfpm` is a focused, widely used packager with a simple YAML input.
- RPM output remains optional: users who do not need it do not install nfpm.

The generated package contains the app binary, desktop entry, MIME XML, README,
app icon, turtle MIME icon, and maintainer scripts.

## 14. AUR output is a recipe skeleton

AUR export writes two directories:

- `<id>` builds the app from the `.trtl` source and depends on a `turtly`
  package;
- `<id>-bin` installs the prebuilt binary and depends on glibc.

Both include `PKGBUILD`, `.SRCINFO`, an install script, desktop entry, MIME XML,
the app icon, and the turtle MIME icon. SHA-256 sums are calculated over the
generated files. Before uploading to AUR, the packager must host the sources at
a stable release URL, update the `source` entries, and refresh the sums.

Reasons:

- The generated recipe is immediately testable locally.
- AUR requires public source URLs; inventing a fake URL would be misleading.
- The binary recipe avoids requiring a Rust toolchain on the user's machine.

## 15. File association uses application/x-turtly

The `.trtl` extension is registered as `application/x-turtly`. The runtime
installer names the MIME icon `application-x-turtly.png` and uses the Turtly
logo for both the app icon and the file icon. Exported apps may supply their own
`--file-icon`, and the turtle document icon is included as `file-icon.ico` for
the Windows registry helper.

Reasons:

- One MIME name across tar.gz, AppImage, deb, rpm, AUR, ZIP, and Windows.
- A logo that stays readable at 16 pixels is more useful than a tiny mark inside
  a document shape.
- The name avoids collisions with the old `text-x-turtly` mismatch.

## 16. macOS signing

macOS app exports are bare executables. Export copies the runtime, strips an old
payload, signs the runtime bytes with `codesign --force --sign -`, and only then
appends the new payload and trailer. Signing before the append keeps the code
signature valid and leaves the payload trailer at the end of the file where
`turtly info` and the runtime look for it. The same signed runtime bytes are
used by ZIP and tar.gz exports. The `--sign <identity>` option lets a developer
with an Apple Developer ID choose a different identity for `--format app`.
`--sign` is accepted only for app exports and only on macOS; other combinations
return a friendly error.

Ad-hoc signing proves that the executable was not modified after signing. It is
not a Developer ID signature and does not replace notarisation. An unsigned or
ad-hoc-signed app downloaded from the internet triggers the macOS Privacy &
Security approval flow.

No paid Apple account is assumed. macOS CI verifies both the default ad-hoc
signature and the `--sign -` path.

## 17. Windows packaging

Windows exports use the same embedded runtime plus:

- a portable ZIP;
- `install-windows.bat` to copy the app into `%LOCALAPPDATA%\TurtlyApps`;
- `turtly-file.reg` and registry commands for the `.trtl` association;
- `file-icon.ico` for Explorer.

The registry helper writes only to `HKEY_CURRENT_USER`. A full MSI or winget
package is not part of the current export formats. Windows builds and the
install helper are covered by the Windows CI job.

## 18. Benchmarks report interpreters and JIT runtimes separately

The benchmark suite compares Turtly with CPython, Lua, QuickJS, and Node.js.
Python and Lua are familiar interpreter references; QuickJS is a small
interpreter; Node.js is a JIT runtime. JIT results are reported in their own
table and never averaged with interpreter results.

Measurements are medians of seven runs after one warm-up. The machine,
versions, commands, ranges, and dates are recorded in `bench/readme.md` and
`bench/results.md`. No benchmark number is copied from another machine.

## 19. Icons are committed build assets

The PNG and ICO icon sizes in `assets/` were generated once from the supplied
source images with Python and Pillow, then committed. Pillow is not a build,
test, or runtime dependency. The committed PNG and ICO files are what the Rust
build embeds.

`assets/file-icon.png` is the canonical turtle document icon.
`assets/file-icon.ico` is the Windows container built from that image.
`assets/app-icon.png` and the `assets/app-icon-*.png` sizes are the turtle logo
used for the app and for the runtime `.trtl` association.

## 20. Whole numbers and decimal numbers are distinct

Turtly has `int` (signed 64-bit) and `float` (IEEE-754 double). Literals without
a decimal point or exponent are `int`; the others are `float`. `/` always gives
a `float`, `~/` is whole division toward negative infinity, and `**` returns an
`int` only when the base is an `int` and the exponent is a non-negative `int`.
An `int` result that overflows is a friendly error that suggests `float(...)`.

Reasons:

- Whole numbers avoid surprising decimal output in loops and indexes.
- A single division rule is easier to teach than version-dependent integer
  division.
- Friendly overflow errors keep a wrong answer from appearing silently.

## 21. Equality uses == and assignment uses let

`==` tests equality and `!=` tests inequality. A single `=` is valid only in a
`let` declaration and in a named argument. Writing `=` in a condition is a
friendly error that asks for `==`. This removes the common C-style mistake
without adding a second comparison spelling.

## 22. Dictionary names are plain and methods work on values

`dict fruits = [...]` declares `fruits`. The name is used directly for reading,
indexing, adding, and removing. The old `dict.fruits` namespace was removed
because it made dictionaries look like a separate language feature.

Methods are available on any value or expression. Text methods return new text.
Dictionary `add` and `remove` change the dictionary in place. `len(x)` remains
available as a function. The `contains` operator was removed in favour of `in`
and `.contains(...)`.

## 23. Casts and random follow documented rules

`str`, `int`, `float`/`flt`, and `bool`/`boolean` are the cast names.
`int("3.7")` is a friendly error that suggests `float("3.7")`, and
`bool("false")` is `true` because the text is not empty.

`random(value)` picks from a dictionary or text. `random(a, b)` includes both
whole-number bounds. Decimal bounds produce a decimal result. The generator is
built from the Rust standard library and is clock- and process-seeded. It is
documented as unsuitable for passwords and security tokens.

## 24. Scope follows familiar function rules

Functions read globals when no local has the name. `let` inside a function
creates a local that hides a global. `global name` on its own line allows a
shortcut assignment to change an existing global. Assigning a global without
`global`, or reading a local before assignment, is a friendly error. Locals do
not escape the function.

Reasons:

- The rules match the mental model most learners already have.
- Explicit `global` makes surprising state changes visible.
- Locals cannot leak into the top level by accident.

## 25. Calls accept named arguments and reserved call

Functions accept positional values, named values, or both. Positional values
come first. Defaults are allowed and must follow parameters without defaults.
Missing, extra, duplicate, and unknown values are friendly compile errors.
Defining a function named `call` is an error because `call.name(...)` is the
explicit call form.

## 26. Match, case, and one-line compounds are soft syntax

`match` and `case` follow a Python-shaped design: `case _` is the default and
must be last, comma-separated values are allowed, comparison uses `==`, and
cases do not fall through. Both words remain usable as variable names.

A line may contain simple statements separated by semicolons followed by at most
one compound statement as the last item. Its body is the rest of the line.
Nested compound statements on one line are rejected. `elif` and `else` need
their own lines. Functions are hoisted, so a same-line call before the function
declaration works.

## 27. Color is always spelled color

Turtly uses the spelling `color` in the language and in every app option.
Writing `colour` anywhere is a friendly error that asks for `color`. This avoids
two spellings in documentation, examples, and generated code.

## 28. The editor extension is dependency-free

The VS Code and VSCodium extension in `editors/vscode/` uses one JavaScript
entry file, a TextMate grammar, a language configuration, snippets, and a file
icon theme. It has no npm runtime or build dependencies. `build_vsix.py` writes
the VSIX ZIP with the Python standard library, and `test/grammar_test.py` checks
the grammar against every example.

Reasons:

- The extension stays small and auditable.
- A contributor can build the VSIX without installing npm or `vsce`.
- The grammar test runs in the repository suite when Python is available.
- Visual Studio Marketplace and Open VSX can both accept the same VSIX.

## 29. Desktop integration is a runtime command

`turtly install` writes the runtime desktop entry, MIME XML, and sized icons into
the user's XDG data directory, refreshes the caches when the platform tools are
available, and sets Turtly as the default `.trtl` handler. It also writes a
small launcher that keeps the terminal open after output and errors. It does
not copy the binary or require root access.

Reasons:

- Double-clicking a `.trtl` file should work after one command.
- A console program started from a file manager closes too quickly to read
  output or an error, so the launcher waits for Enter.
- User-level installation avoids writing to system directories.
- The command is testable with temporary XDG directories.
- The desktop entry uses the absolute path of the running binary, so it also
  works when Turtly is not on `PATH`.

## 30. Constants are deeply read-only

`const name = value;` declares a binding that cannot be reassigned, and every
dictionary reachable from the binding is frozen. `const dict name = [...]`
requires a dictionary literal, while a plain `const` may hold any expression.
Constants share the normal scope rules, except that a local or parameter cannot
hide a constant.

Reasons:

- One keyword makes the intent obvious without a second declaration form.
- Deep freezing prevents a constant dictionary from changing through a nested
  item or through another name that refers to the same dictionary.
- Rejecting hidden constants keeps the read-only guarantee understandable at
  every call site.
- Constants are checked during compilation where possible, with runtime errors
  reserved for dictionary mutation.

## 31. Keyed dictionaries share the dictionary type

A dictionary literal uses either positional values (`[1, 2]`) or key-value
pairs (`["a": 1]`), never both. Keys may be any value. A keyed lookup returns
the matching value, an assignment updates or inserts the key, and `remove`
accepts a key. Iteration yields keys for keyed dictionaries and values for
positional ones.

Reasons:

- One collection type keeps the language small while supporting named records
  and lookup tables.
- Key-value literals are familiar and read clearly beside positional lists.
- Rejecting mixed literals avoids ambiguous ordering and indexing rules.
- Keys use normal equality, so text, numbers, and other values behave
  consistently with `==`, `in`, and the dictionary methods.
- Insertion order is preserved for display and iteration, while keyed equality
  ignores insertion order.

# Changelog

## Unreleased

- Move completion, hover, signature help, definition, references, rename,
  highlights, symbols, folding, formatting, code actions, and diagnostics to
  `turtly lsp --stdio` through a dependency-free JSON-RPC client.
- Add a Turtly debugger contribution that launches `turtly dap --stdio` for
  breakpoints, stepping, stack frames, scopes, variables, watches, and
  expression evaluation.
- Add **Turtly: Restart Language Server** and keep diagnostics configurable
  with `turtly.diagnostics.enabled`.
- Add Node tests for LSP framing and the JSON-RPC client, including a live
  round trip with the Turtly language server, and package `lsp.js` in the VSIX.
- Version remains 0.2.2; publish this behavior only with a Turtly build that
  includes `turtly lsp` and `turtly dap`.

## 0.2.2

- Update the extension metadata and documentation for Turtly 26.51.3.
- Rebuild the VSIX for 0.2.2; editor behavior is unchanged from 0.2.1.

## 0.2.1

- Highlight lists, records, enums, modules, `try/catch`, and the expanded text,
  collection, and numeric standard library.
- Add snippets for lists, records, enums, imports, exports, and `try/catch`.
- Add completion, hover help, and signature help for the new built-ins and
  methods, including list mutation and sorting, keyed dictionary `keys()` and
  `values()`, `enumerate()`, text splitting and joining, and numeric functions.
- Update the language helpers for list declarations, record and enum
  definitions, and the Phase 2 method semantics.
- Extend the language and grammar tests to cover the Phase 2 keywords,
  built-ins, methods, and declarations.

## 0.2.0

- Add in-process autocomplete for keywords, built-in functions, value and path
  methods, variables, parameters, and functions declared in the document.
- Add hover documentation, call signature help, document symbols, indentation
  folding, and document highlights.
- Add live diagnostics from `turtly check`, using a temporary copy of the
  current editor buffer, with quick fixes for `colour`/`color` and `=`/`==`.
- Add go to definition, find references, and rename for document symbols.
- Add `Turtly: Show Output` and the `turtly.diagnostics.enabled` setting.
- Add dependency-free Node tests for the language helpers and include them in
  the repository test suite.

## 0.1.4

- Shorten the marketplace README and description so the listing explains what
  the extension is, how to install Turtly, and where to go next.
- Move build and publish instructions to `development.md`.

## 0.1.3

- Highlight the path `file.create`, `file.trash`, `list`, `read`, and
  `write` methods.
- Add snippets for `const path` declarations and path file methods.
- Update the language reference for 1-based positions and inclusive ranges.
- Use the standard VSIX asset metadata and a normalized icon path so Open VSX
  accepts the extension package.

## 0.1.2

- Highlight `const` declarations, constant dictionaries, and `sleep`.
- Add snippets for constants, constant dictionaries, and keyed dictionaries.

## 0.1.1

- Find a per-user `turtly` install even when `~/.local/bin` is not on `PATH`.
- Show the turtle logo in the editor and in the `Turtly Icons` file icon theme.
- Fix the file icon theme path so the icon is found.

## 0.1.0

- Add Turtly syntax highlighting for `.trtl` files.
- Add file icon and the `Turtly Icons` file icon theme.
- Add snippets for functions, loops, dictionaries, paths, match blocks, and
  rounding.
- Add `Turtly: Run Current File` and `Turtly: Check Current File`.
- Add VSIX packaging with the Python standard library.
- Test the grammar against every example.

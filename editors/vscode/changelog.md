# Changelog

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

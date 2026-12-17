# Turtly for VS Code and VSCodium

Language support for the Turtly language: syntax
highlighting, snippets, file icons, completion, diagnostics, and navigation.
The extension tracks Turtly 26.51.3, including lists, records, enums, modules,
`try/catch`, and the expanded text, collection, and numeric library.

## Features

- TextMate syntax highlighting for `.trtl` files, plus a Turtly file icon and
  the `Turtly Icons` file icon theme.
- Snippets for lists, records, enums, imports, exports, `try/catch`, constants,
  functions, loops, dictionaries, paths, `match`, rounding, and file methods.
- Autocomplete for keywords, built-in functions, methods, variables, and
  functions declared in the current file. Type `.` for value and path methods.
- Hover explanations for keywords, built-ins, methods, variables, and
  functions, plus signature help while typing calls.
- Live diagnostics from the real `turtly check` compiler, with quick fixes for
  `colour`/`color` and a single `=` used as a comparison.
- Go to definition, find references, rename, document highlights, outline
  symbols, and indentation folding.
- `Turtly: Run Current File`, `Turtly: Check Current File`, and
  `Turtly: Show Output` commands.

## Install

1. Install Turtly from the [latest release](https://github.com/ennouhiadam/Turtly/releases/latest).
2. In VS Code or VSCodium, open Extensions, search for **Turtly**, and install
   `ennouhiadam.turtly`.
   Or install the VSIX from the
   [latest release](https://github.com/ennouhiadam/Turtly/releases/latest).
3. Open a `.trtl` file. Diagnostics and language features turn on
   automatically; use the Run button or Command Palette to run the file.

The extension finds Turtly on `PATH` and in common per-user install locations.
If your binary is somewhere else, set `turtly.executablePath`.

## Settings

- `turtly.executablePath`: path to the Turtly executable.
- `turtly.showSuppressed`: pass `--show-suppressed` when running a file.
- `turtly.diagnostics.enabled`: run `turtly check` while editing and show
  diagnostics (default on).

Diagnostics check the current editor buffer, including unsaved changes, with
a short debounce. They use the 26.51.3 compiler and cover lexer, parser, and
compiler errors; runtime failures appear when you run the program.

To use the turtle file icons, run **Preferences: File Icon Theme** and choose
**Turtly Icons**. VS Code does not let an extension force a file icon theme.

## Links

- [Releases](https://github.com/ennouhiadam/Turtly/releases)
- [Tutorial](https://github.com/ennouhiadam/Turtly/blob/main/tutorial.md)
- [Documentation](https://github.com/ennouhiadam/Turtly/blob/main/documentation.md)
- [Roadmap](https://github.com/ennouhiadam/Turtly/blob/main/roadmap.md)
- [Issues](https://github.com/ennouhiadam/Turtly/issues)

## License

MIT. See `LICENSE`.

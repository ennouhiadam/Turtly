# Turtly for VS Code and VSCodium

Language support for the Turtly language: syntax
highlighting, snippets, file icons, completion, diagnostics, navigation, and
debugging. The extension tracks Turtly 26.51.3, including lists, records, enums,
modules, `try/catch`, and the expanded text, collection, and numeric library.

The unreleased developer-tooling extension in this repository talks to
`turtly lsp --stdio` for language features and `turtly dap --stdio` for
debugging. Publish it only with a Turtly build that includes those commands.

## Features

- TextMate syntax highlighting for `.trtl` files, plus a Turtly file icon and
  the `Turtly Icons` file icon theme.
- Snippets for lists, records, enums, imports, exports, `try/catch`, constants,
  functions, loops, dictionaries, paths, `match`, rounding, and file methods.
- Language-server completion for keywords, built-in functions, methods,
  variables, and functions declared in the current file. Type `.` for value and
  path methods.
- Language-server hover explanations, signature help, go to definition, find
  references, rename, document highlights, outline symbols, folding, and
  document formatting.
- Live diagnostics from the same compiler and linter as `turtly check` and
  `turtly lint`, with quick fixes for unused imports, `colour`/`color`, and a
  single `=` used as a comparison.
- Debugging through `turtly dap`: launch the current file with F5, set
  breakpoints, step in/over/out, pause, inspect the call stack, scopes, and
  variables, evaluate watch expressions, and stop the program.
- `Turtly: Run Current File`, `Turtly: Check Current File`,
  `Turtly: Show Output`, and `Turtly: Restart Language Server` commands.

## Install

1. Install Turtly from the [latest release](https://github.com/ennouhiadam/Turtly/releases/latest).
2. In VS Code or VSCodium, open Extensions, search for **Turtly**, and install
   `ennouhiadam.turtly`.
   Or install the VSIX from the
   [latest release](https://github.com/ennouhiadam/Turtly/releases/latest).
3. Open a `.trtl` file. Language features and diagnostics turn on
   automatically; use the Run button, the Run and Debug view, or the Command
   Palette to run or debug the file.

The extension finds Turtly on `PATH` and in common per-user install locations.
If your binary is somewhere else, set `turtly.executablePath`.

## Settings

- `turtly.executablePath`: path to the Turtly executable used for the language
  server, debugger, and run commands.
- `turtly.showSuppressed`: pass `--show-suppressed` when running a file.
- `turtly.diagnostics.enabled`: show language server compile and lint
  diagnostics while editing (default on). Language features keep working when
  diagnostics are off.

Diagnostics check the current editor buffer, including unsaved changes, through
the language server. They use the compiler and linter from the installed Turtly
build and cover lexer, parser, compiler, and lint findings; runtime failures
appear when you run the program.

To debug, press F5 with a Turtly file open, or add a launch configuration:

```json
{
  "type": "turtly",
  "request": "launch",
  "name": "Turtly: Debug Current File",
  "program": "${file}",
  "stopOnEntry": false
}
```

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

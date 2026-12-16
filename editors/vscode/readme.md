# Turtly for VS Code and VSCodium

Syntax highlighting, snippets, file icons, and Run/Check commands for the
Turtly language.

## Features

- TextMate syntax highlighting for `.trtl` files.
- A Turtly file icon and a matching `Turtly Icons` file icon theme.
- Snippets for constants, functions, loops, dictionaries, paths, `match`, and
  rounding.
- `Turtly: Run Current File` and `Turtly: Check Current File`, which run the
  real `turtly` executable in an integrated terminal.

## Install

1. Install Turtly from the [latest release](https://github.com/ennouhiadam/Turtly/releases/latest).
2. In VS Code or VSCodium, open Extensions, search for **Turtly**, and install
   `ennouhiadam.turtly`.
   Or install the VSIX from the
   [latest release](https://github.com/ennouhiadam/Turtly/releases/latest).
3. Open a `.trtl` file and use the Run button or Command Palette.

The extension finds Turtly on `PATH` and in common per-user install locations.
If your binary is somewhere else, set `turtly.executablePath`.

## Settings

- `turtly.executablePath`: path to the Turtly executable.
- `turtly.showSuppressed`: pass `--show-suppressed` when running or checking.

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

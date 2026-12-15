# Turtly for VS Code and VSCodium

This extension adds Turtly support to VS Code and VSCodium:

- TextMate syntax highlighting for `.trtl` files.
- A Turtly file icon and a matching file icon theme.
- Snippets for constants, functions, loops, dictionaries, paths, match blocks,
  and rounding.
- `Turtly: Run Current File` and `Turtly: Check Current File` commands. Both
  open an integrated terminal and run the real `turtly` executable.

## Requirements

Build Turtly from the repository and put the binary on `PATH`:

```sh
cargo build --release
export PATH="$PWD/target/release:$PATH"
```

On Windows, add `target\release` to `PATH` or set `turtly.executablePath` to the
full path of `turtly.exe`.

## Commands

- `Turtly: Run Current File` saves the current file, opens a terminal in the
  file's folder, and runs `turtly run <file>`.
- `Turtly: Check Current File` saves the current file and runs
  `turtly check <file>`.
- The Run button appears in the editor title bar for `.trtl` files.
- Both commands are available from the editor context menu, Explorer context
  menu, and Command Palette.

Settings:

- `turtly.executablePath` defaults to `turtly`. The extension also checks
  `~/.local/bin/turtly`, `~/bin/turtly`, `/usr/local/bin/turtly`, and
  `/usr/bin/turtly`, so a per-user install works without changing `PATH`.
- `turtly.showSuppressed` adds `--show-suppressed` to a run.

## File icon

The extension contributes a file icon theme named `Turtly Icons` that uses the
Turtly turtle logo. Enable it with `Preferences: File Icon Theme` and choose
`Turtly Icons`. VS Code does not let an extension force a file icon theme, so
this step is manual.

## Comments and formatting

Turtly comments are paired: they open with `//` and close with another `//`.
Use `Toggle Block Comment` for a selection. A lone `//` line comment is not
valid Turtly, so the extension maps the block comment command to the paired
form.

## Install a VSIX

Build the package without npm:

```sh
python3 build_vsix.py
```

Install the result:

```sh
code --install-extension dist/turtly-0.1.3.vsix
```

For VSCodium, use `codium --install-extension dist/turtly-0.1.3.vsix`. When
VSCodium is installed from Flatpak, use:

```sh
flatpak run com.vscodium.codium --install-extension dist/turtly-0.1.3.vsix
```

Or open the Extensions view, choose `...`, then `Install from VSIX...`.

## Build the VSIX

`build_vsix.py` writes a standard VSIX ZIP with the manifest, content types,
extension metadata, grammar, snippets, icons, license, and README. It uses only
the Python standard library.

## Publish to Open VSX

Version 0.1.3 is published as
[`ennouhiadam.turtly`](https://open-vsx.org/extension/ennouhiadam/turtly). To
publish an update:

1. Sign in at `https://open-vsx.org` with an account that belongs to the
   `ennouhiadam` namespace, or change `publisher` in `package.json` to a
   namespace you own.
2. Create an access token in the Open VSX user settings.
3. Install `ovsx` and publish:

```sh
npx ovsx publish dist/turtly-0.1.3.vsix -p <token>
```

The same VSIX can be uploaded through the Open VSX web page. Keep the standard
VSIX asset types and normalized `assets/icon.png` icon path that
`build_vsix.py` writes; Open VSX rejects the package if the icon entry in the
manifest does not match a file in the archive. The Visual Studio Marketplace
uses a different publisher account and the `vsce` tool.

## Test the grammar

The grammar test reads every file in `examples/`, applies the TextMate rules
with a small scanner, and fails on any character that the grammar does not
cover.

```sh
python3 test/grammar_test.py
```

The repository test suite calls the same script from `tests/vscode.rs`.

## Scope names

- `comment.block.turtly`
- `string.quoted.double.turtly`, `string.quoted.single.turtly`
- `constant.numeric.int.turtly`, `constant.numeric.float.turtly`
- `constant.language.boolean.turtly`, `constant.language.null.turtly`
- `keyword.control.turtly`, `keyword.operator.word.turtly`
- `keyword.control.match.turtly`, `keyword.control.case.turtly`
- `storage.type.function.turtly`, `entity.name.function.turtly`
- `storage.type.const.turtly`, `variable.other.constant.turtly`
- `support.function.builtin.turtly`, `support.function.method.turtly`
- `variable.other.turtly`, `variable.other.readwrite.global.turtly`
- `invalid.illegal.colour.turtly`

Words reserved for future language features are shown as
`keyword.other.reserved.turtly`.

## License

MIT. See `LICENSE`.

# Turtly extension development

This file covers building, testing, and publishing the VS Code/VSCodium
extension. User installation is covered in [readme.md](readme.md).

## Build the VSIX

The package is built with the Python standard library; no npm dependencies are
needed.

```sh
cd editors/vscode
python3 build_vsix.py
```

The output is `dist/turtly-<version>.vsix`. It contains the manifest, content
types, extension metadata, grammar, snippets, icons, license, and README.

## Install a local VSIX

```sh
code --install-extension dist/turtly-<version>.vsix
```

For VSCodium:

```sh
codium --install-extension dist/turtly-<version>.vsix
```

When VSCodium is installed from Flatpak:

```sh
flatpak run com.vscodium.codium --install-extension dist/turtly-<version>.vsix
```

You can also open the Extensions view, choose `...`, then **Install from
VSIX...**.

## Publish to Open VSX

The extension is published as
[`ennouhiadam.turtly`](https://open-vsx.org/extension/ennouhiadam/turtly).

1. Bump `version` in `package.json` and add a matching entry to `changelog.md`.
2. Build the VSIX.
3. Sign in at `https://open-vsx.org` with an account that belongs to the
   `ennouhiadam` namespace.
4. Create an access token in the Open VSX user settings.
5. Publish with `ovsx`, or upload the VSIX through the Open VSX web page:

```sh
npx ovsx publish dist/turtly-<version>.vsix -p <token>
```

Keep the standard VSIX asset types and the normalized `assets/icon.png` icon
path that `build_vsix.py` writes. Open VSX rejects a package when the icon entry
in the manifest does not match a file in the archive.

## Test the extension

The grammar test reads every file in `examples/`, applies the TextMate rules
with a small scanner, and fails on any character that the grammar does not
cover. The language helper tests use only Node's built-in `assert` module.

```sh
python3 test/grammar_test.py
node test/language_test.js
```

The repository test suite calls both scripts from `tests/vscode.rs` and checks
that the VSIX contains `extension.js` and `language.js`.

## Extension layout

- `extension.js` registers commands, diagnostics, and VS Code providers.
- `language.js` holds the dependency-free language data and pure helpers for
  completion, hover, signatures, symbols, references, folding, and check
  output parsing.
- `test/language_test.js` tests `language.js` without loading VS Code.

Diagnostics run `turtly check` on a temporary `.trtl` file containing the
current editor buffer, debounce changes by 300 ms, and ignore stale results.
They cover lexer, parser, and compiler errors; runtime errors appear in the
terminal when a program runs.

## Scope names

- `comment.block.turtly`
- `string.quoted.double.turtly`, `string.quoted.single.turtly`
- `constant.numeric.int.turtly`, `constant.numeric.float.turtly`
- `constant.language.boolean.turtly`, `constant.language.null.turtly`
- `keyword.control.turtly`, `keyword.operator.word.turtly`
- `keyword.control.match.turtly`, `keyword.control.case.turtly`
- `storage.type.function.turtly`, `entity.name.function.turtly`
- `storage.type.const.turtly`, `variable.other.constant.turtly`
- `storage.type.list.turtly`, `storage.type.record.turtly`, `storage.type.enum.turtly`
- `entity.name.type.record.turtly`, `entity.name.type.enum.turtly`
- `support.function.builtin.turtly`, `support.function.method.turtly`
- `variable.other.turtly`, `variable.other.readwrite.global.turtly`
- `invalid.illegal.colour.turtly`

Words reserved for future language features are shown as
`keyword.other.reserved.turtly`.

# Turtly for JetBrains IDEs

This directory is an unreleased skeleton for Turtly support in IntelliJ-based
IDEs. It contains plugin metadata and the configuration to use the Turtly
language server with the LSP4IJ plugin. It is not yet a built or published
JetBrains Marketplace plugin.

## Working setup with LSP4IJ

1. Install [LSP4IJ](https://plugins.jetbrains.com/plugin/23257-lsp4ij) from the
   JetBrains Marketplace and restart the IDE.
2. Install Turtly so that `turtly` is on `PATH`, or note the absolute path to
   the executable. The build must include `turtly lsp`.
3. Open **Settings | Languages & Frameworks | LSP4IJ**, add a user-defined
   language server, and set:
   - Name: `Turtly`
   - Command: `turtly lsp --stdio`
   - Language ID: `turtly`
   - File name patterns: `*.trtl`
4. Open a `.trtl` file. Diagnostics, completion, hover, signature help,
   definition, references, rename, symbols, folding, formatting, and code
   actions use the Turtly language server.

Use the full executable path as the first command when `turtly` is not on
`PATH`.

## Plugin metadata

`src/main/resources/META-INF/plugin.xml` records the plugin id, vendor, and
platform dependency. A publishable plugin still needs Gradle packaging, a
language file type, syntax highlighting, and an LSP client integration or
LSP4IJ server template. The language server remains single-document for
references, rename, and formatting.

## Changelog

See [changelog.md](changelog.md).

## License

MIT. See the repository `LICENSE`.

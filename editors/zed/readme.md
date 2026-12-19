# Turtly for Zed

This unreleased directory is the Turtly editor skeleton for Zed. It records
extension metadata, the `turtly` language configuration for `*.trtl` files,
and highlight queries. It is not yet a publishable Zed extension because the
tree-sitter grammar named by the configuration has not been published as a
repository.

## Language server

Zed can use the Turtly language server through its LSP settings. Add this to
your Zed `settings.json`:

```json
{
  "lsp": {
    "turtly": {
      "binary": {
        "path": "turtly",
        "arguments": ["lsp", "--stdio"]
      }
    }
  },
  "languages": {
    "Turtly": {
      "language_servers": ["turtly"]
    }
  }
}
```

Use an absolute path in `binary.path` when `turtly` is not on `PATH`. The
installed Turtly build must include `turtly lsp`. Diagnostics, completion,
hover, signatures, definition, references, rename, symbols, folding, and code
actions then come from the language server.

## Grammar status

Zed syntax highlighting uses tree-sitter. The language configuration expects a
grammar named `turtly`; publish a tree-sitter grammar repository and add a
`[grammars.turtly]` table to `extension.toml` before distributing this
extension. Until then Zed uses its plain-text fallback for `.trtl` files and
the language server still works through the settings above.

The language server is single-document for references, rename, and formatting.
The package does not install Turtly.

## Files

- `extension.toml`: extension metadata.
- `languages/turtly/config.toml`: file suffix and brackets.
- `languages/turtly/highlights.scm`: highlight queries for the future grammar.

## License

MIT. See the repository `LICENSE`.

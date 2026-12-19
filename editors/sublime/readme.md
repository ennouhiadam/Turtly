# Turtly for Sublime Text

This unreleased package provides a Sublime Text 4 syntax definition for `.trtl`
files and documents how to connect the Turtly language server through the
Sublime Text LSP package. It is not yet published to Package Control.

## Install the syntax

Copy this folder into Sublime Text's `Packages` directory as `Turtly`, or use
**Preferences | Browse Packages...** and create a `Turtly` folder with
`Turtly.sublime-syntax`. Open a `.trtl` file and choose **Turtly** from the
syntax menu if it is not selected automatically.

## Language server

1. Install the **LSP** package through Package Control.
2. Install Turtly so that `turtly` is on `PATH`, or use the absolute path to
   the executable. The build must include `turtly lsp --stdio`.
3. Open **Preferences | Package Settings | LSP | Settings** and add:

```json
{
  "clients": {
    "turtly": {
      "enabled": true,
      "command": ["turtly", "lsp", "--stdio"],
      "selector": "source.turtly",
      "schemes": ["file"]
    }
  }
}
```

Open a saved `.trtl` file to get diagnostics, completion, hover, signature
help, definition, references, rename, symbols, folding, formatting, and code
actions from the language server.

## Syntax behaviour

`Turtly.sublime-syntax` highlights keywords, built-ins, numbers, strings,
functions, comments, and operators in the `source.turtly` scope. Comments use
the same closure-dependent `// ... //` contract as Turtly: the highlighting
context closes on the next `//`. Syntax highlighting is lexical; the compiler
and language server report real errors.

## Limitations

The package contains highlighting only, not snippets or file icons. The
language server is single-document for references, rename, and formatting.
The package does not install Turtly or the LSP package.

## Files

- `Turtly.sublime-syntax`: Sublime syntax definition.
- `readme.md` and `changelog.md`: install notes and history.

## License

MIT. See the repository `LICENSE`.

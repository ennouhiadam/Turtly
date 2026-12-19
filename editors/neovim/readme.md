# Turtly for Neovim

This unreleased package starts `turtly lsp --stdio` for `.trtl` buffers through
Neovim's built-in LSP client. It needs Neovim 0.8 or newer and a Turtly build
that includes the `lsp` command.

## Install

With lazy.nvim and a checkout of this repository:

```lua
{
  dir = "/path/to/Turtly/editors/neovim",
  ft = "turtly",
  config = function()
    require("turtly").setup()
  end,
}
```

With a manual install, copy `editors/neovim` into your Neovim package directory:

```sh
mkdir -p ~/.local/share/nvim/site/pack/turtly/start
cp -r editors/neovim ~/.local/share/nvim/site/pack/turtly/start/turtly
```

Then add this to `init.lua`:

```lua
require("turtly").setup()
```

## Configuration

`setup()` accepts these optional fields:

- `command`: the server command. The default is
  `{ "turtly", "lsp", "--stdio" }`. Use an absolute path when Turtly is not on
  `PATH`.
- `capabilities`: capability overrides passed to `vim.lsp.start`.
- `on_attach`: the usual Neovim LSP attach callback.
- `settings`: workspace settings sent to the server.

The package registers the `turtly` filetype for `*.trtl` files and starts one
language server per buffer using `turtly.toml` or `.git` as the root marker.
Diagnostics, completion, hover, signatures, definition, references, rename,
symbols, folding, formatting, and code actions come from `turtly lsp`.

## Limitations

The server is single-document for references, rename, and formatting. The
package does not install Turtly, provide tree-sitter highlighting, or configure
diagnostic keymaps; use Neovim's `vim.diagnostic` API for display and
navigation.

## License

MIT. See the repository `LICENSE`.

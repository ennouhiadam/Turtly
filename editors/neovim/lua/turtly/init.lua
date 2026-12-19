local M = {}

function M.setup(opts)
  opts = opts or {}
  local command = opts.command or { "turtly", "lsp", "--stdio" }
  vim.filetype.add({ extension = { trtl = "turtly" } })
  vim.api.nvim_create_autocmd("FileType", {
    pattern = "turtly",
    callback = function(args)
      local root = nil
      if vim.fs and vim.fs.root then
        root = vim.fs.root(args.buf, { "turtly.toml", ".git" })
      end
      if not root then
        root = vim.fn.getcwd()
      end
      vim.lsp.start({
        name = "turtly",
        cmd = command,
        root_dir = root,
        capabilities = opts.capabilities,
        on_attach = opts.on_attach,
        settings = opts.settings or {},
      }, { bufnr = args.buf })
    end,
  })
end

return M

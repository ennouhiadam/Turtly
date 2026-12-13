# Safety and permissions

Turtly is designed for small desktop apps and 2D games. Its safety model is
deliberately narrow: a program gets only the abilities that its manifest
requests, every ability is mediated by the host, and there is no ambient
filesystem, network, or process-control access.

## Permissions

The manifest permission list accepts:

- `console`: write program output and read input prompts through the host.
- `input`: read a line from the host when `input(...)` is called.

Exports always grant `console`, because the runtime is a console program.
`--no-input` removes `input`, and `input(...)` then fails with a friendly error.
A manifest with an unknown permission is rejected at export time.

The embedded app records permissions in its payload. At run time,
`PermissionHost` checks each host operation and returns a friendly error when
the operation is denied. The VM never talks to the terminal directly.

Current programs cannot:

- open, read, write, rename, or delete arbitrary files;
- open sockets or make network requests;
- start other programs;
- inspect or control other processes;
- change system settings;
- install software;
- access environment variables;
- read or write the clipboard;
- open windows or graphics devices.

New host-backed abilities must be permission-gated, documented here, and tested
before they are made available to programs.

## Host boundary

All program I/O is expressed by three host operations:

```text
write(text)
read_line(prompt)
write_stderr(text)
```

The library exposes `Host`, `StdioHost`, and `InMemoryHost`. An embedding
application can implement `Host` itself, which means the embedding application
decides what output, input, and error reporting mean. The VM has no hidden
global I/O.

The host boundary is the only place where a platform front end should contact
the operating system. The VM does not contain filesystem, network, or process
code.

## Resource limits

The VM and parser enforce limits so that ordinary mistakes produce friendly
errors instead of hangs or memory exhaustion:

- parser nesting: 400;
- nested function calls: 1000;
- dictionary items: 10,000,000;
- repeated text result: 64 MiB;
- rounding precision: 1000;
- output arguments: 255.

These limits are not a security sandbox against malicious code. A Turtly
program can still use CPU and memory up to these bounds, and an embedded host
can still block. A desktop runner can add per-app time and memory budgets at the
process level.

## Packaging safety

- The embedded payload is source plus manifest data, not native code. The
  runtime compiles it at startup.
- On Linux and Windows the payload trailer stores the payload length, CRC32, a
  reserved word, and a magic marker. Permissions travel inside the encoded
  payload. On macOS the payload is stored in a read-only `__TURTLY` Mach-O
  segment. A missing or damaged payload is rejected with a friendly error.
- Export copies the current runtime and embeds the payload. It does not execute
  the app during export.
- The deb, tar.gz, ZIP, AppImage, and AUR outputs are generated from in-memory
  bytes and fixed metadata. Names are sanitised before they reach a package
  path.
- Install helpers write into the user's XDG directories by default. The deb and
  rpm packages write into system paths through the package manager.
- The Windows helper writes under `%LOCALAPPDATA%\TurtlyApps` and registers a
  per-user file association under `HKEY_CURRENT_USER`.
- No install helper downloads code or runs a remote script.
- AppImage uses a pinned runtime with its license stored in the repository. The
  filesystem is built locally with `mksquashfs`.
- RPM uses `nfpm` locally. The generated configuration contains package
  metadata and local file paths only.
- macOS signing runs `codesign` locally and never uploads a private key. Ad-hoc
  signing is not a substitute for a Developer ID.

## Reporting a safety problem

Do not open a public issue for a vulnerability. Use a private security advisory
on the repository hosting page when one is available, or contact the project
owner through that page.

Include:

- the Turtly version or commit;
- the operating system and architecture;
- a minimal program or packaging command;
- the observed behaviour and the expected behaviour;
- whether the problem involves permissions, the host boundary, packaging, or
  the VM.

Do not include secrets, private keys, or personal data in a report.

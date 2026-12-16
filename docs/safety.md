# Safety and permissions

Turtly is designed for small programs and, in a later release, small desktop
apps and 2D games. The 26.51.2 release is a console language; the app layer is a
design preview. Its safety model is deliberately narrow: a program gets only
the abilities that its manifest requests, every ability is mediated by the
host, and there is no ambient network or process-control access. Filesystem
access is available only through path methods and the `filesystem` permission.

For the shipped language, see the [tutorial](../tutorial.md) and
[specification](spec.md). For the exact scope of the release, see
[limitations.md](limitations.md).

## Permissions

The manifest permission list accepts:

- `console`: write program output and read input prompts through the host.
- `input`: read a line from the host when `input(...)` is called.
- `filesystem`: use path methods to list folders, read files, write files, and
  move files to the trash.

Exports always grant `console`, because the runtime is a console program.
`--no-input` removes `input`, and `input(...)` then fails with a friendly error.
`filesystem` is off by default. A manifest with an unknown permission is
rejected at export time.

The embedded app records permissions in its payload. At run time,
`PermissionHost` checks each host operation and returns a friendly error when
the operation is denied. The VM never talks to the terminal or filesystem
directly.

A program with `filesystem` permission can read and write any file that the
user running it can access. Treat an exported app with this permission the same
way you treat any downloaded program. The path methods narrow ordinary
mistakes, not a determined attacker:

- `file.create` and `file.trash` require a folder path and reject names that are
  empty, `.`, `..`, or contain a slash or backslash.
- `file.trash` moves only a regular file. It does not delete folders.
- `read` refuses folders, invalid UTF-8, missing files, and files larger than
  64 MiB.
- `write` refuses folders and requires the parent folder to exist.
- `list` returns names, not file contents.

Programs still cannot:

- delete folders or recurse through a folder tree;
- change permissions, ownership, or timestamps;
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

Program I/O is expressed by these host operations:

```text
write(text)
read_line(prompt)
write_stderr(text)
file_create(directory, name, contents?)
file_trash(directory, name)
dir_list(directory)
file_read(file)
file_write(file, contents)
```

The library exposes `Host`, `StdioHost`, and `InMemoryHost`. An embedding
application can implement `Host` itself, which means the embedding application
decides what output, input, error reporting, and file access mean. The default
file methods deny access. `InMemoryHost` and `StdioHost` use the real filesystem.
The VM has no hidden global I/O.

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

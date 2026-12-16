# Security policy

Turtly cares about the security of the language runtime, compiler, packaging
tools, and the people who run exported programs. The safety model and
permissions are described in [docs/safety.md](docs/safety.md).

## Supported versions

| Version | Supported |
| --- | --- |
| 26.51.1 | Yes: security fixes and critical crash fixes |
| 26.51.0 and earlier | No: upgrade to 26.51.1 |
| Editor extension 0.2.x | Yes, with Turtly 26.51.x |

Do not report vulnerabilities against unsupported versions unless the issue
also affects a supported version. See [docs/versioning.md](docs/versioning.md)
for the support window policy.

## Reporting a vulnerability

Do not open a public issue, discussion, or pull request for a vulnerability.
Use GitHub's private vulnerability reporting on the repository's **Security**
tab, **Report a vulnerability**, which opens a private GitHub Security Advisory
visible only to the maintainers and you. If that form is unavailable, contact
the maintainer privately through their GitHub profile.

Include:

- the Turtly version and source commit or release tag;
- operating system, architecture, and whether you used the release binary or
  built from source;
- a minimal `.trtl` program, export command, or malformed input that shows the
  problem;
- the observed behavior and the behavior you expected;
- whether the issue involves the runtime, compiler, filesystem permissions,
  payload reader, packaging formats, editor extension, or release pipeline.

Never include live secrets, private keys, tokens, or other people's personal
data in a report. Use redacted examples.

## What happens next

The maintainer will acknowledge the report through the advisory, assess its
impact, and coordinate a fix and disclosure. Response is best effort; this
project is pre-1.0 and maintained by volunteers. Please allow a reasonable
period for a fix before public disclosure. Credit is given in the advisory and
changelog unless you prefer to remain anonymous. Good-faith research that
follows this policy and avoids privacy violations, data destruction, and
service disruption will not be treated as a violation of the Code of Conduct.

## In scope

- memory safety, crashes, panics, hangs, or stack overflows in the lexer,
  parser, compiler, VM, value model, error reporting, or CLI;
- sandbox or permission mistakes in `PermissionHost`, path handling, embedded
  payload reading, or exported app startup;
- malformed Mach-O, PE/trailer, ZIP, tar, deb, rpm, AppImage, or AUR recipe
  handling in the packaging code;
- update manifest parsing, checksum verification, or executable replacement in
  `turtly --update`;
- leaks of local paths, secrets, or unintended filesystem access in release
  artifacts or the editor extension;
- vulnerabilities in the release workflow or extension build script.

## Out of scope

- A program with the `filesystem` permission can read and write files the user
  can access. That is the documented permission model, not a sandbox escape.
  See [docs/safety.md](docs/safety.md).
- Denial of service from running a deliberately expensive Turtly program on
  your own machine, unless it bypasses documented resource limits or crashes
  the runtime.
- Security properties of external tools such as `mksquashfs`, `nfpm`,
  `codesign`, `rustup`, VS Code, VSCodium, or Open VSX.
- Installer releases not built from the source under `installer/` or not
  reproducible from that source. Report installer source issues through this
  repository's security process.
- Findings that require modifying the user's own machine or already having
  local code execution.
- Social engineering, phishing, or physical attacks.

## Safe research expectations

- Test only on machines and accounts you own or have permission to use.
- Do not access, modify, or exfiltrate other people's data, and do not test
  against GitHub infrastructure beyond normal repository use.
- Stop testing and report immediately if you encounter real user data or a
  service disruption.
- Do not publish details before a fix is available or the maintainer agrees.

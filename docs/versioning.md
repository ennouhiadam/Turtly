# Versioning, support, and deprecation

Turtly is pre-1.0 software. This policy describes how versions are chosen, what
changes are allowed, which releases receive fixes, and how features are
deprecated. It applies to the MIT-licensed repository and its release assets.
The desktop installer is distributed separately and is not source code in
this repository.

## Version numbers

Turtly uses calendar week versions in the form `YY.WW.P`:

- `YY` is the last two digits of the year. For example, `26` means 2026.
- `WW` is the ISO week number for the release week. `51` means week 51.
- `P` is the patch number for changes released during that week. It starts at
  `0` and increases with each release in the same year/week.
- `26.51.3` means 2026, ISO week 51, patch 3.
- Bug, crash, security, packaging, tooling, documentation, and language changes
  use the next patch number while the version remains in the same year/week.
- A new ISO week starts a new `YY.WW.P` release line.
- Patch releases do not intentionally change language behavior except to fix a
  defect or close a security issue, and any such change is called out in
  [changelog.md](../changelog.md).
- The language specification is versioned with the runtime. A release tag
  `vX.Y.Z` must match the `version` field in `Cargo.toml`; the release workflow
  enforces this.
- The editor extension uses semantic versioning independently of the runtime.
  Extension `0.2.2` targets Turtly 26.51.x. Before 1.0, extension minor
  versions may include breaking command or provider changes.
- Release assets use their own names: `Turtly-<version>-<platform>`,
  `turtly-<extension>.vsix`, and the universal installer assets
  `Turtly-Installer-<platform>` whose names stay stable across releases.
- Release manifest keys and file formats are documented in
  [documentation.md](../documentation.md). Additive metadata keys may be added
  to the manifest; current parsers ignore unknown keys.

## Compatibility promise

Until 1.0 there is no promise that every 26.x language program will run
unchanged on a later minor release. The project does promise:

- patch releases fix defects without gratuitous language changes;
- every intentional language change updates [spec.md](spec.md), the
  [tutorial](../tutorial.md), tests, and [changelog.md](../changelog.md);
- breaking changes in a minor release include a migration note in the
  changelog before the release is tagged;
- reserved future keywords stay reserved until a release implements them;
- exported apps embed the source and manifest and run using the runtime they
  were exported with; upgrading the `turtly` command does not rewrite an
  already exported app.

After 1.0, the project intends to keep language syntax and library names
backward compatible within major versions, with deprecations following the
policy below. Any change to this promise will be documented before release.

## Supported releases

| Release line | Status | Fixes |
| --- | --- | --- |
| 26.51.3 (current) | Supported | Security fixes, critical regressions, documentation corrections |
| 26.51.0 / 26.51.1 / 26.51.2 | Superseded by 26.51.3 | Upgrade to 26.51.3 |
| 26.50 and earlier | Unsupported | No fixes |

- Only the newest patch of a supported minor line is supported.
- The current minor line and the immediately previous minor line receive
  security and critical crash fixes for at least 90 days after a newer minor
  line ships. Older lines are unsupported after that window.
- Editor extension support covers the newest published 0.2.x release on Visual
  Studio Code and VSCodium 1.80 or newer. Older extension versions are
  superseded and receive no fixes.
- Supported platforms for 26.51.3 are Linux x86_64 (glibc 2.35 or newer),
  Windows x86_64, macOS arm64, and macOS x86_64. Other targets are unsupported
  and may fail to install or update.
- The desktop installer is distributed separately and is not source code in
  this repository. It is maintained and supported outside this repository and
  is not covered by this repository's MIT License.

## Deprecation

- A deprecated language feature, CLI command, setting, or manifest field is
  announced in [changelog.md](../changelog.md), marked deprecated in
  [spec.md](spec.md) or [documentation.md](../documentation.md), and paired
  with its replacement and migration steps.
- Removal happens no earlier than the next minor release after the
  deprecation notice, giving users at least one minor release to migrate.
- Where feasible, using a deprecated feature prints a friendly warning or error
  that names the replacement. Hard removal must still produce a friendly error
  that points to the changelog.
- A security fix may shorten the notice period when keeping the old behavior
  would put users at risk. The changelog explains the reason and the migration
  path.
- Reversing a deprecation restores the old status in the changelog and docs; it
  does not silently delete the notice.

## Support and reporting

- Bugs and feature requests: use the GitHub issue templates in this
  repository. Include the Turtly version, operating system, minimal `.trtl`
  program, and expected versus actual output.
- Security vulnerabilities: follow [SECURITY.md](../SECURITY.md) and report
  privately through GitHub Security Advisories. Do not open a public issue.
- Conduct concerns: follow [CODE_OF_CONDUCT.md](../CODE_OF_CONDUCT.md).
- Support is best-effort volunteer maintenance. There is no paid support
  contract or guaranteed response time before 1.0. The current focus and order
  of work are in [roadmap.md](../roadmap.md).
- Release timing is scope-based, not date-based. A release ships when its
  milestone exit criteria pass.

## Release cadence

Milestones in [roadmap.md](../roadmap.md) end with a release, a short
retrospective, and updated documentation. Patch releases ship when a security
fix or serious regression is ready. Release integrity steps, included files,
and historical provenance notes live in [releases.md](releases.md).

# Release process and integrity

This document explains how Turtly release assets are built and verified, what
is published with each release, how to reproduce builds, and how the separate
desktop installer is distributed.

## Source of truth and provenance

A release is identified by an annotated or lightweight tag `v<version>` on the
commit that is built and published. The workflow in
`.github/workflows/release.yml` enforces:

1. `v<version>` resolves to the commit being checked out (`HEAD`).
2. `<version>` matches the `version` field in `Cargo.toml`.
3. The extension version is read from `editors/vscode/package.json` and
   recorded in the manifest and SBOM.
4. All runtime binaries, the VSIX, the manifest, checksums, SBOM, and
   signatures are built in the same workflow run from that commit.
5. The manifest records the source commit as `commit=<full sha>` in addition
   to `version`, `extension`, `release`, asset filenames, and SHA-256 values.
   Existing 26.51 update clients ignore the added key.
6. The release job publishes every file in `artifacts/` and fails if an
   expected file is missing.

Tags are never moved to different source after publication. If a bad artifact
is found after publishing, publish a new patch version instead of replacing the
asset. Release notes and the changelog must describe what changed.

### Historical exception: v26.51

The `v26.51` tag points to commit `2dd3876`. After publication, extension
packaging was fixed in `c2458e4` and the release assets, manifest, and
`SHA256SUMS` were refreshed on the existing release without moving the tag.
The published files and checksums match each other, but the refreshed VSIX was
built from `c2458e4`, not from `2dd3876`. This mismatch is documented in
[limitations.md](limitations.md) and is not repeated from 26.51.2 onward.
Consumers verifying 26.51 should use the published `SHA256SUMS` and note the
provenance exception.

## Published files

For a release `v<version>` with extension `<extension>`:

- `Turtly-<version>-linux-x86_64`
- `Turtly-<version>-windows-x86_64.exe`
- `Turtly-<version>-macos-arm64`
- `Turtly-<version>-macos-x86_64`
- `Turtly-LSP-<version>-<platform>` and `Turtly-DAP-<version>-<platform>`
  (`.exe` on Windows) for each platform, the reusable language server and
  debug adapter binaries built from the same `--bins` build
- `turtly-<extension>.vsix`
- the four stable universal installer assets when present:
  `Turtly-Installer-linux-x86_64.tar.gz`,
  `Turtly-Installer-windows-x86_64.exe`,
  `Turtly-Installer-macos-arm64.tar.gz`, and
  `Turtly-Installer-macos-x86_64.tar.gz`
- `turtly-manifest.txt`
- `turtly-<version>.sbom.cdx.json`
- `SHA256SUMS`
- `SHA256SUMS.sig` and `SHA256SUMS.pem` (keyless Sigstore signature of
  `SHA256SUMS`)

The runtime binaries and VSIX are built from the tagged commit. The four
installer assets are universal builds from the separate installer project, which
this repository does not build. The release workflow downloads them from the
newest earlier release, fails if any of the four is missing, and records their
hashes. Their build provenance is the installer project's, not this tag.

`SHA256SUMS` covers every other file in the release except the signature and
certificate files, which sign `SHA256SUMS` itself. The manifest records each
platform's runtime, LSP, and DAP checksum (`<platform>-lsp.sha256` and
`<platform>-dap.sha256`) alongside the runtime entry. The updater checks the
manifest's platform entry and SHA-256 before replacing the runtime executable.
The installer verifies runtime and VSIX checksums before installing.

## SBOM

`tools/sbom.py` generates a CycloneDX 1.5 JSON software bill of materials at
release time:

```sh
python3 tools/sbom.py --version 26.51.3 --extension 0.2.2 --commit <sha> \
  --toolchain "rustc <version>" --out turtly-26.51.3.sbom.cdx.json
```

The runtime crate has no third-party dependencies, so the SBOM lists an empty
`components` array and records the crate version, MIT license, commit,
extension version, published binary names (`turtly`, `turtly-lsp`,
`turtly-dap`), and Rust toolchain in metadata. The release workflow sets
`SOURCE_DATE_EPOCH` to the tag commit time so the SBOM timestamp is reproducible. `cargo-fuzz` and
`libfuzzer-sys` are fuzzing-only and are not linked into released binaries.
Build tools such as Python, `mksquashfs`, `nfpm`, and `codesign` are external
programs, not bundled runtime components; the SBOM and this document do not
claim the OS toolchain is captured inside the Rust component. The generated
file is validated as JSON and published with the release.

## Signed checksums

The release job installs Cosign and signs `SHA256SUMS` with Sigstore keyless
signing through GitHub's OpenID Connect identity:

```sh
cosign sign-blob --yes --output-signature SHA256SUMS.sig \
  --output-certificate SHA256SUMS.pem SHA256SUMS
```

No long-lived signing key is stored in the repository. The resulting
certificate binds the checksum file to the release workflow run at
`https://github.com/ennouhiadam/Turtly/.github/workflows/release.yml` and the
tag ref. Verify a downloaded release with:

```sh
sha256sum -c SHA256SUMS
cosign verify-blob \
  --certificate SHA256SUMS.pem \
  --signature SHA256SUMS.sig \
  --certificate-identity-regexp '^https://github.com/ennouhiadam/Turtly/.github/workflows/release.yml@refs/tags/v' \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com \
  SHA256SUMS
```

The signature proves the checksum list was produced by the release workflow;
the hashes prove which artifacts match it. The workflow fails if signing fails,
so an unsigned release is not published from 26.51.2 onward. If Cosign or its
public transparency log is unavailable, fix the workflow and retry rather than
skipping signing.

## Reproducible builds

Release binaries use the deterministic release profile in `Cargo.toml`:
`opt-level = 3`, fat LTO, one codegen unit, aborting panics, stripping, and no
debug info. The runtime has no third-party dependencies. The VSIX builder
writes entries with fixed ZIP timestamps and sorted inputs, so rebuilding from
the same commit produces the same VSIX bytes. The SBOM generator uses a fixed
UUID derived from version and commit; pass `SOURCE_DATE_EPOCH` to fix its
timestamp when comparing SBOMs.

To rebuild the Linux x86_64 binary locally and compare:

```sh
git checkout v26.51.3
rustc --version
cargo build --release --bins
sha256sum target/release/turtly target/release/turtly-lsp target/release/turtly-dap
CARGO_TARGET_DIR=target-repro cargo build --release --bins
cmp target/release/turtly target-repro/release/turtly
cmp target/release/turtly-lsp target-repro/release/turtly-lsp
cmp target/release/turtly-dap target-repro/release/turtly-dap
sha256sum target-repro/release/turtly target-repro/release/turtly-lsp target-repro/release/turtly-dap
```

The release workflow performs the same double-build comparison for Linux
x86_64 binaries before staging assets and checks each staged Linux binary requires
no glibc newer than 2.35. Windows uses
`RUSTFLAGS="-C target-feature=+crt-static"` and macOS binaries are ad-hoc
signed with `codesign`; the same source, toolchain, and flags should produce
matching bytes, but runner or operating-system updates can change results on
other targets. Treat the published `SHA256SUMS` and its signature as the
authoritative record of a release, and record the exact Rust version from the
SBOM when attempting to reproduce another platform. The Linux build is also
checked to require no glibc newer than 2.35.

To reproduce the VSIX and SBOM:

```sh
python3 editors/vscode/build_vsix.py --out /tmp/turtly.vsix
sha256sum /tmp/turtly.vsix
SOURCE_DATE_EPOCH=0 python3 tools/sbom.py --version 26.51.3 \
  --extension 0.2.2 --commit <tag commit> --toolchain "rustc <version>" \
  --out /tmp/turtly.sbom.cdx.json
```

## Turtly release checklist

1. Update the version in `Cargo.toml` and all version references in docs and
   the README; add the release to `changelog.md`.
2. Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
   `cargo test`, and `cargo build --release --bins`. Confirm
   `target/release/turtly --version` prints the intended display version.
3. Build and install the extension locally; run the grammar, language, and LSP
   client tests. Confirm the VSIX hash when it is published to Open VSX and
   record the publication result (including any delay) in the changelog or
   release notes. For the LSP/DAP-backed extension, confirm the installed
   Turtly includes `turtly lsp` and `turtly dap`.
4. Commit the release source. Wait for CI to pass on Linux, Windows, and macOS.
5. Create and push `v<version>` on that exact commit. Do not move the tag.
6. Confirm the release workflow's verification job passes tag, commit, Cargo
   version, and extension checks.
7. Download the release assets and verify `SHA256SUMS` and `SHA256SUMS.sig` /
   `SHA256SUMS.pem`, inspect the manifest's `commit` and per-platform
   `-lsp.sha256` and `-dap.sha256` keys, and confirm the SBOM and all expected
   runtime, LSP, DAP, and platform files are present.
8. Smoke-test `turtly --version`, `turtly check`, `turtly run`, an export,
   `turtly info`, and `turtly-lsp`/`turtly-dap` initialize responses from the
   downloaded binaries. Check that the installer still reads the refreshed
   manifest and accepts the new checksums.
9. Confirm release notes list the version, source commit, install steps, and
   known limitations link. Record the run result in the private build history.

## Installer release checklist

The desktop installer is distributed separately and is not source code in this
repository. It is not built by this workflow, no license is granted for it
here, and its own project must pass its tests before shipping.

1. Confirm the installer reads `turtly-manifest.txt` from the latest GitHub
   release and does not embed a fixed runtime version.
2. Confirm it verifies every runtime and VSIX download against the manifest's
   SHA-256 before writing or executing it, and leaves an existing install
   untouched on mismatch, missing asset, or download error.
3. Confirm stable installer asset names remain unchanged so
   `releases/latest/download/...` links keep working across releases.
4. Test fresh install, Repair/Update, and Uninstall for the current user on
   Linux x86_64, Windows x86_64, and macOS (arm64 and x86_64 where built).
   Check that no administrator password is requested, Windows asks before
   editing `HKCU\Environment\Path`, and uninstall leaves the editor extension
   intact because the editor owns it.
5. Check editor extension installation: run `codium` or `code` when present,
   otherwise save the VSIX in Downloads. Verify optional Rust setup checks the
   rustup checksum.
6. Recheck signing and notarization status. Do not claim macOS builds are
   notarized or Windows builds are signed unless that is true for the assets.
7. Verify checksums before publishing and after download, sign the checksum
   file, and publish the signature and certificate.
8. Record the installer commit, runtime version, and editor version; verify no
   secrets are bundled or written to logs; and update the installer's own
   documentation and this repository's changelog together.

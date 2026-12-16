# Turtly fuzz targets

These targets use `cargo-fuzz` and libFuzzer. They cover the lexer, parser, compiler, VM, filesystem path helpers,
and the Mach-O/payload reader. The scheduled
`Fuzz` workflow runs each target for a short time; run them locally with:

```sh
cargo install cargo-fuzz
cargo +nightly fuzz run lexer
cargo +nightly fuzz run parser
cargo +nightly fuzz run compiler
cargo +nightly fuzz run vm
cargo +nightly fuzz run filesystem
cargo +nightly fuzz run macho
```

The repository test suite also runs deterministic pseudo-random cases in
`tests/robustness.rs`, malformed Mach-O tests in `src/packaging.rs`, and path
tests in `src/filesystem.rs`, so ordinary CI does not need `cargo-fuzz`.

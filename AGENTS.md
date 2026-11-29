# Working on mnemo-lib-rs

Run commands from the directory containing this crate's `Cargo.toml`. Keep the
library, CLI, examples, and tests usable from a standalone checkout.

## Implementation

- Keep DMP parsing and serialization in the library. Use `src/main.rs` for CLI
  arguments and exit codes, and `src/commands.rs` for the file operations shared
  by the CLI and Rust callers.
- Check `docs/format.md` before changing the codec. Whole-file parsing supports
  v2 and v5. Individual shot and section decoders also accept v3 and v4.
- Preserve the bytes in `tests/fixtures/`, including line endings.
  `docs/SHA256SUMS` records their hashes. Keep the 119 compatibility cases in
  `tests/upstream-cases.tsv` covered and use `tests/split-hashes.json` to check
  split output. Derive new expected results independently of the code under
  test.
- Keep `README.md` focused on using this package. It also serves as the
  library's crate-level documentation.

## Verification

- Run `make test` for all targets, features, and doctests. Run `prek run -a` for
  formatting, Clippy, and dependency checks.
- When changing package contents, check the `include` list in `Cargo.toml`. From
  a clean checkout, run `cargo package --locked` and test the extracted archive
  as shown in `.github/workflows/ci.yml`.
- When updating Rust, keep the explicit `dtolnay/rust-toolchain` references in
  each CI job in sync with `rust-toolchain.toml`.

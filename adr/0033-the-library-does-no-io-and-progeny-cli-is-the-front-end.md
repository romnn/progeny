# 33. The library does no I/O, and `progeny-cli` is the front end

**Status:** accepted · **Date:** 2026-07-31

## Context

The generator is called from build scripts, from a command line, and from progeny's own harnesses.
If the library reads and writes files itself, generation stops being a pure function of its input, every test needs a filesystem, and each caller inherits the library's ideas about paths.
Until 2026-07-31 the `progeny` binary lived in the library package, so the no-I/O rule needed exceptions for `src/bin` in both the layer table and the I/O check, and the library depended on `toml` only to read a configuration file.

## Decision

`progeny` is a library and nothing else: it takes bytes and a `Config` and returns rendered source as a map of path to string, plus diagnostics.
It performs no I/O.

- The front end is its own package, `progeny-cli`, which owns file I/O for CLI invocations: it reads the arguments and files, calls `generate`, writes the files, prints the diagnostics and applies the caller's deny policy ([ADR 6](0006-the-caller-decides-which-findings-fail-a-build.md)).
  `xtask` owns the harness's I/O the same way ([ADR 13](0013-repository-automation-is-an-xtask-crate-at-the-root.md)).
- `xtask lint-layers` rejects `std::fs` and `std::io` in the library, with no exception for any binary.
  Moving the front end out also took `toml` and its five transitive crates out of the library's dependency graph (27 to 21).
- Which shape is emitted (module, crate or workspace) is a `Config` choice in the library, so a build script can generate a workspace without the front end.
- `progeny-cli` ships the same shell under two names, `progeny` and `cargo-progeny`, which differ only in usage text and in stripping the subcommand name cargo repeats.
- `progeny --version` reports the library's version, because the number a reviewer of a checked-in generated diff needs is the generator's, not the shell's.
- The CLI enables `exact-numbers` ([ADR 39](0039-exact-number-literals-are-an-opt-in-feature.md)), which as a standalone binary costs nobody else anything.

The boundary is also typed: since 2026-07-29 the library's errors are `thiserror` types, such as `RejectError` with its reason, detail and location, so a caller can match on what went wrong, and `color-eyre` reports errors only in tests, the binaries and xtask.

## Consequences

Two crates are published in lockstep, at one workspace version.
Since 2026-10-16 each release also ships both binaries as prebuilt archives for Linux, macOS and Windows and as two Homebrew casks.
Nothing is expected to depend on `progeny-cli` as a library.

## References

- `crates/progeny-cli/`, `xtask/src/layers.rs`, `.goreleaser.yaml`, the error rules in `AGENTS.md`, `RejectError` in `crates/progeny/src/diag/mod.rs`.
- `43be03f`; error handling in `6725a32`; the binary release in `9718566`.

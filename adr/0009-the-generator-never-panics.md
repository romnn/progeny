# 9. The generator never panics, and lints and fuzzing hold that

**Status:** accepted · **Date:** 2026-07-26

## Context

progeny reads untrusted input: any document a vendor publishes.
A panic on such input is a rejection without a diagnostic, which is the forbidden failure mode ([ADR 5](0005-silently-wrong-output-is-the-only-forbidden-failure.md)) wearing a stack trace.

## Decision

The generator must not panic on any input.

- The workspace lints deny `unwrap_used`, `expect_used`, `panic`, `indexing_slicing`, `unreachable`, `todo` and `unimplemented`; `clippy.toml` relaxes only the panic and indexing lints in tests.
  A genuine exception is a scoped `#[expect(..., reason = "...")]` stating the invariant that makes failure impossible.
- `cargo-fuzz` targets feed arbitrary input to the pipeline: the front end and the round trip from the first commit, and resolution and generation since.
- The YAML parser is a port of a C library that panics on a few adversarial inputs, so its parse runs inside the crate's one panic boundary, which turns an unwinding panic into an ordinary rejection.
  A consumer build with `panic = "abort"` terminates there instead.
- Since 2026-10-16 the fuzz targets are built, linted, replayed against committed regression inputs and fuzzed briefly in a workflow of their own.
  It is separate from `test` because it runs on nightly, and `release` calls `test`, so a nightly regression must not be able to block a release.

## Consequences

Library code propagates errors where a quick script would unwrap.
`fuzz/` is a workspace of its own, so nightly flags and the sanitizer stay off ordinary builds; it cannot inherit the workspace's package fields or lints, which it spells out.
Long fuzzing soaks run on a developer machine; CI only smoke-tests.

## References

- `[workspace.lints]` in `Cargo.toml`, `clippy.toml`, `crates/progeny/src/load/yaml.rs`, `fuzz/`, `.github/workflows/fuzz.yaml`.
- The initial commit `b9b4268`; the fuzz workflow in `1a8cd8a`.

# 24. Generated crates make no noise in their consumer's build

**Status:** accepted · **Date:** 2026-07-27

## Context

A warning in generated code is a defect its consumer meets in their own build, about source they did not write.
Until 2026-07-27 the compile gate ran `cargo check`, which prints warnings and fails on none, and seven lint classes were hiding behind that.
Some lints cannot be decided at generation time: whether `large_enum_variant` or `type_complexity` fires depends on crate versions, thresholds and Clippy's scoring, none of which the generator sees.
An expectation that does not fire is itself a warning in the consumer's build.

## Decision

The corpus gate compiles generated crates with Clippy and denies warnings.

- A lint on generated code is a defect to fix unless progeny cannot decide it at generation time, and then the suppression is the fix.
- A suppression progeny emits is an `#[expect(...)]` only when progeny alone decides whether the lint fires, such as `deprecated` on a use of an item progeny marked deprecated.
  It is an inner `#![allow(lint, reason = "…")]` when the consumer's configuration, features or toolchain decide, such as a Clippy threshold lint; since 2026-11-20 the types, client and server modules open with one for `type_complexity`.
- Generated crates are edition 2024 with `rust-version = "1.88"` (since 2026-10-17), the edition progeny's own support files are compiled and tested in, so the two cannot drift.
- Since 2026-11-21 CI lints the generated crates of small documents under every feature selection and on Rust 1.88 plus the four newest stable releases, because each release brings new lints.
- Generated manifests declare `serde`, `serde_json`, `indoc` and `thiserror` only where the rendered source names them, so Cargo's unused-dependency lint stays quiet.

## Consequences

A new Rust release can turn the gate red with no change in progeny, which is the gate working.
`Packaging::Module` output needs an edition 2024 consumer on Rust 1.88 or later.

## References

- `AGENTS.md` on suppressions in generated code, the `lint-generated` job in `.github/workflows/test.yaml`, `task corpus:lint`.
- `a4727c5`; PRs #38, #153, #163 and #164.

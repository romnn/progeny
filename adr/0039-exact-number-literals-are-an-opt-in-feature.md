# 39. Exact number literals are an opt-in library feature

**Status:** accepted · **Date:** 2026-10-17

## Context

A lossless model wants every number literal exactly as the document wrote it: `1.0` against `1`, integers beyond 64 bits, decimals an `f64` does not render back.
`serde_json`'s `arbitrary_precision` feature does that, and progeny's library used to turn it on.
Cargo unifies features across a build, so a library that turns on `arbitrary_precision` changes how every other crate in its consumer's build parses numbers.

## Decision

The library leaves `serde_json`'s features alone.
Its `exact-numbers` feature turns on `arbitrary_precision`, and the CLI and xtask enable it, so their output is unchanged.

Without the feature, a number the model holds exactly keeps its value and kind but not always its spelling (`1.00` reads as `1.0`).
A number the model can hold only as a nearest value is reported as an `inexact-number` finding at its location, in JSON and YAML documents alike, rather than rounded silently, and one beyond an `f64`'s range is dropped and reported as `non-finite-number`.
Numeric YAML keys keep the spelling exact numbers give them in either build.

## Consequences

A build script using the library sees a few more diagnostics on documents with unusual numbers, and nothing else in its build changes.
Any crate in the build can still turn `arbitrary_precision` on, and through feature unification the library then holds numbers exactly ([ADR 8](0008-generated-output-is-byte-for-byte-deterministic.md)).
The CLI, a standalone binary, keeps every number's exact value at no cost to anyone else, though a YAML number's spelling can still be canonicalized.

## References

- `[features]` in `crates/progeny/Cargo.toml`, `crates/progeny/src/load/`, the README's "Two ways in".
- PR #42.

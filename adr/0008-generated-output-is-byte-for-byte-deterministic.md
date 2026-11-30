# 8. Generated output is byte-for-byte deterministic

**Status:** accepted · **Date:** 2026-07-26

## Context

Generated code is often checked in, and a reviewer reads its diff.
If the same document can render differently on two runs, every regeneration is noise, and a real change hides in it.
`HashMap` iteration order is the usual source, and it breaks determinism silently.

## Decision

For one build of the generator, the same document and configuration render byte-identical source.
The build includes its features: whether `serde_json`'s `arbitrary_precision` is on, through `exact-numbers` or through another crate in the same build, changes which numbers are held exactly ([ADR 39](0039-exact-number-literals-are-an-opt-in-feature.md)).

- The model and every rendering path use `BTreeMap` and `BTreeSet`; `clippy.toml` disallows `HashMap` and `HashSet`, a lint holding an architectural invariant.
- Names derive from document positions rather than visit order, so they are also stable under unrelated edits to the document ([ADR 16](0016-names-come-from-document-positions-and-only-wire-identical-shapes-merge.md)).
- Formatting is `quote` to a `syn::File` to `prettyplease`, with no `rustfmt` at generation time, so the output does not depend on the caller's toolchain.
- The corpus gate generates every document twice per run and compares the results.
- The multipart boundary a generated client writes is scanned against the parts rather than drawn at random, because a random boundary is wrong with some probability and its failure is a body the server silently reads as several parts; that also makes a generated request reproducible.

The map type of the generated *values* is a separate choice: `map = "hash-map"` gives generated types faster maps, and `BTreeMap` stays the default.

## Consequences

The `disallowed-types` lint costs an occasional `BTreeMap` where a hash map would be faster.
A regenerated diff is empty unless the document, the configuration or the generator changed.

## References

- `clippy.toml`, `MapKind` in `crates/progeny/src/config.rs`, the determinism check in `xtask corpus`.
- The initial commit `b9b4268`; the multipart boundary in `ee73da2` and `2df8649`.

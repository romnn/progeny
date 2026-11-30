# 4. The pipeline runs one way, as modules of one crate, and a lint holds the direction

**Status:** accepted · **Date:** 2026-07-26

## Context

Generation is a chain of representations: bytes, a loaded value, the normalized value, the document and schema model, the resolved document, shapes, wire contracts, the API model, and rendered source.
If a later stage can reach back into an earlier one, decisions leak between stages and the representations stop meaning what their types say.
The engine has exactly one caller, the renderers, so it needs no semver surface of its own.
It could still be split into one crate per stage, which would make the direction a compiler error.

## Decision

The generator is one crate, `progeny`, and the pipeline is its module graph:
`load → normalize → schema/doc → overrides → resolve → shape → contract → api → render`.

- A module may import only from a rank at or below its own in the layer table of `xtask lint-layers`, which walks the crate's `use` graph, because Rust cannot make a leftward `use` a compile error inside one crate.
  Cross-cutting modules (`diag`, `value`, `config`) rank lowest, and `bundle` and `support` have ranks of their own.
- The table is total: a top-level module it does not rank is itself a violation, because an unranked module was once silently exempt in both directions.
- Types hold the boundaries the lint cannot: the type layer takes a `ResolvedDocument`, so an unresolved one is rejected by the signature, and a wire contract has no public constructor ([ADR 14](0014-every-type-has-one-frozen-wire-contract-and-renderers-make-no-decisions.md)).
  The `overrides` stage is the one that deliberately edits the parsed schema store, before resolution.
- The type engine is internal, not a published JSON Schema library, so it can be reshaped whenever a renderer wants a better shape.

A crate per stage was deferred until build parallelism measurably demands it; the module seams are already the crate seams if that day comes.

## Consequences

The direction is enforced by a lint rather than the compiler: `lint-layers` runs from `task lint`, `task lint:fc` and `task lint:fix`, and so in the CI lint job.
A new top-level module needs a rank in the table before the lint passes.

## References

- `xtask/src/layers.rs`, `crates/progeny/src/overrides.rs`, `task lint:layers`.
- The initial commit `b9b4268`.

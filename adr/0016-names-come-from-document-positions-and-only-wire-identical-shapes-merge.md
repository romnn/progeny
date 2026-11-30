# 16. Names come from document positions, and only wire-identical anonymous shapes merge

**Status:** accepted · **Date:** 2026-07-26

## Context

Generated code is reviewed as a diff, so a type's name must not change because an unrelated part of the document changed.
Names taken from visit order or a counter do exactly that.
Structural deduplication is the other source of churn: merging two types that look alike but read the wire differently is silently wrong, and merging two named components ties together types the vendor evolves independently.

## Decision

**Naming.**
The sources, in priority order, are an explicit `names` entry in the configuration, the component name, and then the inline schema's context (`{Operation}Body`, `{Operation}Response{Status}`, `{Parent}{Field}`).
Since 2026-10-17 an inline schema's `title` can name it, where the title reads as an identifier, names this one shape and says more than the member name; a title that would take a component's or a configured name is reported and falls back to the position.
Sanitizing to a Rust identifier is total: reserved words take a trailing underscore (`type_`), uniformly, because raw identifiers cannot express `self`.
The reserved set includes the names the generated source writes unqualified, such as `Vec`, `Option`, `Box` and `String`: `chroma` publishes a component called `Vec`.
The wire name is always kept in the contract.
Two derived names that still collide get a deterministic suffix and a diagnostic; a configured name that collides fails generation, because a name the caller chose cannot be suffixed behind their back.

**Deduplication.**
Identity is the wire contract, not the Rust surface.
Two anonymous shapes may merge, and an anonymous shape may merge into an identical named one.
Two named types never merge, whether named by component, title or configuration, and shapes that differ in any contract field (unknown-member policy, tagging, defaults, arity) never merge.
Doc comments are excluded from the merge key, and each rule is pinned by a fixture asserting the exact set of emitted type names.

## Consequences

Names are stable under unrelated edits.
A caller who wants a nicer name than the collision suffix writes a `names` entry.
Merging happens on canonical encodings of provisional contracts, so "identical" is equality on a value rather than a judgement scattered through the code.

## References

- `crates/progeny/src/contract/name.rs`, `lower.rs` (`title_name`) and `dedup.rs`.
- `281aac6`; titles in PR #40.

# 15. The type engine covers the shapes real documents use, and degrades the rest to arbitrary JSON

**Status:** accepted · **Date:** 2026-07-26

## Context

JSON Schema can say far more than a Rust type can hold: `not`, `if`/`then`/`else`, `dependentSchemas`, `unevaluated*`, non-uniform `patternProperties`, mixed-type `enum`s, dynamic references.
A general JSON Schema to Rust library has to attempt all of it.
progeny's type engine has exactly one caller, and the corpus says which shapes real OpenAPI documents produce.

## Decision

Every schema is classified into a closed set of shapes: scalars, known formats, string enums, structs, maps, lists, tuples and fixed arrays, unions, optional wrappers, newtypes, and `Any` (`serde_json::Value`).
Classification is followed by tag settlement and admission passes over the whole shape graph, because whether a union may consume a tag depends on how its variants are used elsewhere.

- A construct outside that set keeps its keyword losslessly in the model and lowers to the nearest sound shape, often `Any`, with a `Degrade` diagnostic.
  The generated type then accepts more than the document allows, the same direction as tolerating unknown members.
- A schema that constrains nothing, such as `{}`, is `Any` by meaning and needs no diagnostic; a diagnostic is owed where declared meaning is lost.
- `allOf` is a merge, not inheritance: nested `allOf`s flatten, properties and requirements unite, constraints intersect, and a conflict degrades to `Any` naming the conflicting keywords.
  Keywords beside a `$ref` are a two-element `allOf`.
- A shape is keyed by the set of schemas whose constraints hold, which makes a `$ref` transparent; annotations stay out of the key, because `{$ref: Pet, description: …}` is the most common reference form and would otherwise fork a twin type at every use.
- Recursion is settled in finalization: cycles a decoder could go round without consuming input are retyped first, enum payloads are boxed, and the remaining cycles get a `Box` at a deterministic edge.
- `$dynamicRef` resolves as a plain `$ref`, with a diagnostic, because the corpus has none and scope machinery for zero callers is speculative.

## Consequences

Generating `Value` with a diagnostic is designed behavior, not a gap to fill speculatively.
The corpus is the evidence base for widening the set, and a widening lands behind the corpus gates.
`Value` compiles and accepts any payload, so a type quietly dissolving into it is invisible to compile and payload gates, which is why such a loss must be reported ([ADR 5](0005-silently-wrong-output-is-the-only-forbidden-failure.md)).

## References

- `crates/progeny/src/shape/` (notably `classify.rs`, `merge.rs` and `discriminate.rs`), `crates/progeny/src/resolve.rs`, `crates/progeny/src/contract/cycle.rs`.
- `281aac6`; the 2026-07-28 review fixes in `677ab05`; PRs #128 and #129 for cycles.

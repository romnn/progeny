# 1. A lossless model of the document, owned by progeny, not an interchange crate

**Status:** accepted · **Date:** 2026-07-26

## Context

A generator has to hold the document it reads before it can decide what to do with it.
The obvious choice is an existing interchange crate: `openapiv3` for the document, `schemars` or `typify` for its schemas.
An earlier generator built on `schemars` showed what that costs.
Its schema type was shaped after draft-07 and could not hold OpenAPI 3.1 input, so information was gone before any layer could judge it, and about 3,700 lines of `$ref` repair, re-translation and `allOf` reconciliation downstream compensated for it.

## Decision

progeny owns its document and schema model, and the model is a superset of what the pipeline interprets.

- Every node keeps the members it does not model, verbatim, beside the typed ones; the parser's fallthrough moves an unmatched member there rather than discarding it.
- Schemas live in an arena (`SchemaStore`) and refer to each other by copyable ids, so a recursive schema is ids that form a loop, with no shared-pointer graph.
- Where the grammar allows two spellings, the model records which was written (`type: "string"` against `type: ["string"]`), so the document can be written back exactly.
- Holding a member verbatim is not the same as giving it an address: `codat-accounting` writes 116 references into `definitions`, which a verbatim member could hold but not resolve.
  So `definitions` is modelled, and a schema elsewhere among the uninterpreted members is parsed as one when a `$ref` reaches it.
- `openapiv3`, `schemars` and `typify` are not dependencies.

The round trip is the executable form of the rule: for every corpus document, parsing the normalized value and writing it back yields an equal `serde_json::Value`.
Member order and formatting are out of scope, because JSON object order carries no meaning.
Reference resolution is a second, independent gate: every `$ref` resolves or is diagnosed, which the round trip alone cannot show.

## Consequences

The project carries a document model of its own and keeps it current with the specification.
In exchange, the model can hold documents from the future, and the questions the later stages ask of the corpus become queries over a model that holds everything.

## References

- `crates/progeny/src/doc/`, `crates/progeny/src/schema/`, `materialize` in `crates/progeny/src/resolve.rs`, `crates/progeny/src/harness/trip.rs`.
- The initial commit `b9b4268`; `281aac6` for `definitions`; `corpus/findings.md` for what the round trip measured.

# 2. Older dialects are normalized into OpenAPI 3.1 before the one parser

**Status:** accepted · **Date:** 2026-07-26

## Context

OpenAPI 3.0 schemas are a modified draft-05 subset, while 3.1 schemas are JSON Schema 2020-12, and Swagger 2.0 differs again.
A generator that accepts several dialects can parse each into its own model, or convert between them somewhere in the middle of the pipeline.
Both duplicate logic, and a conversion in the middle of the pipeline is where an earlier generator lost information.

## Decision

The parser accepts only the 3.1 dialect, and there is exactly one parser.
Older documents are rewritten into 3.1 form first, on the loaded `Value`, by `normalize`, which reports what it repaired and rejects a document it cannot read.

- `nullable: true` adds `"null"` to `type`, boolean `exclusiveMinimum`/`exclusiveMaximum` become numeric bounds, `example` becomes `examples`, and `format: byte` and `format: binary` become `contentEncoding` and `contentMediaType`.
  `binary` is kept on the property rather than removed, because in a multipart body it is the only mark of which property is a file.
- The normalizer walks the document by position, knowing where schemas live, instead of rewriting any object that has a `nullable` key; a pattern rewrite would corrupt extension payloads and examples that contain such keys innocently.
- A repair that is invalid in every version, such as the draft-04 tuple form `items: [A, B]` or a boolean bound in a document declaring 3.1, applies whatever version the document declares.
- The parser takes a `Normalized` value that only `normalize` constructs, so a 3.0 document cannot reach it.
  `Normalized` also keeps the dialect and the positions it moved, because a schema found later through a `$ref` is normalized when it is read ([ADR 1](0001-a-lossless-model-of-the-document-owned-by-progeny.md)).
- Swagger 2.0 joined on 2026-11-28 through the same edge: a 2.0 document is read as the 3.0 document it converts to.

A convergence gate checks the claim: pairs of a 3.0 or Swagger 2.0 document and a hand-written 3.1 equivalent must produce equal models, apart from the `openapi` member, and identical generated source.

## Consequences

Every stage after the normalizer sees one dialect.
A diagnostic or configuration key for a Swagger 2.0 document names a position in the OpenAPI 3.0 document it converts to, which a reader may have to map back.

## References

- `crates/progeny/src/normalize/`, `crates/progeny/src/harness/convergence.rs`, `corpus/convergence/`.
- The initial commit `b9b4268`; Swagger 2.0 in PR #221.

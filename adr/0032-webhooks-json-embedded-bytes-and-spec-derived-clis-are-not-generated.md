# 32. Webhooks, JSON-embedded bytes and spec-derived CLIs are deliberately not generated

**Status:** accepted · **Date:** 2026-07-30

## Context

A few features that other OpenAPI generators offer were decided against and have no other ADR to live in.
Each looks like a gap to a newcomer.

## Decision

progeny does not generate:

- **A CLI from the description, or a generic JSON Schema to Rust toolkit.**
  These were cut at the outset; the type engine has one caller ([ADR 4](0004-the-pipeline-runs-one-way-as-modules-of-one-crate.md)).
- **Webhooks.**
  They are carried losslessly in the document model and not rendered: an operation the caller cannot call has no place in the catalogue of operations it can.
- **In-JSON bytes as bytes.**
  `formats.bytes` applies to raw binary bodies only; a base64 or binary property inside JSON stays `String`, the text the wire carries, because turning it into bytes would silently choose a codec.

The other refusals live with the decisions they belong to: the positional interface in [ADR 34](0034-each-operation-takes-a-caller-built-params-struct.md), constraint enforcement in [ADR 30](0030-value-constraints-are-kept-and-reported-not-enforced.md), usage-directed derives in [ADR 25](0025-hand-written-serde-instead-of-derive-everywhere.md), inferred pagination in [ADR 28](0028-pagination-is-declared-never-detected.md), applied defaults in [ADR 21](0021-declared-defaults-are-documented-never-applied.md), client hooks and download streaming in [ADR 23](0023-the-client-is-built-on-a-supplied-reqwest-client-with-no-request-hooks.md), upgraded connections in [ADR 27](0027-the-server-is-one-api-trait-with-a-response-enum-per-operation.md), and the probe's recorder double in [ADR 22](0022-gates-run-serde-on-real-payloads-and-the-client-against-the-server.md).

## Consequences

Reopening one of these needs an ADR of its own.

## References

- The webhook note in `crates/progeny/src/api/operation/mod.rs`; `Formats` in `crates/progeny/src/config.rs`; "Small surface decisions" in `corpus/findings.md`.
- `5e18d94` for webhooks; `5879dd1` for bytes.

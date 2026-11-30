# 37. Every generated enum and union is open, with a fallback always called `Unknown`

**Status:** accepted · **Date:** 2026-09-14

## Context

An `enum` in a description lists the values a vendor sends today, and vendors add values.
A closed Rust enum turns one unexpected value into the failure of the whole payload that holds it, though the value was already on the wire.
`#[serde(other)]` reads an unknown string but drops it, so writing the value back changes the payload.

## Decision

Every enum and union generated from a schema is open, in both decoding modes and both directions.
The enums progeny generates for its own API, such as `operations::Operation`, `Route` and `Method`, are closed on purpose ([ADR 35](0035-every-generated-crate-carries-its-operations-as-data.md)).

- A string enum has a fallback variant holding the string of a value the description does not list; a data-carrying union has one holding, as a `serde_json::Value`, a payload whose tag names no variant or whose shape fits none.
- The fallback is written back as the same JSON value, which is the only reading that loses nothing.
- Under strict decoding too, a value the description does not list is kept in the fallback rather than refused, because keeping it loses nothing and writing it back is exact.
- Since 2026-10-17 the fallback is always named `Unknown`, and a declared value spelled `unknown` becomes `Unknown_`.
  Before, the fallback became `Unknown2` beside such a value, so its name depended on what else the enum declared, and a schema adding or dropping that value renamed it under every `match`.
- `anyOf: [{enum: [small, large]}, {type: string}]` is one string enum whose fallback the document itself declares (since 2026-10-18), rather than a union that degrades.

## Consequences

A consumer's `match` always has an `Unknown` arm to handle.
serde's derive has no encoding for an open string enum, so such enums take the hand-written path in every serde mode ([ADR 25](0025-hand-written-serde-instead-of-derive-everywhere.md)), and generated manifests require a serde release that supports the untagged fallback variant.
An open string enum reads every string, which the union rules have to account for when they ask whether one branch can mistake another's payload ([ADR 20](0020-a-union-is-read-by-what-tells-its-branches-apart.md)).

## References

- `ContractKind` in `crates/progeny/src/contract/mod.rs`; `RustIdent::declared_variant` in `crates/progeny/src/contract/name.rs`.
- `e066a91`; PRs #43 and #56.

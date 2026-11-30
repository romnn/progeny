# 38. JSON Schema impls are written from the contract, and caller derives declare what they read

**Status:** accepted · **Date:** 2026-10-13

## Context

Callers want more traits on generated types than progeny's own derive set, `schemars::JsonSchema` above all.
Derives that read `#[serde(...)]` attributes learn the wire format from them, and a type whose serde is fully hand-written carries none ([ADR 25](0025-hand-written-serde-instead-of-derive-everywhere.md)).
A `JsonSchema` derive on such a type would name members by their Rust names and see no tagging, so it would describe a different type than the one on the wire.
No attribute at all can describe an open enum's fallback or a union whose variants keep their own tag.
progeny's built-in derive set is therefore closed and attribute-blind, and at first `JsonSchema` was not offered.

## Decision

**JSON Schema impls** (`json-schema`, off by default) are written by hand from the wire contract, the way the serde impls are, never derived.
A schema names each member by its wire name, requires what the selected form requires (a strict form what the description requires, a read form nothing), describes a union the way it is tagged on the wire, and includes every open enum's fallback, so a value the type writes validates.
The impls cover every generated type the selected ones reach.
The impls are schemars 1.x's and describe every format, container and support type inline, so no schemars feature is needed.
A read form is described as the well-formed payload; the lenient decoder accepts more and reports it.

**Extra derives** (`extra-derives`) add derive macros progeny does not know, by derive path, on the types a rule selects and, unless the rule sets `nested = false`, everything those reach.
Each rule must state `serde-attributes`, with no default, because progeny cannot tell what a derive reads.

- `ignored`: the serde strategy stays as configured, and the caller vouches for the derive.
- `read`: every type the rule lands on takes the serde derive path, where the attributes are the wire contract, costing compile time on exactly those types; a rule is refused for the kinds no serde attribute can describe.

progeny's own derives are refused in `extra-derives`, since a second copy would conflict, and `schemars::JsonSchema` is pointed to `json-schema`.
Both features can sit behind a feature of the consuming crate.

## Consequences

The schemas agree with the bytes, which a derived impl could not promise.
A wrong `ignored` declaration is the caller's to answer for, and is the one place progeny takes the caller's word about the wire.

## References

- `JsonSchemaImpls`, `ExtraDerives`, `SerdeAttributes` and `Derive` in `crates/progeny/src/config.rs`; `crates/progeny/src/render/json_schema.rs`.
- `c04620b`.

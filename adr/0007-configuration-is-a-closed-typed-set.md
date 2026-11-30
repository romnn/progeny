# 7. Configuration is a closed, typed set with no pass-through

**Status:** accepted · **Date:** 2026-07-26

## Context

Generators commonly let a caller inject strings into the output: derive paths, `#[serde(...)]` attributes, type replacements with conversion code, or callbacks into generation.
An earlier generator did, and that is where its wire-contract bugs came from.
A caller's `rename_all` reached the output after the generator had already decided the type was eligible for a hand-written deserializer, so the two disagreed about the wire.

## Decision

`Config` is a closed set of typed values, each justified by a concrete client or server need, and it has no string-typed pass-through.

- Choices are enums: the date-time, UUID and byte crates, the map type, the serde strategy, the decoding mode, the packaging, unknown-member handling and a closed set of derives.
- Customization enters while the wire contracts are built, before any eligibility decision ([ADR 14](0014-every-type-has-one-frozen-wire-contract-and-renderers-make-no-decisions.md)), so every decision sees it.
- The format crates default to the dependency-free choice, `String` for timestamps and UUIDs, because a generated crate should not acquire a dependency the caller did not ask for.
- A key that names something in the document must resolve, and since `3c46f24` a type-keyed key that names nothing is an error.
  Type-keyed maps take a component name or a JSON Pointer, pagination takes a generated method name or an operation's pointer, and nullability overrides and media-type picks take pointers.
- A request stated for one named type that it cannot honour is an error, except where only the type's read form cannot take a derive, which is left off with a note.
- Explicitly rejected: arbitrary derive paths or attribute strings, arbitrary schema-to-user-type replacement, per-field serde attribute injection, and callbacks or hooks into generation.

The one door to caller-written Rust is `extra-derives` (2026-10-13), which takes derive *paths*, validated as paths, never attributes, and makes the caller rule on whether they read serde attributes ([ADR 38](0038-json-schema-impls-are-written-from-the-contract-and-derives-declare-what-they-read.md)).

## Consequences

An unsupported customization is a configuration parse error, not a latent code generation bug.
A feature request lands as a new typed key or an engine change behind the corpus gates, never as a pass-through.

## References

- `crates/progeny/src/config.rs` and its module docs, `Address` in the same file, `crates/progeny/src/api/pagination.rs`.
- The initial commit `b9b4268`; `3c46f24`; `c04620b`.

# 40. JSON Schema bundles have an entry point of their own

**Status:** accepted · **Date:** 2026-10-18

## Context

Some protocols publish a plain JSON Schema bundle rather than an OpenAPI document: draft-07 `definitions`, 2020-12 `$defs`, or namespaces nested in them, as JSON-RPC protocols and `schemars` export them.
The type layer would serve them unchanged, but `generate` takes an OpenAPI document, so a caller would have to wrap the bundle in a synthetic OpenAPI file, with every diagnostic then pointing into the wrapper.
progeny's public API is deliberately small, so a second entry point needs a reason.

## Decision

`generate_schemas(bundle, &SchemaInput, &Config)` reads a bundle directly, with the namespaces to search and the roots the caller exchanges.

- Each namespace member is a named type parsed where it sits, so a `$ref` in either spelling reaches it and diagnostics point into the bundle.
- Namespaces are listed in precedence order, so a name two of them define resolves to the first.
- Only what the roots reach is generated.
- A root's `Direction` (sent, received or both) stands in for the request or response position an operation would give it, seeding read forms, presence and tag settlement in place of operations.
- A bundle declaring draft-07 or earlier is read by that draft where it differs: keywords beside a `$ref` are dropped and `dependencies` is split, each reported as a `legacy-*` class.

## Consequences

The type engine serves a second kind of input without a second engine.
The public API gains `generate_schemas`, `SchemaInput`, `SchemaRoot` and `Direction`.

## References

- `crates/progeny/src/bundle.rs`; "JSON Schema bundles" in the README.
- PR #47; PR #72.

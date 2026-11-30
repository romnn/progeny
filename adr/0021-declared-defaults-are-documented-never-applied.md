# 21. Declared defaults are documented, never applied

**Status:** accepted · **Date:** 2026-07-27

## Context

A schema `default` looks like an instruction to fill in a missing member, and the usual rendering is `#[serde(default = "…")]`.
That attribute fills the member in on the way in, and the type then writes it on the way out.
The payload gate found the consequence on its first run: 60 example payloads across three documents came back carrying members they never had, and a generated client sent `force_refresh: false` on every request where the caller had said nothing.

## Decision

A declared default is never applied on deserialization.
OpenAPI's `default` is a statement about what the *server* assumes when a member is absent, not an instruction to the client, so applying it turns "the caller said nothing" into "the caller said `false`": a different request, sent silently.

- The value is stated in the member's doc comment instead.
- Nothing is lost by declining, because a non-required member reads its absence as such, as `None` or as `Presence::Omitted` ([ADR 18](0018-an-optional-nullable-member-collapses-onto-option-and-is-reported.md)).
- A default that provably does not fit its member's type is dropped from the contract with a diagnostic, by the same rule that judges examples (`shape::Fit`).

## Consequences

A caller who wants the server's assumption in hand reads it from the documentation, not from the value.
The generated types keep the difference between absent and sent.

## References

- `crates/progeny/src/render/types.rs`; the default check in `crates/progeny/src/contract/lower.rs`, using `crates/progeny/src/shape/fit.rs`.
- `5e18d94`; the unified value rule in `ad4bd9c`.

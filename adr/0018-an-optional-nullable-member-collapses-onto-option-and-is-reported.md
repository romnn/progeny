# 18. An optional and nullable member collapses onto `Option` by default, and is reported where it costs

**Status:** accepted · **Date:** 2026-07-26

## Context

A member that is both optional and nullable has three states on the wire: absent, `null`, and a value.
`Option<T>` has two.
The case is everywhere: 27,044 such fields across 58 corpus documents when it was counted by position.
A three-state type on every one of them makes every generated struct harder to use, for a distinction most callers never need.
The distinction matters for a request that updates a resource, where `null` means "clear this field" and absence means "leave it alone".

## Decision

By default such a member is `Option<T>`, and the contract records `Presence::OptionalNullable`, so the collapse is a decision the record carries rather than an accident.
It is reported as a `presence-collapse` diagnostic, aggregated per document.
Since 2026-07-27 the report says, per position, which half of the API each collapse costs: in a request body the caller cannot send an explicit `null`; in a response the caller cannot tell; in a type no operation's body reaches, nothing on the wire is affected.

Since 2026-08-26 the three states are available on request, as `support::Presence<T>` (`Omitted`, `Null`, `Value`):

- `preserve-optional-nullable = true` applies it to every such member;
- a `nullability-overrides` entry treats one property, by JSON Pointer and its declared type, as nullable even where the document does not say so, and generation fails if that pointer disappears, its declared type changes, or the document makes it nullable itself.

## Consequences

The default types are simpler than the wire, and the diagnostic says where that loses something.
Requests and responses share one type graph, so preserving presence globally also changes response types.
This ADR is where absent-versus-null lives; the defaults and decoding ADRs ([21](0021-declared-defaults-are-documented-never-applied.md), [36](0036-responses-decode-leniently-into-read-forms-by-default.md)) refer to it.

## References

- `Presence` in `crates/progeny/src/support/presence.rs`, `preserve_optional_nullable` and `nullability_overrides` in `crates/progeny/src/config.rs`, `crates/progeny/src/overrides.rs`.
- "What the API model found, and what it cost" in `corpus/findings.md`.
- `281aac6`; the per-position split in `5e18d94`; three-state presence in `c8e4888`.

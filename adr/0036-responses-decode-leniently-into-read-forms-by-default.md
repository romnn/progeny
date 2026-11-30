# 36. Responses decode leniently into read forms by default, and say what was tolerated

**Status:** accepted · **Date:** 2026-09-14

## Context

A description is a promise the vendor does not always keep, and responses are where it breaks first.
A member the description marks required arrives `null` in one record of ten thousand, an enum gains a value, a list holds one element of another shape.
A client that decodes exactly what the description declares fails the whole response over that one record, turning a description defect into an outage.
A request is different: it is data the caller builds, and a mistake there is answered with a `400` at once, to input the caller controls.
Decoding leniently but quietly would trade the outage for silently wrong data, the one forbidden failure mode ([ADR 5](0005-silently-wrong-output-is-the-only-forbidden-failure.md)).

## Decision

`decoding = "lenient"` is the default, and the two directions get different rules.

- A response decodes into a **read form** of its type: members optional and undeclared members kept, where a member that is absent, `null` or unreadable reads as missing, `None` or the three-state `Presence` of [ADR 18](0018-an-optional-nullable-member-collapses-onto-option-and-is-reported.md), and a list element that cannot be read is skipped.
- Every tolerated deviation is recorded by its place in the description and returned beside the value (`ResponseValue::degradations`), and an application can hand the client an observer that sees every degraded response in one place.
  A site is a generated constant, so only the generated crate can name a place in a report.
- A type reached from both requests and responses gets a strict form for requests and a read twin in `types::read` for responses; a type whose two shapes agree is shared.
  The client's signatures say which is which, and the caller never picks.
- Encoding stays strict, and the generated server decodes requests strictly and answers in read forms.
- In the JSON decode, only a body whose root is unusable, not JSON or not the declared root shape, is still an error; transport failures and the body size limit are errors as before.
  A paginated stream refuses a page degraded on the path to its items or cursor rather than dropping items quietly.

`decoding = "strict"` decodes responses as the description declares them, with one type per schema, apart from a body's separate multipart form, and no read forms, and fails a response a strict type refuses.
Enums and unions stay open in this mode too ([ADR 37](0037-every-generated-enum-and-union-is-open.md)), and undeclared members follow `unknown-fields`.
Switching changes the generated response types, so it is a choice made at generation, not a switch on a client; the client's shape stays the same, with an always-empty report.

## Consequences

A vendor's drift shows up as a report rather than an outage, and a consumer can tell an incomplete list from a complete one.
A type reached from both directions has two forms to keep in mind, and the lenient decoder ships in the support module, built on the buffered content tree of the hand-written serde path ([ADR 25](0025-hand-written-serde-instead-of-derive-everywhere.md)).
Under lenient decoding the report's vocabulary, `Site`, `Decoded` and `DegradationKind`, is public API of the generated crate.

## References

- `Decoding` in `crates/progeny/src/config.rs`; `crates/progeny/src/contract/reach.rs` and `twin.rs`; `crates/progeny/src/support/lenient.rs` and `degradations.rs`.
- `e066a91`; `bda3a25`.

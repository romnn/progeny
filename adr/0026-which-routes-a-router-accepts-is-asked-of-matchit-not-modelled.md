# 26. Which routes a router accepts is asked of `matchit`, not modelled

**Status:** accepted · **Date:** 2026-07-27

## Context

The generated server registers every operation's path template in an `axum` router, and `axum`'s router, `matchit`, panics at startup on a template it refuses or two templates that conflict.
Whether a template registers is not derivable from OpenAPI: `matchit` accepts `/Videos/{itemId}/stream.{container}` and refuses `/Videos/{itemId}/Trickplay/{width}/{index}.jpg`.
A parameter may have literal text before it in its segment, none after, and may not share a segment with another.
The rule also moves between patch releases: a probe against `matchit` 0.8.6 disagreed with the 0.8.4 that `axum` 0.8.9 resolved.
A model of the rule would be progeny's guess about someone else's tree, and both ways of guessing wrong are bad: a server that panics at startup, or routes dropped that would have registered.

## Decision

progeny asks the router.
At generation time it inserts each template into a real `matchit::Router`, every method's templates on one path tree as `axum` builds it, and believes the answer.

- `matchit` is a dependency of the generator for this reason.
- A few refusals are progeny's own, checked before the router is asked: `axum` 0.7 capture spellings (`:owner`, `*path`) and operations a query written into the path key cannot tell apart.
- A refused or colliding route loses its server handler and nothing else: the operation stays callable from the client, because only a router has to tell two routes apart.
- A `matchit` refusal is an `unregistrable-route` diagnostic that quotes `matchit` by name rather than paraphrasing it, because its one message covers cases it does not describe accurately.
- A template the client cannot fill at all, such as one with a variable no path parameter declares or a variable named twice, is a property of one operation and skips it entirely.
- `RegistrableRoute` has no public constructor, so a route the classifier refused cannot reach the server renderer.

## Consequences

The version coupling is real, and a test reads the lockfile and asserts that it holds a single `matchit`, so progeny and `axum` ask the same router; comparing major versions would not do, because the incompatible 0.8 and 0.9 share major version zero.
progeny's answer is only as current as the `matchit` it resolved, so a consumer on a newer one may find progeny was conservative, which costs a route named in a diagnostic rather than a server that will not start.
When the classifier landed in July 2026, it refused 216 operations across 10 documents, 99 of them `twilio-api-v2010`'s `.json` suffix after a path variable; later changes, such as serving operations a query in their path key tells apart, have lowered that.

## References

- `crates/progeny/src/api/registrable.rs`, `crates/progeny/src/api/route.rs`, the `matchit` entry in the workspace `Cargo.toml`.
- `ee73da2`; `7689fc8`; PR #210.

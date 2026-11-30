# 35. Every generated crate carries its operations as data

**Status:** accepted · **Date:** 2026-09-03

## Context

Applications keep tables keyed by operation: per-operation rate limits, metrics labels, authorization rules, a route-to-handler map in a test.
Keyed by strings, such a table silently goes stale when the description gains, loses or renames an operation.
The client and server already know the operation set, but each only as methods.

## Decision

Each generated crate has an `operations` module beside `types`, `client` and `server`, rendered from the same finalized API model, so the three cannot disagree.

- `operations::Operation` names each operation object the model kept, and `operations::Route` the ones a real router accepts, so code keyed on them is checked by the compiler against the description rather than by strings.
- One `static` table carries each operation's Rust name, method, path template and route; it is `static` rather than `const` because Clippy's `large_const_arrays` fires past 16 KiB, which `cloudflare`'s 3,200 rows exceed.
- The router registers every template through `Route::X.path()`, so the server and the reflection cannot register different templates.
  `Route::from_matched` maps what `axum` matched back to its route, and `from_matched_with_query` where the description tells two routes apart by a query written into one's path.
- The module is emitted whenever there are operations, whatever `emit` says, in all three packagings; a workspace puts it in the types crate and both edge crates re-export it.

Always-on was a measured choice.
The bound set for it was no member past a 10% regression and the `cloudflare` and `github-31` types members within 3% CPU; on the quick tier the types members moved by −3.0% to +3.5% CPU on the large documents, with a worst case of 0.12 s on a small one, so the fallback of an `emit.operations` switch was not taken.

## Consequences

A types-only consumer pays a small table per crate.
The lenient client's observer reports degradations by `operations::Operation` rather than by a string ([ADR 36](0036-responses-decode-leniently-into-read-forms-by-default.md)).

## References

- `crates/progeny/src/render/operations.rs`; "The operations reflection, measured" in `corpus/findings.md`; "Operations as data" in `docs/content/docs/generated-code.md`.
- `fbb2d31`; `0a69272`; `aef62b7`; PR #210 for query-selected routes.

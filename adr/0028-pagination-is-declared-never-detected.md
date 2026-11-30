# 28. Pagination is declared, never detected

**Status:** accepted · **Date:** 2026-07-27

## Context

A stream over a paginated listing saves every caller the same loop, and pagination is everywhere: 62 of the 78 corpus documents declare a cursor-like query parameter on a `GET`.
Nothing about it generalizes.
The cursor parameter is called `offset` 541 times, `page` 319, `cursor` 213, `after` 198, and on through `page_token`, `page[size]`, `PageToken` and `page[cursor]`; the response side has `next`, `next_page`, `has_more`, `next_cursor`, `NextToken` and a `Hasmore`.
`Link` headers appear in two documents.
An earlier generator detected pagination from vendor extensions, and that did not carry over to other vendors.

## Decision

Pagination is a typed, per-operation declaration in the configuration, keyed by the operation's generated method name or its JSON Pointer: the cursor query parameter (by its wire name), the dotted path to the next cursor in the success response, and the dotted path to the page's items.

- Every name is resolved against the document before anything renders; one that does not resolve stops generation, because the caller stated an intent about a specific operation and a silent no-op would be the worst option.
- The next cursor must be optional, because its absence is the only thing that ends a stream, and the operation needs exactly one arm the client decodes as success, because with two nothing says which variant is a page.
  Both are refusals rather than a convention the declaration did not state.
- The client gains a `stream()` beside the operation's plain call, never instead of it.
- Under lenient decoding a stream refuses a page degraded on the path to its items or cursor rather than dropping items quietly.

## Consequences

A consumer who wants streams over many operations writes many declarations, for example 205 for `github-31`.
That is the price of refusing to guess, and it is why the plain call always remains.

## References

- `Pagination` in `crates/progeny/src/config.rs`, `crates/progeny/src/api/pagination.rs`, "Pagination: ubiquitous, and no two documents agree" in `corpus/findings.md`.
- `ee73da2`; the lenient rule in `e066a91`.

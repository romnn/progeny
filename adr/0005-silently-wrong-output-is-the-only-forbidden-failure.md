# 5. Silently wrong output is the only forbidden failure, so every deviation is a diagnostic

**Status:** accepted · **Date:** 2026-07-26

## Context

Real published descriptions are broken in recurring, classifiable ways: dangling references, unions nothing tells apart, examples that contradict their own schemas.
A generator can refuse such documents, patch each symptom as it appears, or generate something plausible.
An earlier generator handled them as accumulated patches.
Plausible output is the worst of the three, because it compiles and then reads or writes the wrong data at run time.

## Decision

Tolerance is a designed feature with three parts.

- **Four actions.**
  *Reject* means the document is unusable and there is no output; it is total, with no partial rejects.
  *Repair* is a fix whose meaning is evident, such as renaming colliding operation ids.
  *Degrade* represents less precisely than asked, soundly, such as a union nothing tells apart becoming `serde_json::Value`.
  *Warn* leaves generation unaffected.
- **A closed catalogue.** `BreakageClass` has no catch-all variant, so a new way for documents to break needs a new variant, which forces a decision on its action and its aggregation.
  A test reads the classes out of the enum and requires each to have a fixture that produces it, or a stated reason why it is verified elsewhere.
- **A record for every deviation.** `generate` returns `Result<Output, RejectError>`, and `Output` carries the diagnostics.
  Every report goes through one function, `Ctx::report`, which owns aggregation.

A class that fires thousands of times folds occurrences into fewer records with a count, because a snapshot nobody can read is no review gate.
Generating less, with a diagnostic, always beats generating something plausible.
A degradation degrades the smallest thing it can: a dangling reference to a response degrades that response's body, not the operation, and an optional parameter progeny cannot serialize is omitted while an operation whose required parameter cannot be serialized is skipped.

## Consequences

Every corpus document has a reviewed diagnostics snapshot, so a change that degrades more shows up as a diff ([ADR 10](0010-vendor-documents-are-fetched-pinned-and-never-committed.md)).
Findings that do not fit the four actions still have to be given one, which is the point.
The rule also decides questions outside the type layer, such as declared defaults ([ADR 21](0021-declared-defaults-are-documented-never-applied.md)) and value constraints ([ADR 30](0030-value-constraints-are-kept-and-reported-not-enforced.md)).

## References

- `crates/progeny/src/diag/`, `crates/progeny/src/catalogue.rs`, and the "Three properties" section of the crate docs in `crates/progeny/src/lib.rs`.
- The initial commit `b9b4268`; the catalogue fixtures in `56cef36`.

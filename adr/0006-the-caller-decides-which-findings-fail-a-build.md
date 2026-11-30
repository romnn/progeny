# 6. The caller, not the library, decides which findings fail a build

**Status:** accepted · **Date:** 2026-07-26

## Context

Whether a degradation is acceptable depends on who is generating.
A team exploring a broken vendor description wants output; a team generating its own API in CI wants any degradation to fail the build.
A library that decides this alone, or through a single strictness flag, serves one of them.

## Decision

A successful `generate` returns every diagnostic it produced in `Output`, and strictness is the caller's policy.
`Config::deny` names the actions and breakage classes that fail the build; the CLI and a build script evaluate it.
A rejection is different: it returns a `RejectError` with its reason, detail and location, not the findings gathered before it.

Since 2026-10-17 a policy can also accept reviewed findings, as `[[deny.accept]]` entries naming a class, an action and an exact JSON Pointer, with an optional reason.

- An entry is matched against each occurrence before aggregation, so an unreviewed occurrence is denied however many of its class the document has.
- Accepted findings stay in the output, flagged.
- An entry that matches nothing is returned in `Output::unmatched_accepts`, and the CLI fails on it, so stale acceptances do not pile up.

## Consequences

A vendored document with a few known degradations still fails on the next one.
Tooling always sees the full set of findings of a successful generation.

## References

- `Deny` and `Accept` in `crates/progeny/src/config.rs`, `RejectError` in `crates/progeny/src/diag/mod.rs`.
- The initial commit `b9b4268`; accepted findings in PR #36.

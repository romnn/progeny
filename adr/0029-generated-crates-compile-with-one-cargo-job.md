# 29. Gates compile a generated crate with one cargo job, and CI compiles one document at a time

**Status:** accepted · **Date:** 2026-07-29

## Context

The largest generated crates need more rustc memory than a hosted CI runner can give two of them at once.
`cloudflare` needs about 9.3 GiB of rustc for its library on the hand-written path and 14.7 GiB on the derive.
`cargo clippy --all-targets` compiles a crate twice, as the library and as the test binary, and at cargo's default parallelism both run together, which is more than a 16 GB runner holds.
From the day the compile gate landed, every `conformance corpus` job died: exit 143 with "the runner has received a shutdown signal" and no rustc output, or the 45-minute timeout while it swapped.

## Decision

Two controls, one per source of parallelism.

- **Within a crate.** The shared constructor every corpus gate builds its cargo invocation from sets `CARGO_BUILD_JOBS=1`.
  It is set once there rather than per call site, because the rule is about what the corpus holds, and a gate added later would otherwise reintroduce the failure by omitting it.
  That covers the compile gate, payloads, the probe, the example and the differential harness; the compile benchmark sets its own compiler job count.
- **Across documents.** The corpus runner can check several documents at once, and CI passes `--jobs 1` to the compile and payload steps, rather than leaving it to the free memory the default reads.
  A developer machine may choose more.

## Consequences

Serializing trades wall clock for finishing at all, so the corpus jobs' timeouts are sized for the serial cost: 120 minutes per pull-request part and 720 for the nightly full corpus.
The derive rendering of `cloudflare` still did not fit as one crate, which [ADR 31](0031-one-crate-by-default-with-a-workspace-and-a-module-on-request.md) resolved by packaging it as three.

## References

- `cargo` in `xtask/src/generated.rs`, the job budget in `xtask/src/corpus.rs`, the `corpus` jobs in `.github/workflows/test.yaml`.
- `03bb8ef`; `f7a2f57`; PR #58 for parallel documents.

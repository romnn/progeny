# 11. Pull requests compile a reviewed tier, and the whole corpus compiles nightly

**Status:** accepted · **Date:** 2026-07-26

## Context

The model-level checks (round trip, convergence, snapshots, determinism) are cheap.
Compiling and linting a generated crate per document is minutes to hours.
Sampling silently would let a shape that occurs once hide forever.

## Decision

The model-level checks run over every document a run selects: on a pull request, every pinned and committed document ([ADR 10](0010-vendor-documents-are-fetched-pinned-and-never-committed.md)).
The expensive per-document gates run over a fixed quick tier on every pull request, and over the whole manifest nightly and on demand.

- The tier lives in one reviewed file, `corpus/tier.toml`, chosen to cover the three dialects, both serialization formats and the constructs that break generators, and every member is pinned or committed.
- The corpus runner prints what the tier skipped; nothing is sampled silently.
- The full compile, `corpus:compile:all`, landed on 2026-07-27 after `weather-gov`'s client was found not to compile for a whole stage, a one-in-seventy-eight shape the tier could not see.
- In the nightly run a live document that cannot be fetched is counted as unavailable rather than failing the run; a pinned or explicitly named one that is unavailable fails it.
- The pull-request corpus job runs as three parallel parts, one per rendering it compiles, since 2026-11-21, because one job running them in turn took over an hour.

The nightly run is a `schedule` trigger on the `test` workflow, kept for this one job.

## Consequences

A defect in a shape outside the tier can land and show up the next morning.
The tier is a budget, not a sample, and growing it is a deliberate edit to one file.

## References

- `corpus/tier.toml`, the `corpus` and `corpus-full` jobs in `.github/workflows/test.yaml`, the availability rule in `xtask/src/corpus.rs`.
- The initial commit `b9b4268`; `ee73da2` for the full compile; PR #174 for the split.

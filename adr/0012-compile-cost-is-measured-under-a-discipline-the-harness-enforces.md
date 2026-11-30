# 12. Compile cost is a measured product property, under a discipline the harness enforces

**Status:** accepted · **Date:** 2026-07-26

## Context

A generated crate is compiled in its consumer's build, on their machine, every time they build.
Claims about what a code shape costs to compile tend to become folklore: a number measured once, under unknown load, and repeated as fact.
progeny's history has one: a types-only saving was once quoted as if it were the end-to-end number for a full client, and had to be corrected.
A benchmark recorded on a busy machine is worse than none, because nobody who finds the number later can tell whether it holds.

## Decision

The compile cost of generated crates is measured from the first commit, by `cargo xtask bench-compile`, and the harness enforces its own discipline.

- Variants are `Config` points, primarily the derive against the hand-written serde strategy, measured A-B-B-A, recording CPU time and peak RSS.
- Since `14dbf5a` every entry records how it falls short of the discipline and its scope, which renderers were in the crate, and `--check` refuses a short entry or a comparison across scopes as a basis.
  Scope matters because serde is a shrinking share of a crate as client and server code is added.
- Later commits made the harness hold the discipline when it records a baseline, not only when it compares one; the exact load, repetition, pressure and spread rules live in `xtask/src/bench/`.
- Results live in `corpus/baseline.toml` in git, so the history is reviewable.
- Since 2026-10-18 a workflow on `main` also records the cost per commit on GitHub Pages and fails a variant that kept fewer than two repetitions.
  Since 2026-11-22 it also records valgrind profiles, whose instruction and heap counts no runner processor changes, and keeps CPU time as one series per processor model.

## Consequences

Recording a baseline needs an idle machine, and CI timing only shows trends, which is why the valgrind counts exist beside it.
Design decisions that trade compile cost, such as the serde strategy ([ADR 25](0025-hand-written-serde-instead-of-derive-everywhere.md)) and workspace packaging ([ADR 31](0031-one-crate-by-default-with-a-workspace-and-a-module-on-request.md)), cite these numbers.

## References

- `xtask/src/bench/`, `corpus/baseline.toml`, `.github/workflows/bench.yaml`, the dashboard at `/bench/` on the documentation site.
- The initial commit `b9b4268`; `a0b48d3`; `14dbf5a`; `4a447d0`; `f22444c`; PRs #53, #83 and #172.

# 13. Repository automation is an `xtask` crate at the repository root

**Status:** accepted · **Date:** 2026-07-26

## Context

progeny's own validation is substantial work, far beyond what shell scripts in a task runner can hold.
It fetches and verifies the conformance corpus, runs the corpus gates, generates crates and payload tests and compiles them, drives a generated client against a generated server, benchmarks compile and runtime cost, re-records snapshots, and checks the library's module layering.
That work needs the library itself, typed arguments and tests of its own, and it does file and network I/O the library must not ([ADR 33](0033-the-library-does-no-io-and-progeny-cli-is-the-front-end.md)).

## Decision

Repository automation lives in Rust, in a workspace member named `xtask`, following the cargo-xtask convention.

- It sits at the repository root as `xtask/`, not under `crates/`, because it is development tooling and not a published crate (`publish = false`).
- It is run as `cargo xtask …` through the alias in `.cargo/config.toml`, which runs `cargo run --package xtask --`.
  The tasks in `taskfile.yaml` call `cargo run -p xtask --release --` instead, which builds it with the release profile.
- It owns the harness's file and network I/O, and consumes the library through its public API and the `harness` feature, which is not public API.

## Consequences

The workspace members are `crates/*` plus `xtask`.
xtask builds with the workspace and follows its lints, so its code gets the same review as the library's.

## References

- `xtask/`, the `members` list in `Cargo.toml`, the `xtask` alias in `.cargo/config.toml`, `taskfile.yaml`.
- The initial commit `b9b4268`, which introduced `xtask` with `corpus`, `bench-compile` and `lint-layers`.

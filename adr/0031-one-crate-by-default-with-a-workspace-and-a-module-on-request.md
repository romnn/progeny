# 31. One crate by default, with a three-crate workspace and an `include!` module on request

**Status:** accepted · **Date:** 2026-07-29

## Context

Generated output can be packaged three ways, and each serves a different consumer.
A complete crate is one artifact with one version.
A build script cannot emit crates, because Cargo resolves the dependency graph before build scripts run, so a build script needs a single module to `include!`.
Neither of those helps with large descriptions: rustc's peak memory scales with the crate, and `cloudflare`'s generated crate needs 9.10 GiB in one rustc invocation on the hand-written path and 14.7 GiB, measured under memory pressure, on the derive.
Its consumers pay that on their own machines, and the `client` and `server` features do not help them in a workspace.
Cargo unifies features per build, not per dependent, so a domain crate that wants only the wire types still links `reqwest`, `axum` and their generated source as soon as another member of the build turns those features on.

## Decision

`packaging` has three values, and `crate` is the default.

- **`crate`**: a manifest and a `src` tree, with the client and server behind `client` and `server` features, so a consumer building it alone pays only for the half they use.
- **`module`**: one file of the same content, to `include!` from a build script or to check in; it is edition 2024 source, so the including crate must be too.
- **`workspace`** (since 2026-07-29): a `<name>-types` crate, plus `<name>-client` and `<name>-server` crates for the halves that are emitted.
  The types crate has no HTTP features at all, so nothing can be unified into it; a crate boundary is per-dependent by construction, and a feature flag can never be.
  The support runtime splits with its consumers: the buffered serde machinery stays with the types, the HTTP client runtime goes to the client, and the router and response helpers to the server.
  The edge crates pin the exact generated version of the types crate, which publishes first.

A hand-made split of `cloudflare` needed no edits to the emitted source and found no orphan-rule obstacle, which is why it is the same renderer with different crate roots.
One renderer produces all three; packaging is a `Config` choice in the library, so a build script can produce any of them without the CLI.

## Consequences

Measured on the quick tier of 2026-07-30, `workspace` cut the worst single rustc peak by 44–63% on every non-trivial document (`cloudflare` 8.82 → 3.70 GiB) and cost 61% more sequential wall time for three cargo invocations instead of one, which is why it stays opt-in.
It also lets the derive rendering of `cloudflare` fit a hosted CI runner, which retired the CI exclusion added for it on 2026-07-29.
The types crate also holds the `operations` module ([ADR 35](0035-every-generated-crate-carries-its-operations-as-data.md)).

## References

- `Packaging` in `crates/progeny/src/config.rs`, `crates/progeny/src/render/manifest.rs`, "Workspace packaging for large descriptions" in `corpus/findings.md`.
- Crate and module packaging in `5e18d94`; workspace packaging in `551ddca`; its costs in `4a447d0` and `2c241d5`; the CI exclusion in `f7a2f57`.

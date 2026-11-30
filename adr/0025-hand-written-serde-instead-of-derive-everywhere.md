# 25. Hand-written serde implementations instead of `#[derive]` everywhere

**Status:** accepted · **Date:** 2026-07-27

## Context

The obvious way to generate serde support is `#[derive(Serialize, Deserialize)]` on every type, with `#[serde(...)]` attributes for wire names, tagging and skipping.
It is correct, familiar, and costs progeny nothing to write.
It is expensive for the consumer.
What a crate costs to type-check scales with function bodies after macro expansion, not with source lines, and the derive expands to many: 9 bodies for a 3-field struct, 8 for a 3-variant fieldless enum and climbing with every variant, and 1 for an untagged enum.
Generated crates are large, and the consumer pays this on every build.

## Decision

By default (`serde-impl = "hand-written-where-eligible"`) progeny writes the serde implementations itself where that pays, and derives the rest.
Which strategy a type gets is one exhaustive function over its contract ([ADR 14](0014-every-type-has-one-frozen-wire-contract-and-renderers-make-no-decisions.md)), and where the line falls was set by counting bodies, not by symmetry.

- **Structs** get a buffered `Deserialize`: members are collected into a buffer, then assigned, by a small per-type body over generic machinery shipped once in the support module.
  This is the whole win: 3 bodies per struct against the derive's 10, measured when the path was built.
- **String enums** get a fieldless deserializer that resolves the variant from the string alone, with no buffering, so they work with any format.
- **Data-carrying enums, newtypes, tuples and aliases stay derived.**
  The untagged derive is already one body, so converting it would cost compile time, and internally tagged enums are few (22 against 2,738 untagged ones over the corpus, as `corpus/findings.md` records them), in the corner of serde most likely to produce a subtle difference.
- `Serialize` is usually hand-written beside a hand-written `Deserialize`.
  That saves no bodies (the derive is one either way) but skips a proc-macro invocation per type, which an earlier generator measured as a peak memory saving, and it means such a type carries no `#[serde(...)]` attributes at all, since they are helper attributes of the derive and do not resolve without it.
- Some kinds are hand-written in every mode, because no derive encoding fits them: a union whose variants keep their own tag in the payload and an open string enum that keeps an unlisted string, both halves; and a keyed enum's `Deserialize`, whose derive would also read a unit variant from an object and write it back as a string, while its `Serialize` stays derived with serde attributes.

The hand-written path must behave like the derive.
The differential harness compares both renderings of one fixture, including their error messages against the serde version in the lockfile (equal apart from a documented position difference in buffered member errors), duplicate-key rejection (buffered members are an association list, never a map, which would keep the last silently), an absent key read as `None` for a bare `Option`, and an end check after replaying a fixed-arity sequence or a map.
Replaying buffered content makes progeny the format, so it has to notice leftovers on its own behalf.

## Alternatives considered

- **Derive everywhere.** Correct and simple, and measurably slower to build: against it, the hand-written path uses 65–67% less CPU and 47–55% less peak RSS on the type layer, and 31–44% less CPU and 22–37% less peak RSS over the full generated types, client and server.
- **The hand-written path behind a flag.** Rejected because the compile-time saving is the point of generating this code at all, and a payoff behind a flag is not one.
- **Hand-writing every kind, for symmetry.** Rejected by the body counts above; untagged unions are many in the corpus and would get slower.
- **Usage-directed derives**, emitting only the half of serde a type needs.
  Rejected: the expected prize assumed 3 bodies for `Serialize` and it measured 1, the payload gate round-trips both directions of every type and would lose its check, and workspace packaging ([ADR 31](0031-one-crate-by-default-with-a-workspace-and-a-module-on-request.md)) attacks the same cost with a crate boundary instead of a wire-semantics change.
- **A non-generic `assemble` body**, to save one more generic body per struct.
  Tried on 2026-07-30 and reverted: about 2% less CPU and no material memory change.

## Consequences

The buffered path requires a self-describing format such as JSON, YAML or TOML, and it costs runtime: on the quick-tier payloads plus a deep fixture it measured 3.25× the derive's wall time on valid input, 1.89× the allocations and 3.47× the peak heap, against published budgets of 4.5×, 2.25× and 4×.
The derive therefore stays reachable for good, one setting away (`serde-impl = "derive-always"`), for formats such as `bincode` or `postcard` and as the one-flag A/B the differential harness and the benchmarks need.
Both paths run over the corpus, because a path nobody runs is not one: the first corpus run of the hand-written path failed on all eight tier documents.
Fully hand-written types carry no serde attributes, so any other derive that reads them would describe a different type than the wire; that is why progeny's own derive set is attribute-blind and JSON Schema impls are written from the contract ([ADR 38](0038-json-schema-impls-are-written-from-the-contract-and-derives-declare-what-they-read.md)).
The lenient decoder of the read forms is built on the same buffered content tree.

## References

- `SerdeImpl` in `crates/progeny/src/config.rs`, `decide` in `crates/progeny/src/contract/finalize.rs`, `crates/progeny/src/render/serde_impl.rs`, `crates/progeny/src/support/buffered.rs`.
- `corpus/baseline.toml`, `corpus/runtime.toml`, `corpus/assemble.toml`, "Records are positions; types are what survives dedup" in `corpus/findings.md`, the README's caveat on self-describing formats.
- The spike in `281aac6`; the default in `ee73da2`; the runtime budget in `67fe0ee` and `ec75efd`; map replay in `6385ce4`; the assemble experiment in `ac9440b`.

# 14. Every type has one frozen wire contract, and renderers make no decisions

**Status:** accepted · **Date:** 2026-07-26

## Context

A generated type's serialized behavior is decided by many facts: wire names, presence, tagging, unknown-member handling, arity, defaults, the chosen serde strategy.
If those facts are scattered between a type model and the renderers, two renderings of one type can disagree.
An earlier generator had two bugs of this kind.
A customization changed a serde-relevant fact after the code deciding whether a hand-written deserializer was legal had already run, and a fixed-arity check was dropped while content was buffered.

## Decision

Every generated type is described by exactly one wire-contract record, `TypeContract`, and every renderer reads it instead of the schema.

- The record holds the facts the renderers need about serialization as data: wire names, presence, tagging, unknown-member policy, arity, typed derives and the serde strategy.
- Customization from `Config` is applied while contracts are built, before eligibility is decided, so a caller's rename or derive is visible to the code that decides whether a hand-written deserializer is legal.
  With no later phase that mutates a contract, the first historical bug has no place to happen.
- `TypeContract` has private fields and no public constructor; only finalization (`finalize::run`) builds one, consuming the provisional forms and the `Config`.
- The serde strategy is one `decide()` function matching every contract kind with no wildcard arm, so a new kind does not compile until someone rules on its strategy; a new field on an existing kind needs no such ruling.
- Renderers are functions from finalized records to tokens; serde attributes, hand-written impls and doc comments are all renderings of the record.

Arity is data on the record, but the record cannot make a renderer use it: the buffered sequence end check was missing from the first hand-written implementation and was found by reading the specification against the code ([ADR 25](0025-hand-written-serde-instead-of-derive-everywhere.md)).
That half is held by the differential harness's replay tests, not by types.

## Consequences

Adding a serde-relevant fact means adding it to the record and to the renderers that read it.
The record is internal and reshaped freely, because the type engine has no public API ([ADR 4](0004-the-pipeline-runs-one-way-as-modules-of-one-crate.md)).

## References

- `crates/progeny/src/contract/`, notably `finalize.rs`, and `crates/progeny/src/render/`.
- `281aac6`, which introduced contracts and the types renderer; the end check in `ee73da2`.

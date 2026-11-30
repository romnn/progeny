# 3. YAML is read from libyaml-safer's events, and progeny resolves the scalars

**Status:** accepted · **Date:** 2026-07-26

## Context

Most published descriptions are YAML, and a YAML loader makes three decisions that cannot be undone afterwards.
Which scalars are booleans: YAML 1.1 reads `y`, `n`, `on` and `off` as booleans, which turns one corpus document's `required: [x, y]` into `required: [x, true]`.
What a number's literal was: `1` and `1.0` are different defaults to render.
Which keys are strings: `200:` under `responses` is an integer key in YAML.

The candidates were the pure-Rust YAML 1.2 parsers and a port of libyaml.
Running the corpus through both decided it.
The pure-Rust parsers reject `netbird`, whose `enum: [` closes its flow sequence at the key's own indentation; that is strictly at fault and universally accepted, and refusing a document every other tool reads is the worst outcome available.

## Decision

progeny loads YAML with `libyaml-safer`, from its event stream rather than a YAML value type.
The parser reports each scalar's raw text, style and tag, and progeny's loader resolves them with YAML 1.2 core-schema semantics.

- `y`, `n`, `on`, `off` and `=` stay strings.
- A number keeps its literal text, as far as the build's number handling allows ([ADR 39](0039-exact-number-literals-are-an-opt-in-feature.md)).
- Scalar keys are stringified with their canonical JSON rendering; non-scalar keys are rejected.
- Anchors, aliases and merge keys are resolved in the loader, because they are a serialization artifact rather than document semantics.
- A document whose last line has no line break gets one before parsing, and the one observable effect, a newline kept by clip chomping, is diagnosed.
- The parse runs inside a panic boundary, the only one in the crate, because the port panics on a few adversarial inputs and a panic is a rejection without a diagnostic.

## Consequences

progeny reads the documents other tools read, with 1.2 semantics despite the lenient parser.
The loader owns scalar resolution, which is code a YAML value type would otherwise provide.

## References

- `crates/progeny/src/load/yaml.rs` and the `libyaml-safer` entry in the workspace `Cargo.toml`.
- The initial commit `b9b4268`.

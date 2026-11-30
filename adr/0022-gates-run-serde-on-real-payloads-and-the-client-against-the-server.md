# 22. Gates run serde on real payloads, and the generated client against the generated server

**Status:** accepted · **Date:** 2026-07-27

## Context

A generated crate that compiles, round-trips its document and matches its snapshot can still read or write the wrong bytes.
The first review of the union rules found five defects of that kind, each green under every gate the project then had.
`serde_json::Value` compiles and accepts any payload, so a compile gate cannot see a type that quietly became arbitrary JSON.
An idempotence check, `serialize(deserialize(x))` against a second round of itself, passes a member dropped uniformly on every read; an earlier generator lost a required, nullable member that way.

## Decision

A claim about how a payload deserializes is not tested by a crate that compiles, so the gates run the generated code.

- **Payload round trips** (`xtask payloads`) generate a crate, then generate a test into it that checks the document's example payloads.
  Each checked payload must come back equal to the *original*, adjusted only by documented rules: members the shape does not declare, the presence collapse, captured members and formatted values.
  An example that contradicts its own schema is counted as a vendor defect per example rather than by skipping a document, and positions the gate cannot check are counted and printed, because a gate that omits silently reads as coverage it does not have.
- **The example** (`xtask example`) generates one description's client and server, starts the server on a socket, and calls it; it found path parameters read from the wrong place and non-string parameters refused in its first minute.
- **The probe** (`xtask probe`) does the same for any document, with a recorder double and a driver synthesized from the contracts, driving the servable operations and naming every one it skips.
  The recorder stays harness infrastructure, not a product: shipping it would commit public storage, assertion and server-lifetime APIs that no consumer has asked for.
- **The differential harness** (`xtask differential`) compares the hand-written and derive serde strategies on one fixture, including their error messages, which must match apart from a documented position difference, and adversarial raw JSON a `Value` cannot hold, such as duplicate keys.

## Consequences

The two halves of the wire probe can agree with each other and both be wrong against the world, so a non-JSON body needs a fixture that pins wire bytes; a 2026-07-29 audit found exactly that case.
These gates compile generated crates, so they run under the one-job rule ([ADR 29](0029-generated-crates-compile-with-one-cargo-job.md)).

## References

- `xtask/src/payloads.rs`, `example.rs`, `probe.rs`, `differential.rs`; `crates/progeny/src/api/payload.rs`, `crates/progeny/src/harness/probe.rs`; `corpus/example/`, `corpus/differential/`.
- `5e18d94` (payloads), `ee73da2` (example), `dc01cd5` (probe), `c919b82` (wire-byte fixture), `5879dd1` (the recorder kept private).

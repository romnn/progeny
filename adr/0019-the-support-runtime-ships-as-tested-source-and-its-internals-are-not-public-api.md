# 19. The support runtime ships as tested source, and its internals are not public API

**Status:** accepted · **Date:** 2026-07-26

## Context

Generated crates need runtime code that does not vary per document: the buffering machinery behind the hand-written deserializers, parameter style serializers, the lenient decoder, the HTTP client runtime, the server's request reading and rejection plumbing.
It could be token-generated beside the types, or published as a runtime crate every generated crate depends on.
Token generation is complexity with no input.
A runtime crate is a second published API whose versions must match every generator release, and it puts progeny's internals in every consumer's public dependency graph.

## Decision

The runtime is a set of static source files in the progeny tree, `crates/progeny/src/support/`, from which each generated crate gets a `support` module.

- The same files compile as part of progeny and are unit-tested there, so the code progeny tests is the code it ships.
  Files that name an HTTP crate (`http.rs`, `router.rs`, `credentials.rs`) compile under `cfg(test)` against dev-dependencies, which is why `axum`, `reqwest` and `time` are dev-dependencies of the library.
- Rendering selects the pieces a crate needs and strips tests, and omits the module when nothing needs it; a configured value such as the request body ceiling is rewritten into the shipped constant rather than templated.
- In a generated crate the module is `#[doc(hidden)]` and its items are `pub(crate)` wherever possible.
  The support types a consumer names in public signatures, such as `Presence`, `Upload` and the degradation report, are public API like any other generated type.
- Composition is checked: each file's inner attributes must stay valid when files are nested into one module, and a test asserts the composed module parses with and without the client half.

## Consequences

Generated crates have no runtime dependency on progeny, and a generated crate's behavior is fixed by the progeny version that wrote it.
A fix to the runtime reaches a consumer only when they regenerate.
The runtime's implementation internals can change in a patch release; the types consumers name cannot ([ADR 42](0042-a-patch-release-keeps-every-users-code-compiling.md)).

## References

- `crates/progeny/src/support/mod.rs` and the files beside it; `support_module` in `crates/progeny/src/render/mod.rs`.
- `281aac6`; the HTTP runtime in `5e18d94`.

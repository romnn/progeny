# 34. Each operation takes a caller-built params struct

**Status:** accepted · **Date:** 2026-08-23 · **Supersedes:** the builder interface the client was first rendered with in `5e18d94`

## Context

A generated client method needs the operation's inputs: path, query, header and cookie parameters and a body.
Positional arguments were ruled out from the start, because they break source compatibility whenever a description adds an optional parameter.
The client was first rendered with a builder, `client.get_pet().id(5).send()`, where every input was a setter and a missing required input could only be caught at `send()`, at run time.

## Decision

Since 2026-08-23, an operation that takes input gets a `FooParams` struct, and its client method takes one: `client.get_pet(GetPetParams { id: 5, expand: None })` returns a `FooRequest` whose `send()` performs the call.

- A required input is a plain field and an optional one an `Option`, and the struct literal is the only constructor.
- So a missing required input, or one the description adds later, is a missing-field compile error at every call site rather than anything at run time.
- The request carries what the description does not declare: extra headers through `.header(...)`, a response body limit, `keep_raw_body()`, and `send`, with `stream()` beside it for a declared paginated operation.
- A request body declared under several media types gets one method per further type, suffixed `_json`, `_multipart` and so on, beside the primary one that keeps the operation's bare name.
- A per-operation response type is emitted only when the document needs one: one success arm yields that arm's type directly, so an operation with one `200` and one `404`, and no typed headers, adds no types at all.
- Names the interface itself occupies, such as `client`, `body`, `new` and `send`, are reserved, and a parameter wanting one takes a suffix on the Rust side only, decided in the API model rather than by the renderer.

## Consequences

The compiler, not a run-time check, enforces the description's requirements.
The price is that a description adding an input, required or optional, breaks a caller's struct literal, which a regenerated diff and the changelog make visible.
There is still one calling convention, so the emitted surface stays as small as one interface allows.

## References

- `crates/progeny/src/render/client.rs` and its module docs; "The client" in `docs/content/docs/generated-code.md`.
- `2df8649`; the builder in `5e18d94`.

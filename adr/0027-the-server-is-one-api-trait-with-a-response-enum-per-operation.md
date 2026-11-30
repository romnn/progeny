# 27. The server is one `Api` trait, with a response enum per operation

**Status:** accepted · **Date:** 2026-07-27

## Context

A generated server has to call the user's logic and turn its answers into HTTP responses that match the description.
Common designs hand the user a raw response type, which lets a handler answer a status the description never declared, or generate a hook system for errors and extraction.
progeny keeps one rule for traits: a trait needs a real boundary, and here there is one, since the generated code calls the user's code and a test double is a second implementation.

## Decision

The generated server is one `Api` trait with one method per registrable operation, and `fn router<A: Api>(api: A) -> axum::Router`.

- The trait's methods return futures with an explicit `Send` bound, because `axum` requires `Send` futures and a bare `async fn` in a trait cannot promise them.
- Each operation answers with a generated response enum holding one variant per declared status arm.
  An exact arm fixes its status; a range arm and the `default` arm carry the status the handler chooses, and the generated conversion answers `500` when that status is outside the range or claimed by another arm, because a client would decode it as that arm's body.
- Every generated extractor funnels its failures (bad JSON, a missing parameter, a bad multipart body) into one `Rejection` handed to `on_rejection`, a provided trait method, so error bodies are shaped in one place without a hook system.
- Request bodies are read up to a configured ceiling (`body-limit`, 2 MiB by default), because a server must not become a denial-of-service target because a description said `type: string`; `axum`'s `DefaultBodyLimit` cannot raise it, since the generated code reads the body itself.
- Since 2026-11-03 the trait has an associated `Context: FromRequestParts`, extracted before any generated decoding and passed to every operation and to `on_rejection`, and response variants carry typed declared headers.
- Since 2026-11-18 a binary response arm carries a streaming body rather than buffered bytes, so a handler can stream a stored file.
- Neither generated edge exposes the upgraded connection of a `101 Switching Protocols` response, which is reported as `connection-upgrade`, because the corpus's 24 such operations share no contract for subprotocols or frames that a typed feature could follow.

The server decodes requests strictly and answers in the read forms ([ADR 36](0036-responses-decode-leniently-into-read-forms-by-default.md)), so a test double can reproduce the drift a client is written to survive.

## Consequences

The trait is the server's public API, so changing its shape, as `Context` did, is a breaking change for every implementor.
Operations whose routes do not register get no method ([ADR 26](0026-which-routes-a-router-accepts-is-asked-of-matchit-not-modelled.md)).

## References

- `crates/progeny/src/render/server.rs`, `crates/progeny/src/support/serve.rs` and `router.rs`, `BodyLimit` in `crates/progeny/src/config.rs`; "Connection upgrades and IP formats" in `corpus/findings.md`.
- `ee73da2`; `5879dd1`; PRs #135 (closing #133 and #134), #143 and #144.

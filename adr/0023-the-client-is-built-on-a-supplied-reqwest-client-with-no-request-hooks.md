# 23. The client is built on a supplied `reqwest::Client`, with typed credentials and no request hooks

**Status:** accepted · **Date:** 2026-07-27

## Context

Generated clients often grow a hook system: callbacks before and after each request, carrying the operation's identity, for authentication, retries and tracing.
Hooks are a second, generated API to keep stable, and the transport crate already has the means to do most of it.

## Decision

The generated `Client` is built from a base URL and a `reqwest::Client` the caller may supply preconfigured, and it has no hooks that intercept or change requests or responses.

- Transport-wide authentication, retry and tracing belong to the supplied client.
- The one callback is the reporting observer of lenient decoding ([ADR 36](0036-responses-decode-leniently-into-read-forms-by-default.md)), which reports drift and cannot change a request.
- Credentials are typed setters on the generated client (since 2026-10-06): API keys in a header, query or cookie, and `Authorization` bearer tokens (for `http` bearer, OAuth2 and OpenID Connect) and basic credentials.
  They are applied by the operation's own `security`, else the document's, alternatives tried in order; header and cookie credentials are sent marked sensitive.
  A query key is kept out of the URL that the client's error messages print; the README documents the exceptions.
  OAuth2 takes a token only; scopes are documented, not enforced.
- `.header(...)` on a request adds headers the description does not declare, and can replace one the request assembled.

What this loses is stated in the README: generic middleware does not know progeny's operation name, so it cannot put that identity on each trace.
An application that needs it wraps the generated client in a type of its own whose operation-named methods open spans.

A transport seam, generating the client against a `tower::Service` so it could run over vsock or call a generated server in process, is deferred: no user needs a transport beyond what reqwest reaches yet, and the seam would change the client's public API, since its error types name reqwest's.

## Consequences

The client's public types name `reqwest`, which ties a generated crate to its major version.
reqwest 0.13 already reaches TCP, Unix sockets and Windows named pipes.
The client buffers binary response bodies; a streaming handle for them and for uploads is open work, waiting for a design measured against a large-body fixture.

## References

- The "Client middleware" section of the README, `crates/progeny/src/render/client.rs`, `crates/progeny/src/api/security.rs`, `support/http.rs` and `support/credentials.rs`.
- `5e18d94`; `09b47f4` and `3f98bf7`, which closed #2; the deferred transport seam in #218.

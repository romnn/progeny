---
title: Generated code
description: Packaging, the generated modules, reading responses, and the soundness rule.
weight: 3
---

# Generated code

What progeny emits, how it is laid out, and the rule that decides what happens when a description says something the generated types cannot express exactly.

## Soundness: degrade outward, never inward

Every construct real documents use is classified into one closed set of shapes. What is *not* in that set has no general fallback: it becomes `serde_json::Value` with a diagnostic, which is the designed behaviour rather than a gap. Two rules keep that honest:

- **Degrade outward, never inward.** A keyword progeny does not turn into a type — `not`, `if`/`then`, `contains` — makes the generated type accept a *superset* of what the document allows. Accepting a payload the vendor would reject is a tolerance decision; rejecting one they would accept would be a bug in the generated client.
- **Nothing degrades quietly.** Every place that gives up says so with a [diagnostic]({{< ref "diagnostics.md" >}}).

The same rule runs through the rest of the generated surface. Every generated enum is open, so a value the description does not list lands in the type's `Unknown` arm with its bytes intact rather than failing the payload. An optional property that is also nullable collapses onto one `Option` by default, and the collapse is reported as `presence-collapse`; `preserve-optional-nullable` keeps all three states instead.

## Packaging

`packaging` chooses the shape of the output:

| `packaging` | Output |
| --- | --- |
| `"crate"` (default) | one crate: a `Cargo.toml` and a `src` tree, with the client and the server behind the `client` and `server` features |
| `"module"` | one file, `progeny.rs`, to `include!` from a build script or to check in |
| `"workspace"` | three crates, `<name>-types`, `<name>-client` and `<name>-server` |

The workspace's types crate has no HTTP features, and the two edge crates depend on its exact generated version, so Cargo feature unification cannot pull client or server dependencies into a types-only consumer. Publish in dependency order: types first, then client and server.

The boundary trades time for memory. Across the eight-document quick tier, three sequential crates take 61% more wall time than one crate, while cutting the worst rustc peak by 44–63% on every non-trivial document. Choose the workspace when peak memory or a types-only dependency boundary matters; keep the default crate when one artifact and the shortest clean build matter more.

Every generated crate is edition 2024 and declares `rust-version = "1.88"`.

## The modules

| Module | Contents |
| --- | --- |
| `types` | one Rust type per schema, in its strict form: every required member present, enforced at compile time |
| `types::read` | the read forms responses decode into, under lenient decoding |
| `operations` | the description's operation set as data: `Operation`, `Route` and `Method` |
| `client` | a `Client` with one method per operation |
| `server` | an `Api` trait to implement, `router()`, and a rejection envelope |

A description with nothing to call generates no `client`, `server` or `operations`. `emit` turns either edge off.

### Serde strategy

Types get hand-written `Serialize` and `Deserialize` implementations by default, wherever they are eligible. This is a compile-time decision and not a behavioural one: the two strategies are asserted equivalent on the wire by a differential harness, and they agree on every payload in the corpus. On the type layer the hand-written path uses 65–67% less CPU and 47–55% less peak RSS than the derive.

The hand-written path for structs buffers members before assigning them, which needs a self-describing format such as JSON, YAML or TOML. For `bincode` or `postcard`, set `serde-impl = "derive-always"`.

### Reading responses

A vendor's description is a promise the vendor does not always keep, so the generated client reads responses **leniently** by default. A member that is absent, `null`, or not what the description declared becomes `None`; a list element that cannot be read is left out; an enum value or union payload the description does not list lands in the type's `Unknown` arm; a member the description never declared is reported and kept in the struct's `extra` map. Every deviation is recorded, keyed by its place in the *description*, and returned beside the value:

```rust
let page = client.list_users().send().await?;
if page.is_degraded() {
    tracing::warn!(
        drift = %page.degradations(),
        "the vendor's response drifted from its description"
    );
}
for user in page.into_value() {
    let Some(id) = user.id else { continue };
    …
}
```

A type only a response yields is written in its read form. One a request sends as well keeps its strict form in `types` and gains a read twin in `types::read` where the two forms differ. A type both forms agree on, with the same field layout and the same types inside, is one Rust definition in `types`, re-exported under `types::read`; it keeps strict serde for requests and a lenient decoder for responses. The synthetic `extra` map makes the layouts differ, so a struct a request sends too has a read twin unless it has a map of its own, from `additionalProperties` or a union beside its members. Adding a request use of a response type never takes `extra` away. A struct with a map of its own still twins when a member it requires, or a type inside it, differs between the forms. The strict half in `types` then has no synthetic `extra` (a map of its own stays), no automatic `Default` and no report sites, and converts into the read twin with `From`. A response whose root is not what the description declares is still an error: there is no value to hand back.

`decoding = "strict"` decodes responses into the strict types and fails a response on a deviation such as a missing required member or a value of the wrong type. String enums and unions stay open in this mode too, keeping a value the description does not list in their fallback variant, and undeclared members follow `unknown-fields`, which ignores them by default. It is a choice made when the crate is generated, not a switch on a client: strict leaves out `types::read`, so the response types change with it.

### Integers

A schema whose values are whole numbers becomes a Rust integer, sized as `integers` in the [configuration]({{< ref "reference/configuration.md" >}}) says: `type: integer`, an `enum` of whole numbers, or the same constants split across a union's branches. JSON Schema compares numbers by value, so `1.0` and `1e0` are integers too, but a Rust integer reads only `1`. Send whole numbers to a generated server, and expect them from a vendor, as `1`, without a fraction or an exponent. A response member written `1.0` reads as `None` and is reported among the response's degradations; strict decoding fails the response, and a generated server rejects such a request.

## The client

Each operation is a method taking a params struct, returning a request whose `send()` produces a typed response per declared status. A required input is a plain field and an optional one an `Option`, so a missing input is a compile error at the call site. A further request media type the operation declares gets its own method (`_json`, `_multipart`, …), and a header the description does not declare rides one request through `.header(...)`. A binary member of a `multipart/form-data` body is a `support::Upload`, which carries the file's bytes, filename and content type; when the body's schema is also sent as JSON or used anywhere else, that use keeps the type with a `String` member, and the multipart body takes a copy named with a `Multipart` suffix.

- **Credentials.** Every security scheme progeny can send becomes a setter on the client, named after the scheme. A credential is sent only on the requests whose operation requires the scheme.
- **Body limits.** `response_body_limit` bounds the body a client reads, on the client or on one request. A body past the limit is `Error::BodyTooLarge`.
- **Raw bodies.** `keep_raw_body()` keeps the bytes the server sent beside the decoded value.
- **Observers.** `observe` hands every degraded response, with its operation, status and report, to one place in the application. progeny itself logs nothing.
- **Pagination.** An operation declared under [`pagination`]({{< ref "reference/configuration.md#pagination" >}}) gains a `stream()` beside its `send()`.
- **Response headers.** An arm that declares a header with a typed field decodes to a payload of its own, `{Operation}{Arm} { body, headers }` (`{ headers }` without content), whose `{Operation}{Arm}Headers` holds the typed fields only; both are numbered, as `FooBadRequest2` and `FooBadRequest2Headers`, where the name is another generated type's, such as `fooBad`'s `FooBadRequest`. Several such arms ride the success or error enum's variants, and every header stays raw on `ResponseValue::headers()`. A header is read from every field of its name in its declared `simple` style or JSON `content`, a scalar is never split on its commas, and a single value that arrives in more than one field is malformed. Leniently, every field is an `Option`, and a malformed header or a missing required one is `None` and reported with the body's drift; strictly, a required header is a plain field and either fails the call with `Error::HeaderDecode`.

The client has no callback or hook system: supply a preconfigured `reqwest::Client` for transport-wide authentication, retry, and tracing. A service on a Unix socket takes a client built with `no_proxy()` and `unix_socket(path)`, on a Unix target, and an `http` base URL with a host the service accepts and, as its path, whatever prefix comes before the description's operation paths, such as `http://localhost/api`.

## The server

The server is an `Api` trait with one method per operation, and an `axum` router that dispatches to it. A handler is emitted only for routes a router will actually accept, which is asked of `matchit` rather than guessed from the template's shape; a route it refuses is reported as `unregistrable-route`. The request body a server reads is capped by `body-limit`, 2 MiB by default.

- **Request context.** Every method takes `context: Self::Context` first, then its parameter groups and body. `type Context` is an `axum` `FromRequestParts` extractor, run with the implementation as its state before any parameter or body is decoded, so a failing context answers with its own rejection before a malformed request gets its `400`. `()` takes nothing, `axum::http::request::Parts` takes the whole request head, cloned with every extension, and an application type parses exactly what the operations depend on.
- **Rejections.** A parameter, body or media type that does not match the description reaches the provided `on_rejection(&self, context: &Self::Context, rejection: Rejection) -> axum::response::Response`. The default answers `RejectionResponse::of(&rejection)`, a JSON `message`; an override can set any status, content type and headers. HTTP cannot tell an empty body from a missing one: a required body that arrives empty is a value where it decodes, such as a file without bytes or a form with nothing set.
- **Responses.** A method returns its operation's response enum, one struct variant per declared status. A `default` variant carries the status the handler chooses, except one that an exact or range arm of the operation claims, which is answered `500`, because a client would decode it as that arm's body.
- **Binary responses.** A binary arm's `body` is a `Box<axum::body::Body>`, which streams: a handler passes a stored file through without holding it whole, and `Box::new(bytes.into())` turns a `Vec<u8>` or `Bytes` it already holds into one frame sent with its `Content-Length`. Its status and headers go out before its first bytes, so a stream that fails partway ends the response early, which an HTTP/1.1 client reads as a body that broke off, by the missing last chunk or the bytes short of its `Content-Length`. A response enum with a binary arm is not `Clone`.
- **Error responses.** A response enum whose operation declares `default`, and whose `4XX` and `5XX` arms and `default` all carry one body type, implements `server::ErrorResponse<B>`: `error(status, raw_headers, body)` builds the arm a client reads `status` by, the exact arm first, then the range arm of its class, then `default`. An arm with typed headers gets them unset and `raw_headers` as its `raw`. A handler that answers every failure from one problem type builds any operation's error reply this way, and one generic function bounded by `ErrorResponse<Problem>` serves every such operation.
- **Response headers.** Every variant carries `headers`, then `body` where the arm declares content. An arm that declares headers gets a `{Operation}{Arm}Headers` group, boxed as the body is so a variant's size does not grow with its header count, and the same one the client reads: one optional field per header that `simple` writes and reads back unchanged — a scalar, a string enum, a list of them, a value whose schema says nothing about it, typed as its `String` text, or a JSON `content` document that cannot be `null` — and `raw: HeaderMap` for everything else; an arm that declares none carries a bare `HeaderMap`. A name in `raw` replaces the typed field of that name with all of its values, and the typed value is then neither written nor checked; a raw `Content-Type` replaces the arm's media type, and a declared `Content-Type` gets no field. Headers are attached only after the body encodes, so a body or header value the server cannot write is a `500` without them: an object, text a field cannot carry, a string that starts or ends with whitespace, which HTTP strips, and a list element that is empty, holds a comma, or is padded. A header that cannot be typed faithfully, such as an object, `Set-Cookie`, or a field the transport owns such as `Content-Length`, `Transfer-Encoding` or `Connection`, is reported as `untyped-response-header`.

## Operations as data

The `operations` module is the description's operation set as Rust data, rendered from the same model as `client` and `server`, so the three cannot disagree:

```rust
use api::operations::{Method, Operation, Route};

for operation in Operation::ALL {
    println!("{} {}", operation.method().as_str(), operation.path());
}

assert_eq!(Route::ShowPetById.path(), "/pets/{petId}");
let route = Route::from_matched(Method::from_token("GET")?, "/pets/{petId}");
assert_eq!(route, Some(Route::ShowPetById));
```

`Operation::ALL` is exhaustive on purpose: a table keyed on it stops compiling when the description gains, loses, or renames an operation. `Route` names only the routes `server::router()` registers.

A description that writes a query into a path key, such as `/responses?beta=true` beside `/responses`, gets both operations on one route: the client sends the written pair ahead of its own, and the server picks the operation whose pair the request carries, or else the one written without a query. `Route::from_matched` cannot tell those two apart and answers `None`; `Route::from_matched_with_query` also reads the request's query string, as the server does. A key with a query and no such twin on its path and method is served like a plain key at its path, whatever query a request carries. A key whose query is anything but one `name=value` pair is left to the client and reported as `unregistrable-route`.

## Doc comments

The `title`, `summary` and `description` the document writes become doc comments, as the vendor wrote them. `docs = "none"` leaves the document's prose out; `#[deprecated]` and the doc comments progeny writes itself stay. A generated manifest declares only the crates the generated code names, so an executable Rust example in a description's prose needs whatever crates it names added by the caller.

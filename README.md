<h1 align="center">progeny</h1>

<p align="center">
  <a href="https://github.com/romnn/progeny/actions/workflows/build.yaml"><img alt="build status" src="https://img.shields.io/github/actions/workflow/status/romnn/progeny/build.yaml?branch=main&label=build" /></a>
  <a href="https://github.com/romnn/progeny/actions/workflows/test.yaml"><img alt="test status" src="https://img.shields.io/github/actions/workflow/status/romnn/progeny/test.yaml?branch=main&label=test" /></a>
  <a href="https://deps.rs/repo/github/romnn/progeny"><img alt="dependency status" src="https://deps.rs/repo/github/romnn/progeny/status.svg" /></a>
  <a href="https://docs.rs/progeny"><img alt="docs.rs" src="https://img.shields.io/docsrs/progeny/latest?label=docs.rs" /></a>
  <a href="https://crates.io/crates/progeny"><img alt="crates.io" src="https://img.shields.io/crates/v/progeny" /></a>
</p>

Generate a Rust client and server from an OpenAPI description — faithfully, even when the
description is imperfect, and saying out loud exactly what could not be represented.

progeny reads an OpenAPI 3.0.x, 3.1.x or Swagger 2.0 document (JSON or YAML) and emits the calling
side (`reqwest`), the serving side (`axum`), and the shared type layer, so the program and the
description cannot disagree. Every deviation from the input document is a structured
diagnostic rather than silence, and the cost of compiling the generated crate is a measured
property rather than folklore.

📖 **[Documentation](https://romnn.github.io/progeny/)** — introduction, quick start, generated code,
diagnostics, the conformance corpus, and every `progeny.toml` key.

📈 **[Benchmarks](https://romnn.github.io/progeny/bench/)** — the compile-cost history of the
generated crates.

## Status

Under construction. What exists today:

- **The lossless front end.** `bytes → Value → Normalized(Value) → Document + SchemaStore →
  ResolvedDocument`, and back to `Value`. The model holds everything a document says, including the
  keywords progeny does not interpret, so nothing is destroyed before the layers that decide what to
  do with it.
- **The type layer.** Schemas are classified into one closed set of shapes, `allOf` is merged, names
  are derived from document positions, structurally identical types are deduplicated, and every
  generated type is described by exactly one wire-contract record.
- **The types renderer**, emitting a complete crate, one module to `include!`, or an opt-in
  three-crate types/client/server workspace, with hand-written serde implementations by default or
  the derive on request.
- **The client renderer.** A params struct and one method per operation — plus one per further
  request media type the position declares (`_json`, `_multipart`, …) — with the URL, query string,
  headers and cookies built from the description's own parameter styles, and a typed response per
  declared status. A required input is a plain field and an optional one an `Option`, so a missing
  or upstream-added input is a compile error at the call site rather than anything at runtime; a
  header the description does not declare rides one request through `.header(...)`.
- **The server renderer.** An `Api` trait to implement, an `axum` router, and a rejection envelope —
  emitting a handler only for routes a router will actually accept, which is asked of `matchit`
  rather than guessed from the template's shape.
- **The conformance corpus.** 85 real-world published API descriptions: round-tripped through the
  model and compared by value, references resolved and accounted for, generated twice and
  byte-compared, with every finding recorded in a hash-keyed snapshot. What those measurements
  settled is written down in [corpus/findings.md](corpus/findings.md).
- **The harnesses the later stages are measured by**: the corpus runner, the compile-cost and serde
  runtime benchmarks, the differential serde harness, the module-layer lint, and three fuzz
  targets.

`generate` reports everything it had to repair or could not represent, every time.

**One caveat worth knowing before you start.** Structs deserialize through a buffered hand-written
implementation, which needs a *self-describing* format — one that names its members, as JSON, YAML
and TOML do. If you feed generated structs to `bincode` or `postcard`, set `serde-impl =
"derive-always"` and every type goes back to the serde derive. Nothing else changes: the two
strategies are asserted equivalent on the wire, and they agree on every payload in the corpus.
On the quick-tier payload set plus a 278 KB deep fixture, buffering currently costs 3.25×/3.71×
derive wall time on valid/malformed paths, 1.89×/2.02× the allocations, and 3.47× peak heap. The
published budget caps those ratios at 4.5×, 2.25×, and 4× respectively; the full workload and
measurement conditions live in [corpus/runtime.toml](corpus/runtime.toml).

## Two ways in

`progeny` is a library and nothing else: it takes bytes and a `Config` and returns rendered source
as a map of path to string. It performs no I/O, so a build script can generate whatever shape it
wants — including a whole workspace, which is a `Config` choice rather than a front-end one — and
write it where it likes.

```toml
[build-dependencies]
progeny = "0.2.0"
```

The library leaves `serde_json`'s features alone, because Cargo unifies features across a build:
a library that turned on `arbitrary_precision` would change how every crate beside it parses
numbers.
Without it, a number keeps its value but not always its spelling (`1.00` reads as `1.0`).
A number the model holds only as a nearest value — an integer beyond 64 bits, or a decimal an
`f64` does not render back — is reported as `inexact-number` rather than rounded silently, and
one beyond an `f64`'s range is dropped and reported as `non-finite-number`.
The `exact-numbers` feature keeps every literal as the document wrote it; the CLI turns it on.

`progeny-cli` is the front end for the checked-in-output workflow, and the only part that touches
the filesystem. It ships the same shell under two names: `progeny`, and `cargo progeny` for the
consumers who would rather not remember a second one.
Precompiled binaries are available from [GitHub Releases](https://github.com/romnn/progeny/releases)
for Linux, macOS, and Windows. Pick one:

```bash
# With Homebrew, which installs either command independently
brew install --cask romnn/tap/progeny
brew install --cask romnn/tap/cargo-progeny

# From source, which compiles both commands and takes a few minutes
cargo install --locked progeny-cli
```

Then point either command at a description:

```sh
progeny openapi.yaml --config progeny.toml --out-dir generated/
cargo progeny openapi.yaml --out-dir generated/
```

`progeny --version` reports the version of the *library* that would generate the output, not of the
front end, because that is the number a reviewer of a generated diff needs.

## JSON Schema bundles

A protocol that publishes a plain JSON Schema bundle rather than an OpenAPI document — draft-07
`definitions`, 2020-12 `$defs`, or namespaces nested in them, as JSON-RPC protocols and `schemars`
export them — is read by `generate_schemas`, with the types the caller exchanges as its roots.

```rust
use progeny::{Config, Direction, SchemaInput, SchemaRoot};

fn generate(bundle: &[u8]) -> Result<progeny::Output, progeny::RejectError> {
    let input = SchemaInput {
        // In precedence order: a name both define names the first one's type.
        namespaces: vec!["/definitions/v2".into(), "/definitions".into()],
        roots: vec![
            SchemaRoot { name: "ThreadStartParams".into(), direction: Direction::Sent },
            SchemaRoot { name: "ThreadStartResponse".into(), direction: Direction::Received },
        ],
    };
    progeny::generate_schemas(bundle, &input, &Config::default())
}
```

Each namespace member is a named type, and a `$ref` reaches it in whichever spelling the bundle
uses.
Only what the roots reach is generated.
A root's direction stands in for the request or response position an operation would give it, so
a presence collapse is priced by the way its type travels, and under lenient decoding a received
type gets a read form.
A bundle declaring draft-07 or earlier is read by that draft's rules where they differ: keywords
beside a `$ref` are dropped, because that draft ignores them, and `dependencies` becomes
`dependentSchemas` and `dependentRequired`; each is reported.
Nested `$id` scopes are not followed: a reference resolves against the bundle's root.

## Swagger 2.0

A Swagger 2.0 document is read as the OpenAPI 3.0 document it converts to, and generates what that
document would.
Every diagnostic and every configuration key that names a position, such as a `media-types` or a
`[[deny.accept]]` entry, names a position of the converted document:

| Swagger 2.0 | OpenAPI 3 |
| --- | --- |
| `/definitions/Pet` | `/components/schemas/Pet` |
| a `body` or `formData` parameter | the operation's `requestBody` |
| a response's `schema` | `content/<media type>/schema`, once per type `produces` lists |
| a path item's `parameters` | the `parameters` of each of its operations |
| a top-level parameter or response | a copy at each place that references it |

What has no exact counterpart is reported as for any document: a `collectionFormat` OpenAPI 3 has
no style for, `schemes` without a `host`, a body or response whose media type nothing declares, and
a discriminator's base, which a payload may name but no union can hold as a variant.
`swagger: 2.0` is read as a string or, as YAML resolves it unquoted, a number.

## Preserving explicit null

Optional and nullable properties normally use `Option<T>`, which cannot distinguish an omitted
property from an explicit `null`. Opt into a three-state `Presence<T>` representation globally:

```toml
preserve-optional-nullable = true
```

For a specification that does not declare a confirmed null-capable property nullable, pin a
reviewed override to its schema pointer and current declared type:

```toml
[nullability-overrides]
"/components/schemas/Patch/properties/nickname" = "string"
```

An override implies three-state presence for that property. Generation fails if the pointer no
longer exists, its declared type or shape changes, or the specification makes it nullable itself;
the entry must then be reviewed and removed or updated. Globally preserving presence also enriches
response fields because request and response bodies intentionally share one generated type graph.

## Reading responses leniently

A vendor's description is a promise the vendor does not always keep, and a client that refuses a
whole response over one `null` in one record turns a description defect into an outage. So the
generated client reads responses **leniently** by default: a member that is absent, `null`, or
not what the description declared becomes `None`; a list element that cannot be read is left out;
an enum value or a union payload the description does not list lands in the type's `Unknown`
arm with its bytes intact; a member the description never declared is kept in `extra`. Nothing
is invented and nothing is silent — every deviation is recorded, keyed by its place in the
*description* rather than in the payload, so a page of two hundred records with the same drift is
one entry naming the pointer an override would use:

```text
EmploymentPartnerApi.type: null where the description does not allow it ×14 (/components/schemas/EmploymentPartnerApi/properties/type)
```

The types a response decodes into are its **read forms**, in `types::read`. A type only a
response yields is written in that form; one a request sends as well keeps its strict form in
`types` — every required member present, enforced at compile time — and gains a read twin in
`read` only where the two shapes differ, with an infallible `From<Strict>` between them. A type
the two shapes agree on (nothing required anywhere inside) is one type, re-exported into `read`;
it reports an undeclared member and does not keep it, because the same type is what a request
sends. Every generated enum is open in both forms. A read struct's `Deserialize` is the lenient
decode with the report discarded (a read alias of a list is serde's own list reading, which
refuses the whole list over one element); the generated client keeps the report:

```rust
let page = client.list_users().send().await?;
if page.is_degraded() {
    tracing::warn!(drift = %page.degradations(), "the vendor's response drifted from its description");
}
for user in page.into_value() {
    let Some(id) = user.id else { continue };   // what the business logic needs, it checks
    …
}
```

An application that wants drift in one place rather than at every call site hands the client an
observer, which sees every degraded response with its operation, status and report, and logs or
counts it however the application likes — progeny itself logs nothing. The operation is the
reflection module's own `Operation`, so an observer keys by a type rather than by a string:

```rust
let client = Client::new(base_url).observe(|degraded| {
    metrics::counter!("vendor_drift", "operation" => degraded.operation.rust_name()).increment(1);
});
```

Every type a report can name carries its sites — `read::User::SITE` for the type itself,
`read::User::SITE_ID` for one of its members — so asking a report about one place needs nothing
copied out of the generated source, and there is nothing to spell wrong: a `Site` cannot be
constructed, only read, compared, and asked about. A member's site is a `MemberSite`, whose
`member()` is the wire name itself rather than an `Option`; `.site()` turns it into the `Site` a
report is keyed and asked by.

```rust
if page.degradations().touches(read::User::SITE_ID.site()) { … }
for entry in page.degradations().within(read::User::SITE) { … }   // the type and its members
```

Outside a client, a read type decodes with its report through `Decoded::from_json`, which reads
any read type and any container of them and keys the report at the type's own site:

```rust
let decoded = Decoded::<Vec<read::User>>::from_json(body)?;
if decoded.is_degraded() { … }
for user in decoded.value { … }
```

A response whose root is not what the description declares — an object where a list was
promised, or a body that goes on after its value — is still an error: there is no value to hand
back. A stream over a paginated listing refuses a page degraded anywhere on the path to its items
or its next cursor rather than ending early or dropping items quietly; drift inside an item does
not stop it. The generated server takes read forms at its response positions, so a mock of a
drifting vendor can answer the way the vendor does. Strict decoding, which refuses every
deviation the way the derive would, stays one setting away:

```toml
decoding = "strict"
```

or `--decoding strict` on the command line. It is a choice made when the crate is generated,
not a switch on a client: strict leaves out `types::read`, so the response types change with it.

## Doc comments

The `title`, `summary` and `description` the document writes for a schema, a member, an
operation, a parameter, a response or a security scheme become doc comments, as the vendor wrote
them. A schema exported from Rust carries its source crate's doc comments, whose
intra-doc links name types the generated crate does not have, so a build that denies rustdoc
warnings fails on prose nobody in it wrote. Leaving the document's prose out is one setting:

```toml
docs = "none"
```

`#[deprecated]` is still emitted, and so are the doc comments progeny writes itself, such as where
a type was generated from or the `default` a server assumes for a member.

## Bounding and keeping response bodies

A client reads a whole body by default, however long it is. `response_body_limit` bounds it, on
the client for every request or on one request, which wins: a declared `Content-Length` past the
limit is refused unread, and a body of unknown length is read only until it passes the limit. The
refusal is `Error::BodyTooLarge`, carrying the status and the limit. It applies to every body the
client reads, a declared error's included; an undeclared status is handed back unread as
`Error::UnexpectedStatus`, so that body is the caller's to bound.

A body that breaks off after its status arrived — a reset connection, a stall past a timeout, a
corrupt content encoding — is `Error::BodyRead`, carrying the status and the `reqwest::Error`, so
it is classified as the transport failure it is. A response body that arrived whole and did not
match the description is `Error::Decode`.

The setter takes a byte count or an `Option<usize>`, and `None` means **no limit**, not "unset". A
request that never calls it inherits the client's limit; a request that passes `None` lifts it, for
an operation known to answer with more than the client otherwise allows. On the client, `None` sets
no limit, which is also what a client that never calls it has.

```rust
let client = Client::new(base_url).response_body_limit(5 * 1024 * 1024);
let export = client.export_all().response_body_limit(None).send().await?;   // read whole
```

A read form keeps what the description never declared in `extra`, but it is still a typed value:
a `null` the decoder read as absent, a member it could not read, a number's spelling and the order
of members do not survive it. A caller that has to store or forward exactly what the server sent
asks for the bytes with `keep_raw_body`, and finds them beside the value — on a success, and on a
declared error:

```rust
let client = Client::new(base_url).response_body_limit(5 * 1024 * 1024);
let customer = client
    .get_customer(GetCustomerParams { id })
    .keep_raw_body()
    .send()
    .await?;
store_snapshot(customer.raw_body().unwrap_or_default());   // what the server sent, byte for byte
let customer = customer.into_value();                      // and what the description makes of it
```

Both settings are values every request carries into the shared decoders, so what they add per
operation is the two setters and a field, and a request that sets neither reads its body whole,
keeping only the value.

## Response headers

A header a response declares is read into a typed field, beside the body, in a payload of the
arm's own. A `201` that declares `Location` and `Retry-After` decodes to
`CreatePetsCreated { body, headers: CreatePetsCreatedHeaders }`, or `{ headers }` when it declares
no content, and an operation with several such arms carries each payload in a variant of its
success or error enum, so a body and its headers always come from the same arm. An arm that
declares no typed header keeps its plain body. Every header, declared or not, stays on
`ResponseValue::headers()` exactly as it arrived. A payload whose name is another generated
type's, as `foo`'s `400` would be `fooBad`'s request builder `FooBadRequest`, is numbered with its
group: `FooBadRequest2` and `FooBadRequest2Headers`.

```rust
let created = client.create_pets().send().await?;
let location = created.value().headers.location.as_deref();   // typed
let trace = created.headers().get("x-trace");                 // raw, as ever
```

A header is read in the `simple` style it is declared with, or as the one JSON document its
`content` declares, from every field of its name: a list gathers the elements of all of them, and
a scalar is never split on its commas, so a `Link` arrives whole. One declared as a single value
that arrives in more than one field is malformed rather than read as whichever came first.

Read leniently, every typed field is an `Option`. A malformed header is `None`, and so is a
required one the response left out, each reported in the response's degradations at the place the
description declares it, such as `/paths/~1pets/post/responses/201/headers/Retry-After`, and merged
with the body's before an observer sees the response, whatever the body is. An absent optional
header, and one the description never declared, is no drift. Read strictly, a required header is a
plain field, and a malformed or missing one fails the call with `Error::HeaderDecode`, which carries
the status, the header's name and declaration, what was wrong, and the raw headers.

## Credentials

Every security scheme a description declares that progeny can send becomes a setter on the client,
named after the scheme, whose parameters follow where the credential goes:

| Scheme | Setter takes | Sent as |
| --- | --- | --- |
| `apiKey` `in: header` | `HeaderValue` | that header |
| `apiKey` `in: query` | `impl Into<String>` | that query parameter |
| `apiKey` `in: cookie` | `impl Into<String>` | that cookie, in the one `Cookie` header |
| `http` `bearer`, `oauth2`, `openIdConnect` | `HeaderValue` | `Authorization: Bearer <token>` |
| `http` `basic` | `username: &str, password: &str` | `Authorization: Basic <base64>` |

A header-borne value is typed, so a value that is not a valid header fails where the caller builds
it rather than at send time; query and cookie keys are text the client encodes, and base64 makes
any username and password a valid header.

```rust
let client = Client::new(base_url)
    .with_api_key(HeaderValue::from_str(&key)?)
    .with_basic_auth("user", &password);
```

The client sends a credential only on the requests whose operation requires the scheme: the
operation's own `security`, or the document's when the operation declares none; `security: []`
requires nothing. Requirements are alternatives, each a set of schemes sent together, and a request
carries the first alternative whose every credential the client holds, whatever their types. A
request whose requirement the client cannot meet is sent without a credential for the server to
answer, because a caller may supply one another way — as a default header on its
`reqwest::Client`, for instance. What the request already carries under the same name wins over a
held credential: a header, query parameter or cookie from a declared parameter, or a header set
with `.header(...)`. A held credential does win over a default header of the `reqwest::Client`,
which only fills names a request leaves empty.

An `oauth2` or `openIdConnect` scheme is a bearer token at request time, and obtaining and
refreshing it stays the caller's: set a fresh token on a clone of the client, which shares its
connection pool. The scopes an `oauth2` scheme declares are listed on its setter and are not checked
against the token. `bearerFormat` is informational. Other `http` schemes, such as `digest`, and
`mutualTLS` are left to the `reqwest::Client` the generated one is built on.

A header that carries a credential is marked sensitive wherever the client sends one, so it prints
as `Sensitive` in `Debug` output and logs: the held credentials, declared `Authorization`,
`Proxy-Authorization` and `Cookie` header parameters, a parameter named like a scheme's header, and
the cookie header that cookie parameters and cookie keys are sent in. The client's own `Debug`
output never prints a held credential.

A query key is in the URL, which nothing can mark sensitive, and so is any credential an API puts
in a path segment. No error the client returns names the URL it requested, in its `Display` or its
`Debug`: the URL is dropped from a request that never completed and from a body that could not be
read, and `Error::UnexpectedStatus` prints only its status. That response still knows its URL, for
a caller who asks it with `url()`, and nothing can hide the URL from what sees the request on its
way out — `reqwest` middleware, a proxy, a server's access log — or from an error a redirect policy
raises, which `reqwest` nests with the redirect's target in it. Prefer a header key where the API
offers one.

## Client middleware

The generated client has no callback or hook system. Supply a preconfigured `reqwest::Client` for
transport-wide authentication, retry, and tracing behavior. The trade-off is explicit: generic
HTTP middleware does not automatically know progeny's operation name, so it cannot attach that
identity to each trace. Applications that need it can wrap the generated `Client` in an
application-owned type whose operation-named methods create spans before sending the generated
requests. A single undeclared header rides an individual request through its `.header(...)`.

A service on a Unix socket, such as Docker's or incus's, takes a `reqwest::Client` bound to the
socket on a Unix target. The socket replaces DNS and TCP, and the base URL keeps its usual
meaning: its path is whatever prefix comes before the operation paths of the description, and its
host is one the service accepts. Use `http` for a plaintext socket, as `https` would start a TLS
handshake over it, and turn proxies off, so no proxy credential is sent along.

```rust
let inner = reqwest::Client::builder()
    .no_proxy()
    .unix_socket("/var/lib/incus/unix.socket")
    .build()?;
let client = client::Client::with_client("http://localhost", inner); // paths start at `/1.0`
```

## Serving

The server is an `Api` trait with one method per operation, and `server::router(api)`. Every
method takes the request's context first, then the operation's parameter groups and body, and
returns the operation's response enum. The context is the implementation's `type Context`, an
`axum` `FromRequestParts` extractor run with the implementation as its state before anything is
decoded: `()` takes nothing, `axum::http::request::Parts` takes the whole request head (cloning it,
with every extension), and an application type parses exactly what the operations depend on, such
as a principal an authenticating middleware left in the extensions. A failing context answers with
its own rejection, so an unauthenticated request is refused before a malformed one is.

```rust
impl server::Api for Service {
    type Context = Principal; // implements `FromRequestParts<Service>`

    async fn show_pet_by_id(
        &self,
        principal: Principal,
        path: server::ShowPetByIdPath,
    ) -> server::ShowPetByIdResponse {
        let pet = self.pets.find(&principal, &path.pet_id).await;
        server::ShowPetByIdResponse::Ok {
            headers: Box::new(server::ShowPetByIdOkHeaders {
                etag: Some(pet.version.to_string()), // a header the `200` declares
                ..Default::default()
            }),
            body: Box::new(pet.into()),
        }
    }

    // Provided; overriding it reshapes every parameter, body and media-type rejection at once.
    fn on_rejection(&self, principal: &Principal, rejection: server::Rejection) -> axum::response::Response {
        // the default answers `RejectionResponse::of(&rejection)`, a JSON `message`
    }
}
```

Every response variant is a struct variant: its `headers`, then its `body` where the arm declares
content, after the `status` a range or `default` arm is answered with. An arm that declares headers
gets a `{Operation}{Arm}Headers` group with one optional field per header progeny can type — a
scalar, a string enum, a list of them, a value its schema says nothing about, typed as its `String`
text, or a JSON document that cannot be `null` — beside `raw: HeaderMap`; an arm that declares none
carries a bare `HeaderMap`. A typed field is optional even where the description requires the
header, as a read form's member is, so a test double can leave it out. A name in `raw` replaces the
typed field of that name with every value `raw` holds, in order, and the typed value is then
neither written nor checked, which is how a mock sends `Retry-After: soon`; a raw `Content-Type`
replaces the arm's media type. A declared `Content-Type` gets no field, as OpenAPI says. A header
`simple` cannot write so that it reads back unchanged, such as an object or `Set-Cookie`, and a
field the transport owns, such as `Content-Length`, `Transfer-Encoding` or `Connection`, is
reported as `untyped-response-header` and travels in `raw`.

A binary arm's body is a `Box<axum::body::Body>`, which streams: a handler passes a stored file
through without holding it whole, and `Box::new(bytes.into())` sends a `Vec<u8>` or `Bytes` it
already holds as one frame with its `Content-Length`. A stream that fails after the first bytes
ends the response early, which an HTTP/1.1 client reads as a body that broke off.

An operation that declares `default`, and whose `4XX` and `5XX` arms and `default` all carry one
body type, gets an `ErrorResponse` constructor for its response enum. It builds the arm a client
reads a status by, the exact arm first, then the range arm of its class, then `default`, so a
service that answers every failure from one problem type needs no list of arms per operation:

```rust
fn problem<R: server::ErrorResponse<types::read::Problem>>(problem: Problem) -> R {
    R::error(problem.status, problem.headers, problem.body) // `418` under `4XX` lands on `4XX`
}
```

Headers are attached only once the body has encoded. A body or typed header value the server cannot
write, a status HTTP has no code for, and a `default` answered with a status an exact or range arm
of the same operation claims are all the handler's defects, answered `500` without the arm's
headers: the last because the client would decode it as that arm's body, as it would a range arm
answered outside its class. A typed value the server cannot write includes one its reader would
read back as another: a string that starts or ends with whitespace, which HTTP strips, and a list
element that is empty, holds a comma, or is padded.

## Operations as data

Every generation with something to call also emits an `operations` module: the description's
operation set as Rust data, rendered from the same finalized model as `client` and `server`, so the
three cannot disagree. It has no dependency and no flag, and it is emitted in all three packagings —
in a workspace it lives in `<name>-types` and both edge crates re-export it beside `types`.

```rust
use api::operations::{Method, Operation, Route};

// Every operation, in the model's order — by path template, then by method — which is stable
// across runs. Exhaustive on purpose: a table keyed on it stops compiling when the description
// gains, loses, or renames an operation.
for operation in Operation::ALL {
    println!("{} {}", operation.method().as_str(), operation.path());
}

// The routes `server::router()` registers — the operations a real router accepted — so naming
// a route the server never serves is a compile error rather than a mock that never fires.
assert_eq!(Route::ShowPetById.path(), "/pets/{petId}");
assert_eq!(Route::ShowPetById.operation(), Operation::ShowPetById);

// From what axum matched back to the route, in a middleware: the request-line method and the
// template `MatchedPath` reports. A `HEAD` request falls back to the `GET` route axum
// dispatched it to.
let route = Route::from_matched(Method::from_token("GET")?, "/pets/{petId}");
assert_eq!(route, Some(Route::ShowPetById));
```

Some descriptions write a query into a path key, as `openai` writes `/responses?beta=true` beside
`/responses`. OpenAPI does not allow it, and progeny serves both on the path alone: the client
sends the written pair ahead of its own, and the server picks the operation whose pair the request
carries, or else the one written without a query. There `from_matched` answers `None`, and
`Route::from_matched_with_query` also reads the request's query string, as the server does. A key
with a query and no such twin on its path and method is served like a plain key at its path,
whatever query a request carries. A key whose query is anything but one `name=value` pair is left
to the client and reported as `unregistrable-route`.

The variant is the upper-camel stem every other generated item for the operation already uses:
`Operation::ShowPetById`, `ShowPetByIdParams`, `Client::show_pet_by_id`, and `Api::show_pet_by_id`
share one stem, and `Operation::rust_name()` is that method name — the `[pagination]` key and the
label a server `Rejection` carries. Nothing here is promised stable across revisions of the
description: a renamed `operationId` renames the variant, and every caller fails to compile, which
is the point. `Method` is progeny's own enum because the types layer has no HTTP dependency; each
edge carries a bridge — `server::http_method` to `axum::http::Method`, `client::http_method` to
`reqwest::Method`, which is the same type under another name — for keying extractors and
middleware. The router registers every template *through* `Route::X.path()` as an inline `const`,
so the reflection and the server cannot drift apart, and the wire probe drives every route through
the generated router and checks that `Route::from_matched` names the one it drove. The accessors are
`const fn`s reading a `static` table, a 1.83 compiler; every generated crate is edition 2024 and
declares the floor the emitted source stands on, `rust-version = "1.88"`, so the shipped support
runtime may use `let` chains.

## Packaging large APIs

`packaging = "crate"` remains the default: one crate, one artifact, and one version is the simplest
shape for most descriptions. `packaging = "module"` remains the build-script form. For a large API,
or a consumer workspace whose domain crates should not inherit an HTTP stack, opt into:

```toml
packaging = "workspace"
```

This emits `<name>-types`, `<name>-client`, and `<name>-server`. The types crate has no HTTP features
(only the gates of [JSON Schema and extra derives](#json-schema-and-extra-derives), when configured)
and the two edge crates depend on its exact generated version, so Cargo feature unification cannot pull
client or server dependencies into a types-only consumer. Publish in dependency order: types first,
then client and server. The generated workspace README repeats its concrete names and pins.

The boundary trades time for memory. Across the eight-document quick tier, three sequential
hand-written crates take 61% more wall time than one crate, while cutting the worst rustc peak by
44–63% on every non-trivial document. Cloudflare moves from 8.82 to 3.70 GiB (−58%). Choose
Workspace when peak memory or a types-only dependency boundary matters; keep the default crate when
one artifact and the shortest clean build matter more.

## Choosing among several media types

A content position that declares more than one media type keeps them all on the calling side —
every declared request media type is its own client method — and the `media-types` table picks
which one is primary, keyed by the pointer the `multi-media-type` diagnostic prints:

```toml
[media-types]
"/paths/~1dokumente/post/requestBody/content" = "multipart/form-data"
```

At a request body the pick keeps the operation's bare name and is the one media type the generated
server accepts. At a response it picks the single type the client decodes, and the request carries
it as an `Accept` header. An entry the document cannot honour is an error, not a note.

## Streams over paginated listings

Declared, never detected. 62 of the 78 corpus documents paginate and no two agree on how to say so
— the cursor parameter is `offset` 541 times, `page` 319, `cursor` 213, `after` 198 — so progeny
asks rather than guesses:

```toml
[pagination.list_pets]
cursor-param = "cursor"     # the query parameter, by its wire name
next-cursor = "next"        # where the next cursor is in the success response
items = "items"             # where the page's items are; their element type is the stream's
```

Every name is checked against the document before anything is generated, and a name that does not
resolve says what it looked for and what the document had instead. The operation then gains a
`stream()` beside its `send()` — never instead of it — and the generated crate depends on
`futures-core` and `futures-util` only because you asked for one.

## JSON Schema and extra derives

Both are off by default, and a configuration that asks for neither generates no attribute, no impl
and no dependency for them.

`json-schema` gives generated types a `schemars::JsonSchema` (schemars 1.x) implementation:

```toml
[json-schema]
types = { only = ["read::UserPartnerApi"] }   # or "all", the default
feature = "schemars"                          # optional: `#[cfg(feature = "schemars")]`
```

The implementations are **written from the wire contract, not derived**. The schemars derive reads
`#[serde(...)]` attributes, and a type on the hand-written serde path has none, so a derived schema
would name members by their Rust names and get optionality and union tagging wrong. A generated
schema names each member by its wire name, requires what the description requires, describes a
union as the wire tags it and includes every open enum's fallback, whichever serde strategy is
configured. A read form is the well-formed payload: every member optional, its `extra` members as
`additionalProperties`. The lenient decoder accepts more than that (a `null` or unreadable member)
and reports it; a validator built on the schema refuses it. Schema names follow the Rust path, so
`read::Pet` is `read.Pet` and never collides with its strict twin `Pet`.

`extra-derives` puts derives progeny does not know on generated types, optionally behind a feature
of the consuming crate (`#[cfg_attr(feature = "…", derive(…))]`):

```toml
[[extra-derives]]
derives = ["::fixtures::Fixture"]
types = { only = ["Pet"] }
feature = "fixtures"
serde-attributes = "ignored"   # required: "ignored", or "read"
nested = true                  # the default; false derives on the selected types alone
```

`serde-attributes` has no default because progeny cannot tell whether a derive reads `#[serde]`
attributes, and one that does describes a different type than the wire carries on every
hand-written type. `"read"` moves exactly the types the rule lands on to the serde derive, where
the attributes are the wire contract, and refuses the kinds no attribute describes. Derives progeny
emits itself (the typed set, serde's, `JsonSchema`) are refused; ask for them where they live.

Either setting reaches beyond the types it names. A selector is a component name or JSON Pointer,
optionally qualified — `Pet` is every form of the type, `read::Pet` what `types::read::Pet` names,
`strict::Pet` what `types::Pet` names — and every generated type the selected ones hold (members,
list items, map values, union variants, inline types, the read forms a read form names) gets the
same treatment, because the outer impl does not compile without them. An `extra-derives` rule with
`nested = false` stops at the selected types (a selected alias still passes the derive to the type
it names), so its derive compiles only if the generated types they hold already implement the
trait, through another rule or progeny's own derives; JSON Schema impls always cover everything
they reach. A selector that names nothing, or a form the type does not have, is an error. Under `packaging = "module"` the including
crate declares the feature and the dependencies; a generated manifest declares each feature, with
an optional `schemars` behind the JSON Schema one, but cannot know the crate an extra derive comes
from.

## Versioning

A patch release keeps your code compiling and your setup working: the API of the generated
clients, servers and types, the `progeny` library API, and the `progeny.toml` keys and CLI flags
stay as they were. It may fix generated code that did not do what the description and these docs
say, change how generated code works inside, such as its decoders and support modules, and make
small changes in behavior.
The minor version goes up for anything that can make your code stop compiling, including a
generated type that changes shape for some description, and for a change in behavior big enough
that you have to adapt to it, such as a new default, a request the server now refuses, or a
response the client now reads differently.
Major versions are not used.
`CHANGELOG.md` marks each breaking change **Breaking:**.

## Releasing

Tag pushes run the test workflow, publish `progeny` and `progeny-cli` to crates.io, and publish
separate `progeny` and `cargo-progeny` archives and Homebrew casks. The release workflow needs
`CARGO_REGISTRY_TOKEN` for crates.io and `TAP_GITHUB_TOKEN` with write access to
`romnn/homebrew-tap`; GitHub supplies `GITHUB_TOKEN` for release assets.

`task build:goreleaser` checks the release builds locally in Docker without publishing.
After the checks below pass, move the `## Unreleased` entries in `CHANGELOG.md` under a new
`## vX.Y.Z` heading. Then `bumpversion minor` if any entry is **Breaking:**, or `bumpversion patch`
otherwise, updates the manifests, lockfile and docs, commits the version bump, and creates its tag.
Pushing that tag starts publication.

```sh
task test:all               # unit and integration tests
task test:doc               # doc tests
task lint:fc                # every feature combination × target, warnings denied
task lint:layers            # the one-directional layer rule
task typos                  # prose, excluding the vendor documents and their snapshots
task corpus                 # every document: round-trip, resolve, generate, snapshot
task corpus:compile         # the quick tier, compiled and linted, in the default serde mode
task corpus:compile -- --serde derive        # and through the escape hatch
task payloads               # serde against the payloads the documents carry
task differential           # the two serde renderings, equivalent on the wire
task example                # the generated client against the generated server, over a socket
task probe                  # the same, generated: every servable operation of the tier
task audit && task unused   # advisories, and dependencies nothing uses
task bench:compile -- --ab --reuse --reps 6 --max-load 5 --write-baseline   # needs an idle machine
task bench:runtime -- --reps 4 --iterations 1000 --max-load 5 --write       # also needs one
```

The benchmarks are last and separate on purpose: their results depend on what else the machine is
doing, and both harnesses refuse to record a figure taken outside the shared discipline rather than
quietly writing one down.

## Layout

| Path                  | Contents                                                            |
| --------------------- | ------------------------------------------------------------------- |
| `crates/progeny/`     | the generator library: bytes in, strings out, no filesystem         |
| `crates/progeny-cli/` | the `progeny` and `cargo-progeny` binaries, and the shell they share |
| `xtask/`              | corpus runner, compile/runtime benchmarks, module-layer lint        |
| `corpus/`             | the manifest, the quick tier, snapshots, and the committed fixtures |
| `fuzz/`               | fuzz targets over the front end                                     |
| `plan/`               | the design documents this implementation follows                    |

## Working on it

```sh
mise install                # tooling
task check                  # fast inner loop
task test                   # hermetic unit tests
task corpus:fetch           # download the 85 corpus documents into corpus/cache/
task corpus                 # round-trip, resolve, generate and snapshot every one of them
task corpus:compile         # generate the quick tier and compile it
task differential           # the two serde renderings, asserted equivalent on the wire
task lint:fc                # the lint gate: every feature combination × target
task corpus:stats           # the model-level counts the design questions turn on
task bodies                 # function bodies per type, derive against hand-written (nightly)
task bench:compile -- --crate-dir <path>   # compile cost; needs an idle machine
task bench:runtime          # serde time, allocation count and peak heap; needs an idle machine
task fuzz -- front_end      # soak a fuzz target (nightly + cargo-fuzz)
```

Vendor specs are not committed: they total ~117 MB and their redistribution rights vary by
publisher. `corpus/manifest.toml` carries the provenance and `task corpus:fetch` downloads
them. The single exception is `corpus/specs/petstore-31.yaml`, which is hand-written,
hermetic, and therefore always available to offline tests.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.

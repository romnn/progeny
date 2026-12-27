# Changelog

## Unreleased

- **A response declared without content is no longer decoded.** Its status decides the outcome
  whatever body arrives, which failed with `Error::Decode` before; `keep_raw_body()` hands the
  bytes over.
- **Breaking: a body declared only under a wildcard is typed by its schema.** A response with a
  structure is read as JSON where it was `Vec<u8>`, and reported as `multi-media-type`. A request
  body under `*/*` that is a named or nullable string or has an empty schema is `Vec<u8>` where it
  was JSON, and so is one under a range without JSON, such as `image/*`. The generated server
  writes a real content type for such a response where it wrote the wildcard.
- **Breaking: every request says in `Accept` what its responses decode,** not only one whose media
  type `media-types` picked. Any other type stays acceptable at a low weight. An `Accept` among the
  default headers of your own `reqwest::Client` no longer reaches the server; set it on the request.
- **A code block in a description is never a doctest.** Rustdoc compiled and ran the ones without a
  language with the tests of the generated crate; they are `text` now, and Rust ones are ignored.
- **A key written twice in one mapping is reported as `repeated-key`.** The last value is still the
  one read, and a `deny` policy can stop the build on it.
- **YAML aliases count for what they hold.** A description that nests too deeply through them, or
  copies a hundred megabytes, is rejected where it ended in a crash.
- **A YAML description that cannot be read says where the problem is,** by its place in the document.
- **`packaging = "module"` says which dependencies the including crate needs,** as the lines for its
  `Cargo.toml` in a comment at the top of the file.
- **Generating a crate or a workspace takes about a third less time.** The generated source is no longer
  parsed a second time for its manifest.
- **The CLI does not replace a manifest, crate root or module that it did not write.** A run into such
  a directory stops before it writes anything.
- **Breaking: `type-derives` adds to `derives`** instead of replacing it, and also derives on the types
  that a named one holds. `eq`, `ord` and `partial-ord` bring the derives they need. The example in the
  documentation generated a crate that did not compile.
- **Breaking: a `type-unknown-fields` entry that cannot apply is an error,** such as one for a union, an
  enum, an alias or an object with `additionalProperties: false`. So is a `json-schema` or `extra-derives`
  selector that names an alias of no generated type.
- **Breaking: `packaging = "workspace"` writes no `README.md`.** How to publish the packages is a
  comment in the workspace's `Cargo.toml`; delete the file an earlier version left.
- **Breaking: an object within a `deepObject` is sent in brackets,** `filter[born][after]=7`, where
  it was one JSON text under `filter[born]`. The generated server reads both. Such an object leaves
  out a member that is `null`. A list in it, and an object more than five keys deep, are still sent
  as their JSON text; the list is reported as `query-serialization-style`.
- **A query parameter or form member that is a value or a list of them reads both.** The generated
  server read only the first of several values.
- **Breaking: a parameter that is one of several lists is a list.** In a style that only lists have it
  was left out, so the operation gains it, and elsewhere it is sent and read as one.
- **A union of texts keeps its text.** The generated server read `5` or `true` as JSON where every
  branch is a string or an enum of them, and handed it on as `Unknown` or refused it.
- **A `deepObject` member of a form body reaches the handler,** where the generated server dropped
  it.
- **Breaking: a form or multipart body that can be `null` or is an alias is written like any other.**
  An object under `explode: false` goes as `k,v` there where it was JSON, and a union with a number as
  JSON where it was plain text, so update both sides together.
- **A form body that is not an object is an error,** where the client sent an empty one.
- **An empty body is no longer missing where it is a value,** such as a required file without bytes
  or a required form with nothing set, which the generated server refused with a `400`. An optional
  multipart body that is left out is `None`, also without a `Content-Type`.
- **References into other parts of the document are followed,** as bundlers write them: to a
  parameter, response, request body, header or path item of another operation, such as
  `#/paths/~1a/get/parameters/0`, and with percent-encoded names such as `Foo%20Bar`. They were
  reported as `dangling-ref`.
- **Breaking: a required `readOnly` member is demanded of responses only, and a `writeOnly` one of
  requests only.** A create request can leave out the `id` that the service gives, and the generated
  server accepts it. One type for both ways, which strict decoding has, holds such a member as an `Option`,
  or as a `Presence` where it can be `null`. A union is no longer told apart by one, which can make it
  arbitrary JSON.
- **Breaking: a `204` has no body, whatever the description declares for it,** and neither has any other
  status that HTTP sends without one. The client reported a decode error for a correct reply where a
  JSON type was declared that cannot be `null`. `bodiless-status` reports the bodies that are left out.
- **A paginated stream compiles and runs for more pages.** A list that a strict page leaves out is an
  empty page, nullable items come as `Option`, and `preserve-optional-nullable` no longer refuses an
  optional, nullable cursor.
- **Breaking: a component or an operation gives way to the names of the generated modules.** A component
  `Site` becomes `Site2` under lenient decoding, and an operation `new` becomes `new2`, as for any other
  name that is taken. A `names` entry that asks for one of them is refused. Most of these did not compile.
- **Breaking: a multipart member that is one file or a list of files is a list of files.** It was an
  enum whose files were sent as JSON text; it is `Vec<Upload>`, one part for each. A member that can
  be a file or something else still sends its files as text, which is reported now.
- **Breaking: a schema that lists `null` beside an `allOf` keeps it.** Tools write a nullable reference as
  `type: object` with `nullable: true`, or `type: [object, "null"]`, beside an `allOf`; its generated type
  refused the `null` and is now an `Option`.
- **A paginated stream ends at a next cursor that is written as no parameter,** such as an empty list. It
  asked for the first page again and never ended.
- **Breaking: a component keeps its name when an inline schema asks for the same one.** The inline schema's
  type gets the number: with a `role` in `User`, the component `UserRole` was `UserRole2`.
- **Breaking: a component that extends an earlier one is known by its own name.** Configuration reaches
  it, where its keys were refused, and an entry for the component it extends no longer applies to it: a
  `type-unknown-fields` policy or a derive wanted on both needs an entry for each. A `names` entry keyed
  by pointer names the place that gives the type its name, not a schema inside it.
- **Breaking: an anonymous type that `type-derives`, `type-unknown-fields`, `extra-derives` or
  `json-schema` names by its pointer is no longer merged into an identical one,** which lost the entry
  without a word.
- **Breaking: a member is reported where it is written,** also one that a type takes over from a schema
  it extends, by diagnostics as by `Site::pointer`, and a `nullability-overrides` entry on such a member
  is kept. An `accept` entry may need the new location.
- **Breaking: the types inside a schema that extends another are named after it.**
  `ComponentsSchemasChildPropertiesDetail` is `ChildDetail`, the place of a schema in an `allOf` is no
  part of a name, and an inline schema that extends a component is named after its place, no longer
  after the component with a number.
- **Breaking: a nullable schema is its type or `null` wherever it is used.** What extends one with
  `allOf` keeps its own members and required names, where it became the nullable type or arbitrary
  JSON, and a member that is nullable twice is one `Option`. Types that were named beside an alias of
  their `Option` take its name: `CreateImageRequestQuality0` is `CreateImageRequestQuality`. A
  component that only makes another one nullable has no type of its own any more: `MaybePet` is
  `Option<Pet>` where it is used.
- **Breaking: a component that only refers to another one no longer names its type,** also where it
  is listed first. The type has the name of the component it is written in, and configuration reaches
  it by that name alone.
- **Breaking: the `null` of a variant is the union's own.** The variants hold no `Option` and the union
  is one, so a discriminated union with a nullable variant stays an enum where it was arbitrary JSON.
- **Breaking: a union flattened beside members no longer drops what a branch says of them.** Where a
  branch types the members it does not name, through `additionalProperties` or `patternProperties`, and
  a field beside the union would lose some of that, the schema is `serde_json::Value`, which is reported.

## v0.3.0

- **Generated conversions for deprecated unions compile without deprecation warnings.**
- **Breaking: a union of objects that name themselves beside closed objects without the tag is
  typed.** A payload with the tag is the variant it names, and one without it is the closed object
  whose required member it holds. The union's generated type is an enum where it was
  `serde_json::Value`.
- **A required member that arrives `null` reads as strict decoding reads it.** A member of any
  JSON value keeps the `null` instead of reporting drift and writing it back as absent, so a union
  no longer reads the object holding it as `Unknown`; a required `type: null` member's absence is
  drift that refuses the object, as it is under strict decoding.

## v0.2.0

- **Breaking: Swagger 2.0 documents are read natively.** A `swagger: "2.0"` document is read as
  the OpenAPI 3.0 document it converts to, and diagnostics and configuration name that document's
  positions. `BreakageClass` gains `UndeclaredMediaType` and `ServerScheme`, which an exhaustive
  `match` has to name.
- **An operation server the client cannot use is reported where it is written.** Where the
  document's own server is not an absolute `http(s)` URL, an operation's declared server is now an
  `unsupported-construct` finding rather than silently ignored, and a path item's server is
  reported once at the path item instead of at each operation.
- **Breaking: a parameter repeated within one list is reported.** OpenAPI forbids it; the list's
  last declaration is still the one read, and each earlier one is now a `repeated-parameter`
  finding at its own position, once per list. `BreakageClass` gains `RepeatedParameter`.
- **A discriminator mapping that is not read as a union is reported.** A `discriminator-edge-case`
  finding at the declaring schema names why: the schema merges constraints from other schemas,
  or its mapping resolves to one distinct variant or to none that reads differently from it.

## v0.1.0

- **Breaking: a binary server response streams.** Its arm carries an `axum::body::Body` instead
  of a buffered `Vec<u8>` or `Bytes`; bytes already in memory convert with `.into()`.
- **Breaking: a server response's typed header group is boxed, like its body.** Answer with
  `headers: Box::new(…Headers { .. })` or `.into()`; many typed headers no longer trip
  `clippy::large_enum_variant`.
- **A server response enum builds its error reply from a status.** It implements
  `server::ErrorResponse<B>` where the operation's `default` and error arms share one body type.
- **Operations a query in their path key tells apart, such as `/responses?beta=true` beside
  `/responses`, are served as their own operations.** `Route::from_matched_with_query` resolves
  them, and keys the server cannot tell apart stay client-only with an `unregistrable-route`
  diagnostic.
- **`map = "hash-map"` compiles under lenient decoding.**
- **Generated crates build without warnings on Rust 1.88 and newer, in every feature
  selection.** Manifests declare `serde`, `serde_json`, `indoc` and `thiserror` only where the
  code names them, and the `dead_code`, `type_complexity` and paginated-client `nonminimal_bool`
  warnings are gone.
- **Multipart requests send what their encoding declares.** A union of strings is a text part, a
  string whose encoding says JSON is JSON, an explicit null in a JSON part is sent, and a
  multipart schema that a JSON body also references keeps its upload fields.
- **More unions get a typed shape instead of arbitrary JSON:** a numeric enum split across
  branches, a string enum beside open or restricted strings, a scalar beside tagged objects, a
  union of required-only branches, and a branch that flattens its own union.
- **A tuple is generated only at an arity Rust supports.** A longer one stays arbitrary JSON with
  a diagnostic.
- **A response type that a request also uses keeps capturing undeclared members.**
- **A struct field on a cycle that an enum already boxes is no longer boxed again.**
- **A status range declared twice with different casing gets one client match arm.**
- **Operation types no longer collide with the client and server support re-exports.**

## v0.0.5

- **Breaking: server operations take a typed request context and answer with declared response
  headers.** `Api` gains `type Context: FromRequestParts<Self>`, extracted before any decoding and
  passed to every operation and to `on_rejection`, which now returns a full `Response`. Each
  response variant carries its typed headers, with `raw` for the rest.
- **The client reads declared response headers.** An arm with headers yields `{ body, headers }`;
  strict decoding fails with `Error::HeaderDecode`, lenient decoding reports a degradation.
- **A `default` response refuses a status that another arm claims.** The server answers `500`.

## v0.0.4

- **Breaking: generated crates are edition 2024 with `rust-version = "1.88"`.**
- **Breaking: exact number literals need the `exact-numbers` feature.** The library no longer
  turns on `serde_json/arbitrary_precision` in a dependent's build; without the feature, a number
  the model holds only rounded is reported as `inexact-number`. The CLI enables it.
- **Breaking: every open enum's fallback variant is `Unknown`.** A declared `unknown` value
  becomes `Unknown_`.
- **Size integers by their format.** `formats.integers = "by-format"`.
- **Leave the document's prose out of doc comments.** `docs = "none"`.
- **Accept reviewed findings by location.** `deny.accept` lets a deny policy pass findings at named
  locations, and generation fails once an accepted entry no longer occurs.
- **Generate the types a JSON Schema bundle's roots reach.** `progeny::generate_schemas`.
- **An inline schema is named by its title instead of its position.**
- **Many more unions get a typed shape:** serde's externally tagged enums, self-naming unions
  whose branches omit or alias their tag, members declared beside a union, open string enums, a
  discriminator base, `allOf`/`oneOf` inheritance families, and every discriminator mapping value.
- **Recursive and cyclic schemas generate finite types, and every walk terminates.**
- **The generated server reads requests as the document declares them:** object parameters
  member by member, cookies from every `Cookie` header, `allowReserved` values intact, every
  content type a wildcard body admits, and multipart parts that arrive twice or with duplicate
  headers refused.
- **The generated server answers a JSON `null` as JSON, and a ranged response variant carries the
  status it is sent with.**
- **The client sends each operation to the server its path item or operation declares, and a
  parameter declared with JSON content as that JSON text.**
- **Time values from the `time` crate are held in a shipped RFC 3339 wrapper.**
  `formats.date-time = "time"`.
- **A number no `i64` or `f64` holds keeps its digits through the buffered decoder.**

## v0.0.3

- **Breaking: the client takes each operation's inputs as a params struct the caller builds.**
- **The client decodes responses leniently into read forms and reports what it tolerated.**
  `decoding = "strict"` refuses drift instead.
- **The client sends credentials:** API keys in the query, a header or a cookie, and bearer, basic
  and OAuth2 tokens. A client holds none when no operation requires a scheme.
- **The client bounds the response bodies it reads and keeps them for the caller.**
- **Breaking: a body that breaks off is `Error::BodyRead`, not `Error::Decode`.** It carries the
  status and the transport error.
- **No client error contains the requested URL,** so an API key in its query cannot leak.
- **Generate `schemars::JsonSchema` impls and extra derives for selected types.** `json-schema` and
  `extra-derives`.
- **Optional nullable properties can keep absent, `null` and a value apart.**
  `preserve-optional-nullable` and `nullability-overrides`.
- **Generated crates have an `operations` reflection module.** `operations::Route` maps a matched
  route back to its operation.
- **Breaking: a member's site in a degradation report is a `support::MemberSite`,** whose
  `member()` returns the wire name directly.
- **Releases publish the `progeny` and `cargo-progeny` binaries and Homebrew casks.**

## v0.0.2

- **Generate a Rust crate from an OpenAPI 3.0 or 3.1 description:** shared types, a `reqwest`
  client and an `axum` server, as one crate or a workspace of types, client and server crates.
- **Paginate the operations a configuration declares.** `pagination`, keyed by operation id.
- **Every place the generated code cannot honor the description is a diagnostic,** and a `deny`
  policy fails generation on the classes or actions it names.
- **Hand-written serde implementations by default, to cut compile time.**
  `serde-impl = "derive-always"` goes back to serde's derive.

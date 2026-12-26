---
title: Diagnostics
description: Repairs, degradations and warnings, the breakage classes, and how a build refuses them.
weight: 4
---

# Diagnostics

Published API descriptions are broken in recurring, classifiable ways, so tolerance in progeny is a designed feature rather than accumulated patches: a closed taxonomy of actions, a closed catalogue of breakage classes, and a record for every deviation from the input document.

## A record

Each diagnostic names what progeny did (its **action**), which way the document was broken (its **breakage class**), where (a JSON Pointer into the document), and a sentence saying what was found and what was done about it. The CLI prints one per line:

```text
degrade: unsupported-construct at /components/schemas/FusionConnectionBackfillRequest/properties/streams: `minItems` narrows which values are valid in a way no Rust type expresses; the generated type accepts more than the document allows (2 occurrences) (see also /components/schemas/RowFilteringOperationNot/properties/conditions)
```

The same record as one JSON line is what the [corpus snapshots]({{< ref "corpus.md#diagnostics-snapshots" >}}) check in:

```json
{"class":"unsupported-construct","action":"degrade","location":"/components/schemas/FusionConnectionBackfillRequest/properties/streams","detail":"`minItems` narrows which values are valid in a way no Rust type expresses; the generated type accepts more than the document allows","occurrences":2,"related":["/components/schemas/RowFilteringOperationNot/properties/conditions"]}
```

A class that fires at scale is aggregated: one record per document carries the occurrence count, the first location, and the next few. A class whose every occurrence needs its own decision, such as a discriminator edge case, keeps one record per occurrence.

## Actions

| Action | Meaning |
| --- | --- |
| `repair` | A well-understood fix with confident semantics; the output is faithful to the document's evident intent. |
| `degrade` | Represented less precisely than the document asked, but soundly: [outward, never inward]({{< ref "generated-code.md#soundness-degrade-outward-never-inward" >}}). |
| `warn` | Generation unaffected; the document has a smell worth surfacing. |

Rejection is not an action. A document progeny cannot use at all is an error with no output, and there is no partial rejection: anything short of it produces output plus diagnostics. The reasons are {{< def "reason-unparsable" >}}unparsable{{< /def >}}, {{< def "reason-non-scalar-key" >}}non-scalar-key{{< /def >}}, {{< def "reason-not-an-object" >}}not-an-object{{< /def >}}, {{< def "reason-missing-version" >}}missing-version{{< /def >}}, {{< def "reason-unsupported-version" >}}unsupported-version{{< /def >}}, {{< def "reason-no-operations" >}}no-operations{{< /def >}}, and {{< def "reason-unsatisfiable-config" >}}unsatisfiable-config{{< /def >}} — a configuration that asks, by name, for something the document cannot be given.

## Breakage classes

The catalogue is closed, with no catch-all: a newly observed way for descriptions to be broken has to become a class of its own.

| Class | What it reports |
| --- | --- |
| {{< def "class-malformed-member" >}}malformed-member{{< /def >}} | A member progeny interprets held a value of the wrong shape; it is preserved verbatim and not read. |
| {{< def "class-missing-final-line-break" >}}missing-final-line-break{{< /def >}} | A YAML document ending inside a block scalar without a line break. |
| {{< def "class-repeated-key" >}}repeated-key{{< /def >}} | A key one mapping writes more than once, such as a second `/pets` under `paths`; the last value is the one read, and what the earlier ones declare is discarded. |
| {{< def "class-non-finite-number" >}}non-finite-number{{< /def >}} | A number the model cannot hold: YAML `.inf`/`.nan`, or one beyond an `f64` without `exact-numbers`. |
| {{< def "class-inexact-number" >}}inexact-number{{< /def >}} | A number held only as its nearest value, without `exact-numbers`. |
| {{< def "class-unsupported-dialect" >}}unsupported-dialect{{< /def >}} | A `$schema` naming a dialect progeny does not implement; interpreted as 2020-12. |
| {{< def "class-dynamic-scoping" >}}dynamic-scoping{{< /def >}} | `$dynamicRef`/`$dynamicAnchor`, resolved as the plain `$ref`/`$anchor` form. |
| {{< def "class-dangling-ref" >}}dangling-ref{{< /def >}} | A `$ref` that resolves to nothing, after the best-effort repairs. |
| {{< def "class-unknown-schema-type" >}}unknown-schema-type{{< /def >}} | A `type` value that is not one of the seven JSON Schema types. |
| {{< def "class-multi-parent-discriminator" >}}multi-parent-discriminator{{< /def >}} | A schema named by the discriminator mappings of more than one parent. |
| {{< def "class-discriminator-edge-case" >}}discriminator-edge-case{{< /def >}} | A discriminator whose mappings are incomplete or name variants implicitly. |
| {{< def "class-inheritance-discriminator" >}}inheritance-discriminator{{< /def >}} | A discriminator and mapping on a schema with no `oneOf`/`anyOf`, read as the union its mapping names. |
| {{< def "class-wild-union" >}}wild-union{{< /def >}} | A union whose "any combination may match" semantics has no faithful Rust type. |
| {{< def "class-colliding-operation-id" >}}colliding-operation-id{{< /def >}} | An operation without an `operationId`, one that sanitizes to a name another operation has, or one whose types would take a name the generated client or server already holds, such as `decode` and the client's `DecodeError`. |
| {{< def "class-connection-upgrade" >}}connection-upgrade{{< /def >}} | A switching-protocols response the generated surfaces do not hand over. |
| {{< def "class-bodiless-status" >}}bodiless-status{{< /def >}} | A body declared for a response that HTTP sends none with, such as a `204`; the arm is generated without it. |
| {{< def "class-repeated-status" >}}repeated-status{{< /def >}} | Two response keys that name the same status or range, such as `4XX` and `4xx`; the key that sorts first gets the arm, and the other is dropped. |
| {{< def "class-repeated-parameter" >}}repeated-parameter{{< /def >}} | A parameter one list declares again by the same name and location, which OpenAPI forbids; the list's last declaration is the one read, and each earlier one is dropped. |
| {{< def "class-query-serialization-style" >}}query-serialization-style{{< /def >}} | A parameter style combination OpenAPI leaves undefined, such as a list within a `deepObject`, which is sent as its JSON text. |
| {{< def "class-untyped-response-header" >}}untyped-response-header{{< /def >}} | A declared response header that gets no typed field — an invalid or case-duplicated name, a style other than `simple`, a shape `simple` cannot read back such as an object, a JSON `content` document that may be `null`, `Set-Cookie`, or a field the transport owns such as `Content-Length` or `Connection` — and travels in the raw headers instead. |
| {{< def "class-invalid-example" >}}invalid-example{{< /def >}} | An example payload that contradicts its own schema. |
| {{< def "class-invalid-default" >}}invalid-default{{< /def >}} | A `default` that does not typecheck against its own schema. |
| {{< def "class-unregistrable-route" >}}unregistrable-route{{< /def >}} | A route the generated router could not register, a collision, or a template and parameters that disagree. |
| {{< def "class-legacy-tuple-items" >}}legacy-tuple-items{{< /def >}} | The draft-04 tuple form `items: [A, B]`. |
| {{< def "class-legacy-ref-siblings" >}}legacy-ref-siblings{{< /def >}} | Keywords beside a `$ref` in a draft-07 or earlier bundle, which that draft ignores. |
| {{< def "class-legacy-dependencies" >}}legacy-dependencies{{< /def >}} | draft-07's `dependencies`. |
| {{< def "class-legacy-exclusive-bound" >}}legacy-exclusive-bound{{< /def >}} | The 3.0 boolean `exclusiveMinimum`/`exclusiveMaximum` in a 3.1 document. |
| {{< def "class-legacy-string-format" >}}legacy-string-format{{< /def >}} | The 3.0 `format: byte`/`binary` spelling in a 3.1 document. |
| {{< def "class-legacy-required-flag" >}}legacy-required-flag{{< /def >}} | The draft-03 `required: true` flag on a property. |
| {{< def "class-nullable-union-branch" >}}nullable-union-branch{{< /def >}} | A 3.0 union branch whose only content is `nullable: true`. |
| {{< def "class-multi-media-type" >}}multi-media-type{{< /def >}} | A position declaring several media types, of which one is primary, or only a wildcard, for which the schema decides the type. |
| {{< def "class-undeclared-media-type" >}}undeclared-media-type{{< /def >}} | A Swagger 2.0 body or response that no `consumes` or `produces` gives a media type, read as JSON or, for a file, as `application/octet-stream`; or form fields the declared media types cannot carry, sent as a form anyway. |
| {{< def "class-server-scheme" >}}server-scheme{{< /def >}} | Swagger 2.0 `schemes` that no server carries, because the document has no `host` to make an absolute server from. Requests use the scheme of the client's base URL. |
| {{< def "class-unsupported-construct" >}}unsupported-construct{{< /def >}} | A construct progeny does not interpret — `not`, `if`/`then`/`else`, `dependentSchemas`, `unevaluated*`, a value constraint such as `pattern` — so the type accepts more than the document allows. |
| {{< def "class-irreconcilable-all-of" >}}irreconcilable-all-of{{< /def >}} | An `allOf` whose branches cannot be merged into one shape. |
| {{< def "class-presence-collapse" >}}presence-collapse{{< /def >}} | An optional and nullable property collapsed onto one `Option`. |
| {{< def "class-access-collapse" >}}access-collapse{{< /def >}} | A `readOnly` or `writeOnly` property in a type that crosses the direction the marker excludes. |
| {{< def "class-encoding-collapse" >}}encoding-collapse{{< /def >}} | Never reported. A schema sent as `multipart/form-data` and also used at another wire position gets a second type for the multipart body; the class stays so that policies naming it still read. |
| {{< def "class-multipart-null" >}}multipart-null{{< /def >}} | A `multipart/form-data` member that can hold an explicit `null` its part cannot carry — a text or file part, a `null` element of a repeated text or file member, or a `null` repeated member as a whole — which the generated client sends as absent. A JSON part carries `null` as the JSON `null`. |
| {{< def "class-colliding-type-name" >}}colliding-type-name{{< /def >}} | Two shapes whose names sanitize to the same Rust identifier. |
| {{< def "class-unsatisfiable-derive" >}}unsatisfiable-derive{{< /def >}} | A derive asked of every type, or asked by name of a type whose read form cannot have it, left off the type that cannot have it. |
| {{< def "class-nonproductive-cycle" >}}nonproductive-cycle{{< /def >}} | Schemas whose lowered types are aliases and wrappers of one another with no member, element or `null` between them, such as two single-branch `oneOf`s naming each other; no finite value is one, so each is typed as arbitrary JSON. |
| {{< def "class-non-consuming-cycle" >}}non-consuming-cycle{{< /def >}} | Schemas whose lowered types reach one another through steps that read the same value again, such as a `oneOf` listing itself beside `null` or beside a string; wrappers whose only way out is `null` are typed as `()`, and every other such cycle as arbitrary JSON, so no decoder can recurse on one value forever. |
| {{< def "class-inheritance-cycle" >}}inheritance-cycle{{< /def >}} | A base whose `oneOf` or `anyOf` lists subtypes that each extend it through `allOf`, which merged whole would fold into each other; each subtype is read as the base's members and its own, without the base's union, and the base as the union of its subtypes, by its tag where it declares a discriminator. |

## Denying diagnostics

Strictness is caller policy rather than library judgement: progeny always returns every diagnostic, and the caller — a build script, a binary, CI — decides which ones stop the build. `[deny]` in `progeny.toml` says so by action, by class, or both:

```toml {title="progeny.toml"}
[deny]
actions = ["degrade"]
classes = ["dangling-ref"]
```

A vendored document with a few known findings can still fail the build on the next one. Each reviewed finding is accepted by its class, action and exact location:

```toml {title="progeny.toml"}
[[deny.accept]]
class = "unsupported-construct"
action = "degrade"
at = "/components/schemas/Thing/properties/p0"
reason = "the vendor's `not` is advisory"
```

An accepted finding is still reported, marked as accepted, and never denied. A new occurrence elsewhere, even inside the same schema, needs its own review. An entry that no longer matches anything is refused too, because it would let the same finding back in, unreviewed, if it ever returned.

The CLI exits non-zero when a diagnostic is denied or an accepted entry no longer occurs. A library caller asks `Config::denied` for the denied records and reads `Output::unmatched_accepts`.

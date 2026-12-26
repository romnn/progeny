//! The operation's parameters: merged, named, typed, and judged serializable or not.

use std::collections::{BTreeMap, BTreeSet};

use super::Build;
use crate::api::style::{self, ParamShape};
use crate::api::{Location, ParamContract, Reading, Style, reading};
use crate::contract::{ContractKind, Contracts, Namer, RustIdent, TypeIndex, TypeRef};
use crate::diag::{Action, BreakageClass, Ctx, Diagnostic, JsonPointer};
use crate::doc::{Operation, Parameter, PathItem};
use crate::shape::Docs;

/// The headers whose value is a credential by the header's own definition, whatever the
/// description says about the parameter.
const CREDENTIAL_HEADERS: [&str; 3] = ["authorization", "proxy-authorization", "cookie"];

impl Build<'_> {
    /// The operation's parameters, path-level ones included.
    ///
    /// Returns `None` when the operation cannot be called at all.
    pub(super) fn params(
        &mut self,
        operation: &Operation,
        item: &PathItem,
        at: &JsonPointer,
        ctx: &mut Ctx,
    ) -> Option<Vec<ParamContract>> {
        // An operation-level parameter overrides a path-level one with the same (name, in), which
        // is the specification's own rule; a map keyed by the pair implements it exactly.
        let mut merged: BTreeMap<(String, String), &Parameter> = BTreeMap::new();
        let listed = item
            .parameters
            .iter()
            .flatten()
            .chain(operation.parameters.iter().flatten());
        for node in listed {
            let Some(parameter) = self.resolved.parameter(node) else {
                continue;
            };
            let name = parameter.name.clone().unwrap_or_default();
            let location = parameter.location.clone().unwrap_or_default();
            merged.insert((name, location), parameter);
        }

        let mut used = Namer::default();
        // The params struct reserves this: `body` is the field the request body lives in, and a
        // parameter with the same name would declare the field twice. The other interface names —
        // `client`, `params`, `headers`, and the request's methods — live on the request struct,
        // which holds no parameter fields, so parameters keep those names freely. Reserved here
        // rather than in the renderer because which names the interface occupies is a fact about
        // the interface, and a renderer that renamed a parameter would be a renderer making a
        // decision.
        let _ = used.unique(RustIdent::field("body"));
        let mut params = Vec::new();
        for ((name, _), parameter) in merged {
            // A path parameter is required whatever the document says — the URL has a hole in it
            // either way — so the record carries the flag OpenAPI obliges the document to write,
            // and both halves of the interface treat the parameter as the URL does.
            let required = parameter.required.unwrap_or(false)
                || parameter.location.as_deref() == Some("path");
            let (ty, shape) = self.param_type(parameter);
            let style = match style::classify(parameter, shape) {
                Ok(style) => style,
                Err(undefined) => {
                    ctx.report(Diagnostic::new(
                        BreakageClass::QuerySerializationStyle,
                        Action::Degrade,
                        at.child("parameters").child(name.clone()),
                        if required {
                            format!(
                                "{}; the parameter is required, so the operation is skipped rather \
                                 than called without it",
                                undefined.detail
                            )
                        } else {
                            format!(
                                "{}; the parameter is optional, so it is left out and the rest of \
                                 the operation is generated",
                                undefined.detail
                            )
                        },
                    ));
                    if required {
                        return None;
                    }
                    continue;
                }
            };
            // Defined by OpenAPI and writable by the client — and still a degradation, because
            // the wire erases the parameter's name: an exploded `form` object's members travel
            // as their own query keys, and no server can tell them from any other member. The
            // handler's field is permanently absent; the parameter is kept because the calling
            // side is whole.
            if style.erased_by_explosion() {
                ctx.report(Diagnostic::new(
                    BreakageClass::QuerySerializationStyle,
                    Action::Degrade,
                    at.child("parameters").child(name.clone()),
                    if required {
                        "the parameter is an exploded `form` object, whose members travel under \
                         their own names with the parameter's name erased, so the generated \
                         handler can never see it; it is required, so the handler rejects every \
                         request and only the calling side of this operation is servable"
                    } else {
                        "the parameter is an exploded `form` object, whose members travel under \
                         their own names with the parameter's name erased, so the generated \
                         handler can never see it; it is optional, so the handler runs with the \
                         member always absent"
                    },
                ));
            }
            if style.style() == Style::DeepObject && holds_list(&ty, self.contracts) {
                ctx.report(list_in_brackets(at.child("parameters").child(name.clone())));
            }
            let credential = style.location() == Location::Header
                && CREDENTIAL_HEADERS
                    .iter()
                    .any(|header| header.eq_ignore_ascii_case(&name));
            // A JSON-content parameter's text is parsed as JSON before it is read, so it arrives
            // with its types and is kept as it is.
            let reading = if style.content() {
                Reading::Keep
            } else {
                reading::parameter(&ty, style.style(), self.contracts)
            };
            params.push(ParamContract {
                rust_name: used.unique(RustIdent::field(&name)),
                wire_name: name,
                credential,
                reading,
                style,
                required,
                ty,
                docs: Docs {
                    description: parameter.description.clone(),
                    deprecated: parameter.deprecated.unwrap_or(false),
                    ..Docs::default()
                },
            });
        }
        Some(params)
    }

    /// A parameter's type, and which of the three serialization shapes it has.
    pub(super) fn param_type(&self, parameter: &Parameter) -> (TypeRef, ParamShape) {
        // `content` on a parameter means "this value is a document in that media type", which is
        // one media type's worth of encoding rather than a style. Typed as its schema and treated
        // as a primitive, because what goes in the URL is the encoded text.
        let id = parameter.schema.or_else(|| {
            parameter
                .content
                .as_ref()
                .and_then(|content| content.values().find_map(|entry| entry.schema))
        });
        let Some(id) = id else {
            return (TypeRef::String, ParamShape::Primitive);
        };
        let key = crate::shape::key_of(self.resolved, id);
        let ty = self
            .contracts
            .type_of(&key)
            .cloned()
            .unwrap_or(TypeRef::String);
        // Derived from the *type the extraction decodes into*, not from the classified shape. The
        // two disagreed for orb's `status[]`: a nullable array classifies as a union, which is not
        // `Shape::Array`, so the shape said "primitive" while the rendered type was
        // `Option<Vec<String>>` — and the server, told it was reading a scalar, handed the typed
        // read a string it rejected. One source answering both questions is the fix, not a second
        // case in the old match.
        // A JSON document is one value on the wire whatever its type, written as its text.
        let shape = if style::json_content(parameter) {
            ParamShape::Primitive
        } else {
            param_shape(&ty, self.contracts)
        };
        (ty, shape)
    }
}

/// The finding for a `deepObject` that holds a list, at `location`.
pub(super) fn list_in_brackets(location: JsonPointer) -> Diagnostic {
    Diagnostic::new(
        BreakageClass::QuerySerializationStyle,
        Action::Degrade,
        location,
        "a `deepObject` holds a list, which neither OpenAPI nor a convention gives a spelling; \
         the client writes it as JSON text, which only a server that expects it reads",
    )
}

/// Whether a value of this type can hold a list below its own level, however deep.
pub(super) fn holds_list(ty: &TypeRef, contracts: &Contracts) -> bool {
    fn visit(ty: &TypeRef, contracts: &Contracts, seen: &mut BTreeSet<TypeIndex>) -> bool {
        match ty {
            TypeRef::Option(inner)
            | TypeRef::Presence(inner)
            | TypeRef::Boxed(inner)
            | TypeRef::Map(inner) => visit(inner, contracts, seen),
            TypeRef::Vec(_) | TypeRef::Array(..) | TypeRef::Tuple(_) => true,
            TypeRef::Named(index) if seen.insert(*index) => {
                match contracts
                    .get(*index)
                    .map(crate::contract::TypeContract::kind)
                {
                    Some(ContractKind::Struct { fields }) => {
                        fields.iter().any(|field| visit(&field.ty, contracts, seen))
                    }
                    Some(ContractKind::Tuple { .. }) => true,
                    Some(
                        ContractKind::Newtype { inner } | ContractKind::Alias { target: inner },
                    ) => visit(inner, contracts, seen),
                    Some(ContractKind::Enum { variants, .. }) => variants
                        .iter()
                        .any(|variant| visit(&variant.ty, contracts, seen)),
                    _ => false,
                }
            }
            _ => false,
        }
    }
    visit(ty, contracts, &mut BTreeSet::new())
}

/// Which of the serialization shapes a parameter's *type* has.
///
/// The type, not the classified schema shape, because the two can disagree and the type is the one
/// the extraction decodes into: orb's `status[]` is a nullable array, which classifies as a union
/// rather than as `Shape::Array`, so the old shape-side derivation said "primitive" while the
/// rendered field was `Option<Vec<String>>` — and the server rejected the very requests its own
/// client builds. Wrappers that do not change what the wire carries are looked through; named
/// types are looked *into*, because an alias of an array is an array on the wire.
pub(super) fn param_shape(ty: &TypeRef, contracts: &Contracts) -> ParamShape {
    shape_beyond(ty, contracts, &mut BTreeSet::new()).unwrap_or(ParamShape::Primitive)
}

/// [`param_shape`] with the named types looked into so far, or `None` for one of them: a type that
/// reaches itself through wrappers, such as `A(Option<Box<A>>)`, wraps nothing but itself on that
/// way, and one that two branches of a union share has said what it adds to the union.
fn shape_beyond(
    ty: &TypeRef,
    contracts: &Contracts,
    followed: &mut BTreeSet<TypeIndex>,
) -> Option<ParamShape> {
    let mut ty = ty;
    loop {
        match ty {
            TypeRef::Option(inner) | TypeRef::Presence(inner) | TypeRef::Boxed(inner) => ty = inner,
            TypeRef::Vec(_) | TypeRef::Array(..) | TypeRef::Tuple(_) => {
                return Some(ParamShape::Array);
            }
            // Serialized as an object; it only ever sits in a multipart body, never a parameter.
            TypeRef::Map(_) | TypeRef::Upload => return Some(ParamShape::Object),
            TypeRef::Named(index) if !followed.insert(*index) => return None,
            TypeRef::Named(index) => match contracts
                .get(*index)
                .map(crate::contract::TypeContract::kind)
            {
                Some(ContractKind::Struct { .. }) => return Some(ParamShape::Object),
                Some(ContractKind::Tuple { .. }) => return Some(ParamShape::Array),
                Some(ContractKind::Newtype { inner } | ContractKind::Alias { target: inner }) => {
                    ty = inner;
                }
                Some(ContractKind::Enum { variants, .. }) => {
                    let shapes: BTreeSet<ParamShape> = variants
                        .iter()
                        .filter_map(|variant| shape_beyond(&variant.ty, contracts, followed))
                        .collect();
                    let can_be_list = shapes.iter().any(|shape| shape.array() != Some(false));
                    let is_list = shapes.iter().all(|shape| shape.array() == Some(true));
                    return match (can_be_list, is_list) {
                        // No branch, or none that was not looked into already
                        (false, true) => None,
                        (false, false) => Some(ParamShape::Primitive),
                        (true, true) => Some(ParamShape::Array),
                        (true, false) => Some(ParamShape::PrimitiveOrArray),
                    };
                }
                // String enums and the other unions serialize as whatever scalar their value is;
                // `None` is an unresolvable index, which the type path renderer also treats as
                // opaque.
                // A *tagged* union's value is always an object, and it is still `Primitive`, the
                // ruling untagged object unions get too, so the two stay consistent.
                Some(
                    ContractKind::StringEnum { .. }
                    | ContractKind::TaggedEnum { .. }
                    | ContractKind::CarriedTagEnum { .. }
                    | ContractKind::KeyedEnum { .. },
                )
                | None => return Some(ParamShape::Primitive),
            },
            TypeRef::Unit
            | TypeRef::Bool
            | TypeRef::Integer(_)
            | TypeRef::F64
            | TypeRef::String
            | TypeRef::Format(_)
            | TypeRef::Value => return Some(ParamShape::Primitive),
        }
    }
}

#[cfg(test)]
mod tests {
    use color_eyre::eyre::{self, OptionExt as _};

    use serde_json::json;

    use crate::api::Location;
    use crate::api::style::ParamShape;
    use crate::api::tests::{model_of, with_paths};
    use crate::contract::TypeRef;
    use crate::diag::Action;

    #[test_util::test]
    fn an_optional_parameter_with_no_defined_serialization_is_dropped_and_the_operation_stays() {
        let (model, diagnostics) = model_of(with_paths(json!({
            "/pets": {
                "get": {
                    "operationId": "listPets",
                    "parameters": [
                        {"name": "filter", "in": "query", "style": "deepObject",
                         "schema": {"type": "array", "items": {"type": "string"}}},
                        {"name": "limit", "in": "query", "schema": {"type": "integer"}},
                    ],
                    "responses": {"200": {"description": "ok"}},
                },
            },
        })))?;
        assert_eq!(model.operations().len(), 1);
        let names: Vec<&str> = model.operations()[0]
            .params
            .iter()
            .map(|param| param.wire_name.as_str())
            .collect();
        assert_eq!(names, ["limit"]);
        assert!(
            diagnostics
                .iter()
                .any(|found| found.class() == crate::BreakageClass::QuerySerializationStyle)
        );
    }

    /// An exploded `form` object is defined, writable — and erased: its members travel under
    /// their own names, so no server can read the parameter back. The parameter stays (the
    /// calling side is whole) and the degradation is said out loud; it used to ship silently,
    /// with the handler's field permanently absent.
    #[test_util::test]
    fn an_exploded_form_object_parameter_is_kept_and_its_erasure_is_reported() {
        let (model, diagnostics) = model_of(with_paths(json!({
            "/videos": {
                "get": {
                    "operationId": "streamVideo",
                    "parameters": [
                        {"name": "streamOptions", "in": "query",
                         "schema": {"type": "object", "properties": {"bitrate": {"type": "integer"}}}},
                    ],
                    "responses": {"200": {"description": "ok"}},
                },
            },
        })))?;
        // The parameter survives — only the serving side is degraded.
        assert_eq!(model.operations().len(), 1);
        assert_eq!(model.operations()[0].params.len(), 1);
        let found: Vec<&str> = diagnostics
            .iter()
            .filter(|found| found.class() == crate::BreakageClass::QuerySerializationStyle)
            .map(crate::Diagnostic::detail)
            .collect();
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(found[0].contains("erased"), "{found:#?}");
        assert!(found[0].contains("always absent"), "{found:#?}");
    }

    #[test_util::test]
    fn a_required_parameter_with_no_defined_serialization_takes_the_operation_with_it() {
        let (model, _) = model_of(with_paths(json!({
            "/pets": {
                "get": {
                    "operationId": "listPets",
                    "parameters": [
                        {"name": "filter", "in": "query", "required": true, "style": "deepObject",
                         "schema": {"type": "array", "items": {"type": "string"}}},
                    ],
                    "responses": {"200": {"description": "ok"}},
                },
            },
        })))?;
        assert_eq!(model.operations(), []);
    }

    #[test_util::test]
    fn a_parameter_that_wants_a_name_the_params_struct_uses_takes_a_suffix() {
        // The params struct holds the request body in a field called `body`, so a parameter with
        // that name would declare the field twice and not compile. `client` is no such name: it
        // lives on the request struct, which holds no parameter fields — `jellyfin` declares a
        // query parameter called `client` and keeps it.
        let (model, _) = model_of(with_paths(json!({
            "/sessions": {
                "get": {
                    "operationId": "getSessions",
                    "parameters": [
                        {"name": "client", "in": "query", "schema": {"type": "string"}},
                        {"name": "body", "in": "query", "schema": {"type": "string"}},
                    ],
                    "responses": {"200": {"description": "ok"}},
                },
            },
        })))?;
        let params = &model.operations()[0].params;
        let names: Vec<(&str, &str)> = params
            .iter()
            .map(|param| (param.wire_name.as_str(), param.rust_name.as_str()))
            .collect();
        // The wire names are untouched; only the Rust side moves, which is the rule everywhere.
        assert_eq!(names, [("body", "body2"), ("client", "client")]);
    }

    #[test_util::test]
    fn a_path_parameter_the_template_never_names_is_left_out() {
        // Declared `in: path` with no matching template variable: the client has nowhere to
        // write it and the extractor nothing to read, so transcribing it — required, per the
        // path rule — would demand a value nobody can send and reject every request server-side.
        let (model, diagnostics) = model_of(with_paths(json!({
            "/pets": {
                "get": {
                    "operationId": "listPets",
                    "parameters": [{"name": "petId", "in": "path", "schema": {"type": "string"}}],
                    "responses": {"200": {"description": "ok"}},
                },
            },
        })))?;
        assert_eq!(model.operations()[0].params, []);
        let report = diagnostics
            .iter()
            .find(|diagnostic| diagnostic.detail().contains("no variable of `/pets`"))
            .ok_or_eyre("the drop is reported")?;
        assert_eq!(report.action(), Action::Degrade);
    }

    /// A list's last declaration of a (name, in) is the one read; each earlier one is reported
    /// once, where the list is written, however many operations share the list, and an operation
    /// overriding its path item's parameter is the specification's own rule and says nothing.
    #[test_util::test]
    fn a_parameter_a_list_repeats_is_read_from_its_last_declaration() {
        let ok = json!({"200": {"description": "ok"}});
        let mut document = with_paths(json!({
            "/pets": {
                "parameters": [
                    {"name": "trace", "in": "header", "schema": {"type": "integer"}},
                    {"name": "trace", "in": "header", "schema": {"type": "boolean"}},
                    {"name": "trace", "in": "header", "schema": {"type": "string"}},
                    {"name": "tenant", "in": "header", "schema": {"type": "string"}},
                ],
                "get": {
                    "operationId": "listPets",
                    "parameters": [
                        {"name": "tenant", "in": "header", "schema": {"type": "boolean"}},
                    ],
                    "responses": ok,
                },
                "post": {"operationId": "addPet", "responses": ok},
            },
            "/owners": {"$ref": "#/components/pathItems/Owners"},
        }));
        document["components"] = json!({"pathItems": {"Owners": {
            "get": {
                "operationId": "listOwners",
                "parameters": [
                    {"name": "limit", "in": "query", "schema": {"type": "integer"}},
                    {"name": "limit", "in": "query", "schema": {"type": "string"}},
                ],
                "responses": ok,
            },
        }}});
        let (model, diagnostics) = model_of(document)?;
        let ty = |operation: &str, name: &str| {
            model
                .operations()
                .iter()
                .find(|found| found.rust_name.as_str() == operation)
                .and_then(|found| found.params.iter().find(|param| param.wire_name == name))
                .map(|param| param.ty.clone())
        };
        // Each list's last declaration is read, and the operation's own `tenant` wins.
        assert_eq!(ty("list_pets", "trace"), Some(TypeRef::String));
        assert_eq!(ty("add_pet", "trace"), Some(TypeRef::String));
        assert_eq!(ty("list_pets", "tenant"), Some(TypeRef::Bool));
        assert_eq!(ty("list_owners", "limit"), Some(TypeRef::String));

        let repeated: Vec<(String, u32)> = diagnostics
            .iter()
            .filter(|found| found.class() == crate::BreakageClass::RepeatedParameter)
            .map(|found| (found.location().to_string(), found.occurrences().get()))
            .collect();
        assert_eq!(
            repeated,
            [
                ("/paths/~1pets/parameters/0".to_owned(), 1),
                ("/paths/~1pets/parameters/1".to_owned(), 1),
                (
                    "/components/pathItems/Owners/get/parameters/0".to_owned(),
                    1
                ),
            ]
        );
        assert!(
            diagnostics
                .iter()
                .filter(|found| found.class() == crate::BreakageClass::RepeatedParameter)
                .take(2)
                .all(|found| found.detail().contains("at `/paths/~1pets/parameters/2`")),
            "{diagnostics:?}"
        );
    }

    #[test_util::test]
    fn a_path_parameter_is_required_even_when_the_document_omits_the_flag() {
        // OpenAPI obliges a path parameter to say `required: true`; a document that forgets still
        // described a URL with a hole in it, and the record carries what the URL says.
        let (model, _) = model_of(with_paths(json!({
            "/pets/{petId}": {
                "get": {
                    "operationId": "showPetById",
                    "parameters": [{"name": "petId", "in": "path", "schema": {"type": "string"}}],
                    "responses": {"200": {"description": "ok"}},
                },
            },
        })))?;
        let param = &model.operations()[0].params[0];
        assert_eq!(param.wire_name, "petId");
        assert!(param.required);
    }

    /// A document whose one operation takes a query parameter typed by `A`, among `schemas`.
    fn querying(schemas: serde_json::Value) -> serde_json::Value {
        let mut document = with_paths(json!({
            "/x": {"get": {
                "operationId": "getX",
                "parameters": [{"name": "p", "in": "query", "schema": {"$ref": "#/components/schemas/A"}}],
                "responses": {"200": {"description": "ok"}},
            }},
        }));
        document["components"]["schemas"] = schemas;
        document
    }

    /// What the one parameter of a [`querying`] document became, and how many nonproductive
    /// cycles were reported on the way.
    #[derive(Debug, PartialEq, Eq)]
    struct Queried {
        array: bool,
        object: bool,
        cycles: usize,
    }

    fn queried(schemas: serde_json::Value) -> eyre::Result<Queried> {
        let (model, diagnostics) = model_of(querying(schemas))?;
        let param = model
            .operations()
            .first()
            .and_then(|operation| operation.params.first())
            .ok_or_eyre("the parameter is kept")?;
        Ok(Queried {
            array: param.style.array(),
            object: param.style.object(),
            cycles: diagnostics
                .iter()
                .filter(|found| found.class() == crate::BreakageClass::NonproductiveCycle)
                .count(),
        })
    }

    /// A union can be a scalar, a list, or both, and `deepObject` can hold a list, which is
    /// reported.
    #[test_util::test]
    fn a_union_with_a_list_is_a_scalar_or_a_list() {
        let list = |of: &str| json!({"type": "array", "items": {"type": of}});
        let parameter = |name: &str, style: &str, schema: serde_json::Value| json!({"name": name, "in": "query", "style": style, "schema": schema});
        let mut document = with_paths(json!({
            "/pets": {"get": {
                "operationId": "listPets",
                "parameters": [
                    parameter("nested", "form", json!({"$ref": "#/components/schemas/Nested"})),
                    parameter("either", "form", json!({"oneOf": [{"type": "string"}, list("string")]})),
                    parameter("lists", "form", json!({"oneOf": [list("integer"), list("boolean")]})),
                    parameter("pipes", "pipeDelimited", json!({"oneOf": [{"type": "string"}, list("string")]})),
                    parameter("deep", "deepObject", json!({"type": "object", "properties": {
                        "in": {"type": "object", "properties": {"ids": list("string")}},
                    }})),
                    parameter("plain", "deepObject", json!({"type": "object", "properties": {
                        "in": {"type": "object", "properties": {"id": {"type": "string"}}},
                    }})),
                    parameter("scalars", "form", json!({"oneOf": [{"type": "string"}, {"type": "integer"}]})),
                ],
                "responses": {"200": {"description": "ok"}},
            }},
        }));
        // Both branches lead to the one list.
        document["components"] = json!({"schemas": {
            "Ids": list("string"),
            "Some": {"oneOf": [{"$ref": "#/components/schemas/Ids"}, {"type": "null"}]},
            "Nested": {"oneOf": [
                {"$ref": "#/components/schemas/Some"},
                {"$ref": "#/components/schemas/Ids"},
                {"type": "integer"},
            ]},
        }});
        let (model, diagnostics) = model_of(document)?;
        let shapes: Vec<(&str, ParamShape)> = model.operations()[0]
            .params
            .iter()
            .map(|param| (param.wire_name.as_str(), param.style.shape()))
            .collect();
        assert_eq!(
            shapes,
            [
                ("deep", ParamShape::Object),
                ("either", ParamShape::PrimitiveOrArray),
                ("lists", ParamShape::Array),
                ("nested", ParamShape::PrimitiveOrArray),
                ("pipes", ParamShape::PrimitiveOrArray),
                ("plain", ParamShape::Object),
                ("scalars", ParamShape::Primitive),
            ]
        );
        let reported: Vec<String> = diagnostics
            .iter()
            .filter(|found| found.class() == crate::BreakageClass::QuerySerializationStyle)
            .map(|found| found.location().to_string())
            .collect();
        assert_eq!(reported, ["/paths/~1pets/get/parameters/deep"]);
    }

    /// A parameter typed by two unions naming only each other (#124) describes no finite value,
    /// so it is arbitrary JSON, a scalar on the wire, and the cycle is reported once.
    /// A union naming only itself is the same cycle at its shortest.
    #[test_util::test]
    fn a_parameter_typed_by_a_nonproductive_cycle_is_opaque_and_reported() {
        let opaque = Queried {
            array: false,
            object: false,
            cycles: 1,
        };
        let pair = queried(json!({
            "A": {"oneOf": [{"$ref": "#/components/schemas/B"}]},
            "B": {"oneOf": [{"$ref": "#/components/schemas/A"}]},
        }))?;
        assert_eq!(pair, opaque);
        let alone = queried(json!({"A": {"oneOf": [{"$ref": "#/components/schemas/A"}]}}))?;
        assert_eq!(alone, opaque);
    }

    /// A recursive type with a finite value stays recursive, so the walk deciding its shape meets
    /// it again and has to end there.
    /// A nullable wrapper around itself is a scalar on the wire, and a list of itself an array.
    #[test_util::test]
    fn a_parameter_typed_by_a_recursive_wrapper_has_a_shape() {
        let nullable = queried(json!({
            "A": {"oneOf": [{"$ref": "#/components/schemas/B"}, {"type": "null"}]},
            "B": {"oneOf": [{"$ref": "#/components/schemas/A"}]},
        }))?;
        assert_eq!(
            nullable,
            Queried {
                array: false,
                object: false,
                cycles: 0
            }
        );
        let list = queried(json!({
            "A": {"type": "array", "items": {"$ref": "#/components/schemas/A"}},
        }))?;
        assert_eq!(
            list,
            Queried {
                array: true,
                object: false,
                cycles: 0
            }
        );
    }

    #[test_util::test]
    fn an_operation_level_parameter_overrides_the_path_level_one_it_repeats() {
        let (model, _) = model_of(with_paths(json!({
            "/pets": {
                "parameters": [{"name": "limit", "in": "query", "schema": {"type": "string"}}],
                "get": {
                    "operationId": "listPets",
                    "parameters": [{"name": "limit", "in": "query", "required": true, "schema": {"type": "integer"}}],
                    "responses": {"200": {"description": "ok"}},
                },
            },
        })))?;
        let params = &model.operations()[0].params;
        assert_eq!(params.len(), 1);
        assert!(params[0].required);
        assert_eq!(params[0].ty, TypeRef::Integer(crate::shape::IntType::I64));
        assert_eq!(params[0].style.location(), Location::Query);
    }
}

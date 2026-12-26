//! The status arms: parsed from the response keys, typed, and put in overlap order.

use std::collections::{BTreeMap, BTreeSet};

use super::Build;
use super::body::{base_of, json_content_type};
use crate::api::{
    HeaderTypes, MODULE_TYPES, OperationContract, ResponseArm, ResponseBody, ResponseContract,
    StatusPattern, type_suffix,
};
use crate::contract::{Namer, RustIdent, TypeRef};
use crate::diag::{Action, BreakageClass, Ctx, Diagnostic, JsonPointer};
use crate::doc::{MaybeRef, MediaType, Operation, Response, is_media_range};
use crate::shape::Docs;

impl Build<'_> {
    /// The status arms, in the order overlap resolution puts them.
    pub(super) fn responses(
        &mut self,
        operation: &Operation,
        at: &JsonPointer,
        ctx: &mut Ctx,
    ) -> ResponseContract {
        let Some(responses) = &operation.responses else {
            return ResponseContract::default();
        };
        let at = at.child("responses");
        let mut used = Namer::default();
        let mut arms = Vec::new();
        // The key each pattern's arm came from.
        let mut claimed: BTreeMap<StatusPattern, &String> = BTreeMap::new();
        for (status, node) in &responses.statuses {
            let Some(pattern) = parse_status(status) else {
                ctx.report(Diagnostic::new(
                    BreakageClass::MalformedMember,
                    Action::Degrade,
                    at.child(status.clone()),
                    format!(
                        "`{status}` is neither a status code nor a range, so no arm is generated \
                         for it"
                    ),
                ));
                continue;
            };
            // `4XX` and `4xx`, or `404` and `0404`, are one pattern, and a client decodes a status
            // by one arm only: a second arm would be an unreachable match arm in the client and a
            // server variant no client could ever receive.
            if let Some(first) = claimed.get(&pattern) {
                ctx.report(Diagnostic::new(
                    BreakageClass::RepeatedStatus,
                    Action::Degrade,
                    at.child(status.clone()),
                    format!(
                        "`{status}` names the same status as `{first}`, whose arm is generated"
                    ),
                ));
                continue;
            }
            claimed.insert(pattern, status);
            if pattern == StatusPattern::Exact(101) {
                ctx.report(Diagnostic::new(
                    BreakageClass::ConnectionUpgrade,
                    Action::Degrade,
                    at.child(status.clone()),
                    "the response switches protocols, but the generated client does not return \
                     the upgraded connection and the generated server cannot serve it; only the \
                     status arm is generated",
                ));
            }
            arms.push(self.arm(pattern, node, &at.child(status.clone()), &mut used, ctx));
        }
        arms.sort_by_key(|arm| arm.status.precedence());

        let default = responses.default.as_ref().map(|node| {
            // The default arm claims whatever no other arm does, so it has no pattern of its own;
            // `Range(0)` is not a status any response can have, which is what makes it usable as
            // the sentinel here without colliding with a real arm.
            self.arm(
                StatusPattern::Range(0),
                node,
                &at.child("default"),
                &mut used,
                ctx,
            )
        });
        // What every arm decodes, so that a server that negotiates picks a type the client reads
        // whichever arm its answer lands in.
        let mut accept = Vec::new();
        for arm in arms.iter().chain(&default) {
            let range = match &arm.body {
                ResponseBody::Json { content_type, .. }
                | ResponseBody::Text { content_type }
                | ResponseBody::Bytes { content_type } => media_range(content_type),
                ResponseBody::Empty => continue,
            };
            if let Some(range) = range
                && !accept.contains(&range)
            {
                accept.push(range);
            }
        }
        // A preference and not a condition: an arm without content or under a wildcard can come as
        // anything, and a strict server would otherwise refuse with a `406` what it answers today.
        if !accept.is_empty() {
            accept.push("*/*;q=0.1".to_owned());
        }
        // After `accept` is known, because a service can pick its version by the media type that a
        // `204` declares.
        for arm in &mut arms {
            if arm.status.is_bodiless() && arm.body != ResponseBody::Empty {
                arm.body = ResponseBody::Empty;
                ctx.report(Diagnostic::new(
                    BreakageClass::BodilessStatus,
                    Action::Repair,
                    arm.origin.clone(),
                    "HTTP sends no body with this status, so the arm is generated without the \
                     one it declares",
                ));
            }
        }
        ResponseContract {
            arms,
            default,
            accept,
        }
    }

    fn arm(
        &mut self,
        status: StatusPattern,
        node: &MaybeRef<Response>,
        at: &JsonPointer,
        used: &mut Namer,
        ctx: &mut Ctx,
    ) -> ResponseArm {
        let name = RustIdent::variant(&status_name(status));
        let Some(response) = self.resolved.item(node) else {
            // The decision `miro` forces, made rather than discovered: a dangling *document-level*
            // reference degrades the position it is at, never the operation around it. 612 of these
            // in one document, and skipping an operation per reference would delete the API.
            ctx.report(Diagnostic::new(
                BreakageClass::DanglingRef,
                Action::Degrade,
                at.clone(),
                "the response references a component the document does not declare; the arm is \
                 generated rather than dropped, and its body, if the status has one, is arbitrary \
                 JSON",
            ));
            return ResponseArm {
                status,
                body: if status.is_bodiless() {
                    ResponseBody::Empty
                } else {
                    ResponseBody::Json {
                        ty: TypeRef::Value,
                        content_type: "application/json".to_owned(),
                    }
                },
                headers: Vec::new(),
                header_types: None,
                docs: Docs::default(),
                rust_name: used.unique(name),
                origin: at.clone(),
            };
        };

        let body = match response.content.as_ref() {
            // A response with no content is a status and nothing else: 204, and every arm that
            // says only what went wrong.
            None => ResponseBody::Empty,
            Some(content) => match self.select(content, at, ctx) {
                None => ResponseBody::Empty,
                Some((media_type, entry)) => self.response_body(media_type, entry, at, ctx),
            },
        };
        ResponseArm {
            status,
            body,
            headers: self.headers(response, at, ctx),
            // Named once every operation is, by `name_header_types`.
            header_types: None,
            docs: Docs {
                description: response.description.clone(),
                ..Docs::default()
            },
            rust_name: used.unique(name),
            origin: at.clone(),
        }
    }

    /// What an arm decodes, from the one media type its position reads.
    fn response_body(
        &self,
        media_type: &str,
        entry: &MediaType,
        at: &JsonPointer,
        ctx: &mut Ctx,
    ) -> ResponseBody {
        let ty = entry.schema.map_or(TypeRef::Value, |id| self.type_at(id));
        if let Some(content_type) = json_content_type(media_type, &ty, self.contracts) {
            if base_of(media_type).contains('*') {
                ctx.report(Diagnostic::new(
                    BreakageClass::MultiMediaType,
                    Action::Degrade,
                    at.child("content"),
                    format!(
                        "`{media_type}` names no content type; the response is read as \
                         `{content_type}`, which is the one the declared schema fits"
                    ),
                ));
            }
            // A response decodes into the read form of its type: the same type where the
            // strict and lenient shapes agree, the `read::` twin where they do not, and the
            // type itself under strict decoding.
            return ResponseBody::Json {
                ty: self.contracts.read_form(&ty),
                content_type: content_type.to_owned(),
            };
        }
        let content_type = media_type.to_owned();
        if base_of(media_type).starts_with("text/") {
            ResponseBody::Text { content_type }
        } else {
            ResponseBody::Bytes { content_type }
        }
    }
}

/// The media range `Accept` asks for a declared media type by, or `None` for one that asks for
/// nothing: `*/*`, or a stray member the document wrote beside its media types.
///
/// Without a `charset`, which says how text is written and which a server that compares parameters
/// would not find on what it offers, and without a `q`, which is a weight here.
fn media_range(media_type: &str) -> Option<String> {
    let base = base_of(media_type);
    if !is_media_range(&base) || base == "*/*" {
        return None;
    }
    let parameters = media_type.split(';').skip(1).map(str::trim).filter(|it| {
        let name = it
            .split('=')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        !["", "charset", "q"].contains(&name.as_str())
            && it.chars().all(|it| matches!(it, ' '..='~'))
    });
    Some(
        std::iter::once(base.as_str())
            .chain(parameters)
            .collect::<Vec<_>>()
            .join(";"),
    )
}

/// Names the payload and the header group of every arm that types a header, once every
/// operation has its stem.
///
/// `{Operation}{Arm}` can be another operation's type: `foo`'s `400` is `FooBadRequest`, which is
/// also `fooBad`'s request builder, and `foo`'s `500` is `FooInternalServerError`, which is
/// `fooInternalServer`'s enum of failures.
/// So every name a renderer builds from a stem and one of the [`type_suffix::ALL`] tails is
/// claimed first, for every operation, whether it is generated or not, beside the
/// [`MODULE_TYPES`] the operations' modules already hold.
/// Then each arm in model order takes the first of `FooBadRequest`, `FooBadRequest2`, … whose
/// payload and group are both free, so the two always share a spelling.
pub(super) fn name_header_types(operations: &mut [OperationContract]) {
    let mut taken: BTreeSet<String> = operations
        .iter()
        .flat_map(|operation| {
            let stem = operation.rust_name.type_stem();
            type_suffix::ALL.map(|suffix| RustIdent::stem_type(&stem, suffix).to_string())
        })
        .chain(MODULE_TYPES.map(str::to_owned))
        .collect();
    for operation in operations.iter_mut() {
        let stem = operation.rust_name.type_stem();
        let responses = &mut operation.responses;
        for arm in responses.arms.iter_mut().chain(responses.default.as_mut()) {
            if arm.headers.is_empty() {
                arm.header_types = None;
                continue;
            }
            for index in 1u32.. {
                let tail = if index == 1 {
                    arm.rust_name.to_string()
                } else {
                    format!("{}{index}", arm.rust_name)
                };
                let payload = RustIdent::stem_type(&stem, &tail);
                let group = RustIdent::stem_type(&stem, &format!("{tail}{}", type_suffix::HEADERS));
                if !taken.contains(payload.as_str()) && !taken.contains(group.as_str()) {
                    taken.insert(payload.to_string());
                    taken.insert(group.to_string());
                    arm.header_types = Some(HeaderTypes { payload, group });
                    break;
                }
            }
        }
    }
}

/// A status key as a pattern, or nothing when it is neither.
fn parse_status(key: &str) -> Option<StatusPattern> {
    if let Ok(code) = key.parse::<u16>() {
        // Anything outside the range HTTP defines is a typo rather than a status.
        return (100..600)
            .contains(&code)
            .then_some(StatusPattern::Exact(code));
    }
    let mut characters = key.chars();
    let first = characters.next()?.to_digit(10)?;
    let rest: String = characters.collect();
    if !rest.eq_ignore_ascii_case("xx") || !(1..=5).contains(&first) {
        return None;
    }
    u8::try_from(first).ok().map(StatusPattern::Range)
}

/// The variant name an arm contributes.
fn status_name(status: StatusPattern) -> String {
    match status {
        StatusPattern::Exact(code) => match code {
            200 => "Ok".to_owned(),
            201 => "Created".to_owned(),
            202 => "Accepted".to_owned(),
            204 => "NoContent".to_owned(),
            400 => "BadRequest".to_owned(),
            401 => "Unauthorized".to_owned(),
            403 => "Forbidden".to_owned(),
            404 => "NotFound".to_owned(),
            409 => "Conflict".to_owned(),
            422 => "UnprocessableEntity".to_owned(),
            429 => "TooManyRequests".to_owned(),
            500 => "InternalServerError".to_owned(),
            other => format!("Status{other}"),
        },
        StatusPattern::Range(0) => "Default".to_owned(),
        StatusPattern::Range(hundreds) => format!("Status{hundreds}xx"),
    }
}

#[cfg(test)]
mod tests {
    use color_eyre::eyre::{self, OptionExt as _};

    use serde_json::json;

    use super::parse_status;
    use crate::api::tests::{model_of, with_paths};
    use crate::api::{ResponseBody, StatusPattern};
    use crate::contract::{RustIdent, TypeRef};

    #[test_util::test]
    fn a_status_key_is_a_code_or_a_range_and_nothing_else() {
        assert_eq!(parse_status("200"), Some(StatusPattern::Exact(200)));
        assert_eq!(parse_status("2XX"), Some(StatusPattern::Range(2)));
        assert_eq!(parse_status("2xx"), Some(StatusPattern::Range(2)));
        assert_eq!(parse_status("999"), None);
        assert_eq!(parse_status("0XX"), None);
        assert_eq!(parse_status("x-vendor"), None);
        assert_eq!(parse_status(""), None);
    }

    #[test_util::test]
    fn a_configured_media_type_applies_to_a_response_position() -> eyre::Result<()> {
        // A preview endpoint declaring the image beside its JSON metadata: the preference picks
        // JSON, and a caller who wants the picture says so at the response's own pointer.
        let document = with_paths(json!({
            "/preview": {
                "get": {
                    "operationId": "getPreview",
                    "responses": {
                        "200": {
                            "description": "ok",
                            "content": {
                                "application/json": {"schema": {"type": "object", "properties": {"note": {"type": "string"}}}},
                                "image/jpeg": {"schema": {"type": "string", "format": "binary"}},
                            },
                        },
                    },
                },
            },
        }));
        let config = crate::config::Config {
            media_types: [(
                "/paths/~1preview/get/responses/200/content".to_owned(),
                "image/jpeg".to_owned(),
            )]
            .into_iter()
            .collect(),
            ..crate::config::Config::default()
        };
        let (model, _) = crate::api::tests::model_with(document, &config)?;
        // The pick also rides the request: a choice the server never hears is not one.
        assert_eq!(
            model.operations()[0].responses.accept,
            ["image/jpeg", "*/*;q=0.1"]
        );
        assert_eq!(
            model.operations()[0].responses.arms[0].body,
            ResponseBody::Bytes {
                content_type: "image/jpeg".to_owned()
            }
        );
        Ok(())
    }

    #[test_util::test]
    fn a_pick_on_an_error_arm_still_accepts_the_success_type() -> eyre::Result<()> {
        // Configuring the 404's decode is a natural thing to want when only the error arm is
        // ambiguous. The header must still say the client reads the 200's JSON, or a strictly
        // negotiating server answers 406 on the success path the configuration never mentioned.
        let document = with_paths(json!({
            "/x": {
                "get": {
                    "operationId": "getX",
                    "responses": {
                        "200": {
                            "description": "ok",
                            "content": {"application/json": {"schema": {"type": "boolean"}}},
                        },
                        "404": {
                            "description": "missing",
                            "content": {
                                "application/json": {"schema": {"type": "object"}},
                                "application/problem+json": {"schema": {"type": "object"}},
                            },
                        },
                    },
                },
            },
        }));
        let config = crate::config::Config {
            media_types: [(
                "/paths/~1x/get/responses/404/content".to_owned(),
                "application/problem+json".to_owned(),
            )]
            .into_iter()
            .collect(),
            ..crate::config::Config::default()
        };
        let (model, _) = crate::api::tests::model_with(document, &config)?;
        assert_eq!(
            model.operations()[0].responses.accept,
            ["application/json", "application/problem+json", "*/*;q=0.1"]
        );
        Ok(())
    }

    /// `Accept` names what each arm decodes, once, whether or not the configuration picked it.
    ///
    /// An arm without content decodes nothing, and `cloudflare` declares a response whose only
    /// media type is `string`, which no server could parse.
    #[test_util::test]
    fn a_request_accepts_what_every_arm_decodes() {
        let (model, _) = model_of(with_paths(json!({
            "/report": {"get": {"operationId": "getReport", "responses": {
                "200": {"description": "ok", "content": {
                    "application/json": {"schema": {"type": "boolean"}},
                    "text/csv": {"schema": {"type": "string"}},
                }},
                "202": {"description": "later", "content": {
                    "image/*": {"schema": {"type": "string", "format": "binary"}},
                }},
                "204": {"description": "nothing"},
                "400": {"description": "bad", "content": {
                    "application/json; charset=utf-8": {"schema": {"type": "string"}},
                }},
                "409": {"description": "worse", "content": {
                    "Text/CSV; charset=UTF-8;": {"schema": {"type": "string"}},
                }},
                "default": {"description": "odd", "content": {
                    "string": {"schema": {"type": "string"}},
                }},
            }}},
        })))?;
        assert_eq!(
            model.operations()[0].responses.accept,
            ["application/json", "image/*", "text/csv", "*/*;q=0.1"]
        );
    }

    /// A response declared only under a wildcard is what its schema says: JSON in the read form
    /// `application/json` would give it where the schema has a structure, and the bytes that
    /// arrived where it is text, binary or silent.
    #[test_util::test]
    fn a_wildcard_response_is_decided_by_its_schema() {
        let mut document = with_paths(json!({
            "/pets": {"post": {
                "operationId": "createPet",
                "requestBody": {"required": true, "content": {"application/json": {
                    "schema": {"$ref": "#/components/schemas/Pet"},
                }}},
                "responses": {
                    "200": {"description": "spring", "content": {
                        "*/*": {"schema": {"$ref": "#/components/schemas/Pet"}},
                    }},
                    "201": {"description": "any json", "content": {
                        "application/*+json": {"schema": {}},
                    }},
                    "202": {"description": "a name", "content": {
                        "*/*": {"schema": {"$ref": "#/components/schemas/Name"}},
                    }},
                    "203": {"description": "a file", "content": {
                        "*/*": {"schema": {"type": "string", "format": "binary"}},
                    }},
                    "206": {"description": "whatever", "content": {"*/*": {"schema": {}}}},
                    "400": {"description": "not a range of JSON", "content": {
                        "image/*": {"schema": {"$ref": "#/components/schemas/Pet"}},
                    }},
                },
            }},
        }));
        document["components"] = json!({"schemas": {
            "Pet": {"type": "object", "required": ["name"], "properties": {"name": {"type": "string"}}},
            "Name": {"type": "string"},
        }});
        let (model, diagnostics) = model_of(document)?;
        let operation = &model.operations()[0];
        let Some(crate::api::BodyContract::Json { ty: sent, .. }) = &operation.body else {
            eyre::bail!("the body is JSON");
        };
        let arms = &operation.responses.arms;
        let read = arms[0].body.json_type().ok_or_eyre("a JSON response")?;
        assert!(matches!(read, TypeRef::Named(_)), "{read:?}");
        assert_ne!(read, sent, "the read form is a type of its own");

        let json = |ty: &TypeRef| ResponseBody::Json {
            ty: ty.clone(),
            content_type: "application/json".to_owned(),
        };
        let bytes = |range: &str| ResponseBody::Bytes {
            content_type: range.to_owned(),
        };
        let bodies: Vec<_> = arms.iter().map(|arm| arm.body.clone()).collect();
        assert_eq!(
            bodies,
            [
                json(read),
                json(&TypeRef::Value),
                bytes("*/*"),
                bytes("*/*"),
                bytes("*/*"),
                bytes("image/*"),
            ]
        );
        // Each choice of a content type the document left open is reported.
        let reported: Vec<_> = diagnostics
            .iter()
            .filter(|found| found.class() == crate::BreakageClass::MultiMediaType)
            .map(|found| found.location().to_string())
            .collect();
        assert_eq!(
            reported,
            [
                "/paths/~1pets/post/responses/200/content",
                "/paths/~1pets/post/responses/201/content",
            ]
        );
    }

    #[test_util::test]
    fn a_response_referencing_a_component_that_does_not_exist_degrades_its_arm_not_its_operation() {
        // `miro`, in miniature: a reference to a `components.responses` section the document never
        // declares.
        let (model, diagnostics) = model_of(with_paths(json!({
            "/pets": {
                "get": {
                    "operationId": "listPets",
                    "responses": {
                        "200": {"$ref": "#/components/responses/200"},
                        "404": {"description": "gone"},
                    },
                },
            },
        })))?;
        assert_eq!(model.operations().len(), 1);
        let responses = &model.operations()[0].responses;
        assert_eq!(responses.arms.len(), 2);
        assert_eq!(responses.arms[0].status, StatusPattern::Exact(200));
        assert_eq!(
            responses.arms[0].body,
            ResponseBody::Json {
                ty: TypeRef::Value,
                content_type: "application/json".to_owned(),
            }
        );
        assert!(
            diagnostics
                .iter()
                .any(|found| found.class() == crate::BreakageClass::DanglingRef)
        );
    }

    #[test_util::test]
    fn a_switching_protocols_arm_names_the_connection_upgrade_progeny_does_not_perform() {
        let (model, diagnostics) = model_of(with_paths(json!({
            "/socket": {
                "get": {
                    "operationId": "connect",
                    "responses": {
                        "101": {"description": "switching protocols"},
                    },
                },
            },
        })))?;

        assert_eq!(
            model.operations()[0].responses.arms[0].status,
            StatusPattern::Exact(101)
        );
        assert!(
            diagnostics
                .iter()
                .any(|found| found.class() == crate::BreakageClass::ConnectionUpgrade)
        );
    }

    /// Two keys naming one status or one range get one arm, from the key that sorts first, and the
    /// other is reported rather than generated.
    ///
    /// The competing keys carry different bodies, so the test also says which one won.
    #[test_util::test]
    fn a_repeated_status_keeps_the_arm_of_the_key_that_sorts_first() -> eyre::Result<()> {
        let json = json!({"application/json": {"schema": {"type": "integer"}}});
        let text = json!({"text/plain": {"schema": {"type": "string"}}});
        let (model, diagnostics) = model_of(with_paths(json!({
            "/pets": {
                "get": {
                    "operationId": "listPets",
                    "responses": {
                        "4XX": {"description": "upper", "content": json.clone()},
                        "4xx": {"description": "lower", "content": text.clone()},
                        "0404": {"description": "padded", "content": json},
                        "404": {"description": "plain", "content": text},
                    },
                },
            },
        })))?;

        // One arm per pattern, each from the key that sorts first: `0404` and `4XX`.
        let arms = &model.operations()[0].responses.arms;
        let kept: Vec<_> = arms
            .iter()
            .map(|arm| (arm.status, arm.origin.to_string()))
            .collect();
        assert_eq!(
            kept,
            [
                (
                    StatusPattern::Exact(404),
                    "/paths/~1pets/get/responses/0404".to_owned()
                ),
                (
                    StatusPattern::Range(4),
                    "/paths/~1pets/get/responses/4XX".to_owned()
                ),
            ]
        );
        assert!(
            arms.iter()
                .all(|arm| matches!(arm.body, ResponseBody::Json { .. })),
            "{arms:?}"
        );

        // Each dropped key is reported at its own place, naming the key that won.
        let repeated: Vec<_> = diagnostics
            .iter()
            .filter(|found| found.class() == crate::BreakageClass::RepeatedStatus)
            .map(|found| (found.location().to_string(), found.detail().to_owned()))
            .collect();
        assert_eq!(
            repeated,
            [
                (
                    "/paths/~1pets/get/responses/404".to_owned(),
                    "`404` names the same status as `0404`, whose arm is generated".to_owned()
                ),
                (
                    "/paths/~1pets/get/responses/4xx".to_owned(),
                    "`4xx` names the same status as `4XX`, whose arm is generated".to_owned()
                ),
            ]
        );
        Ok(())
    }

    #[test_util::test]
    fn exact_arms_come_before_the_ranges_they_overlap() {
        let (model, _) = model_of(with_paths(json!({
            "/pets": {
                "get": {
                    "operationId": "listPets",
                    "responses": {
                        "5XX": {"description": "broken"},
                        "200": {"description": "ok"},
                        "2XX": {"description": "fine"},
                        "404": {"description": "gone"},
                        "default": {"description": "anything else"},
                    },
                },
            },
        })))?;
        let responses = &model.operations()[0].responses;
        let patterns: Vec<StatusPattern> = responses.arms.iter().map(|arm| arm.status).collect();
        assert_eq!(
            patterns,
            [
                StatusPattern::Exact(200),
                StatusPattern::Exact(404),
                StatusPattern::Range(2),
                StatusPattern::Range(5),
            ]
        );
        assert!(responses.default.is_some());
        assert_eq!(responses.arms[0].rust_name.as_str(), "Ok");
        assert_eq!(responses.arms[2].rust_name.as_str(), "Status2xx");
    }

    #[test_util::test]
    fn each_response_arm_carries_the_wire_kind_selected_for_it() {
        let (model, _) = model_of(with_paths(json!({
            "/payloads": {
                "get": {
                    "operationId": "payloads",
                    "responses": {
                        "200": {"description": "json", "content": {
                            "application/problem+json; charset=utf-8": {
                                "schema": {"type": "boolean"}
                            }
                        }},
                        "201": {"description": "text", "content": {
                            "TEXT/PLAIN; charset=utf-8": {"schema": {"type": "string"}}
                        }},
                        "202": {"description": "bytes", "content": {
                            "application/octet-stream": {
                                "schema": {
                                    "type": "string",
                                    "contentMediaType": "application/octet-stream"
                                }
                            }
                        }},
                        "204": {"description": "empty"},
                    },
                },
            },
        })))?;
        let arms = &model.operations()[0].responses.arms;
        // The exact declared spelling, parameters included: it is what the generated server
        // writes as the response's `Content-Type`.
        assert_eq!(
            arms[0].body,
            ResponseBody::Json {
                ty: TypeRef::Bool,
                content_type: "application/problem+json; charset=utf-8".to_owned(),
            }
        );
        assert_eq!(
            arms[1].body,
            ResponseBody::Text {
                content_type: "TEXT/PLAIN; charset=utf-8".to_owned(),
            }
        );
        assert_eq!(
            arms[2].body,
            ResponseBody::Bytes {
                content_type: "application/octet-stream".to_owned(),
            }
        );
        assert_eq!(arms[3].body, ResponseBody::Empty);
    }

    /// A status that can carry a body keeps it, and the request still asks for the media type that
    /// a `204` declares.
    /// The bodies of one document are one report, and `content: {}` declares none.
    #[test_util::test]
    fn a_status_without_a_body_has_none_whatever_it_declares() {
        let body = |media_type: &str| {
            json!({
                "description": "done",
                "content": {media_type: {"schema": {"type": "object"}}},
            })
        };
        let (model, diagnostics) = model_of(with_paths(json!({
            "/pets": {
                "delete": {
                    "operationId": "deletePets",
                    "responses": {
                        "200": body("application/json"),
                        "204": body("application/vnd.pets.v2+json"),
                        "304": body("application/json"),
                        "2XX": body("application/json"),
                    },
                },
                "post": {
                    "operationId": "feedPets",
                    "responses": {"204": {"description": "done", "content": {}}},
                },
            },
        })))?;
        let responses = &model
            .operations()
            .iter()
            .find(|operation| operation.rust_name.as_str() == "delete_pets")
            .ok_or_eyre("the operation is generated")?
            .responses;
        let empty: Vec<StatusPattern> = responses
            .arms
            .iter()
            .filter(|arm| arm.body == ResponseBody::Empty)
            .map(|arm| arm.status)
            .collect();
        assert_eq!(
            empty,
            [StatusPattern::Exact(204), StatusPattern::Exact(304)]
        );
        assert!(
            responses
                .accept
                .contains(&"application/vnd.pets.v2+json".to_owned()),
            "{:?}",
            responses.accept
        );
        let reported: Vec<String> = diagnostics
            .iter()
            .filter(|found| found.class() == crate::BreakageClass::BodilessStatus)
            .map(|found| found.location().to_string())
            .collect();
        assert_eq!(reported, ["/paths/~1pets/delete/responses/204"]);
    }

    /// Every arm's payload and header group, as `Operation.Arm: Payload / Group`, in model order;
    /// an arm that types no header has neither.
    fn header_types(model: &crate::api::ApiModel) -> Vec<String> {
        model
            .operations()
            .iter()
            .flat_map(|operation| {
                let responses = &operation.responses;
                responses
                    .arms
                    .iter()
                    .chain(&responses.default)
                    .map(move |arm| match &arm.header_types {
                        Some(types) => format!(
                            "{}.{}: {} / {}",
                            operation.rust_name, arm.rust_name, types.payload, types.group
                        ),
                        None => format!("{}.{}: none", operation.rust_name, arm.rust_name),
                    })
            })
            .collect()
    }

    /// An arm's payload and group take a suffix where `{Operation}{Arm}` is a type another
    /// operation generates, and keep their plain names otherwise.
    ///
    /// `foo`'s `400` would be `FooBadRequest`, the request builder of `fooBad`, and its `500`
    /// `FooInternalServerError`, the enum of failures `fooInternalServer` would have with a
    /// second error: every such name is claimed whether the renderers emit it or not, so a
    /// description gaining an error arm does not rename another operation's payload.
    #[test_util::test]
    fn an_arm_type_another_operation_generates_takes_a_suffix() {
        let typed = json!({"X-Reason": {"schema": {"type": "string"}}});
        let (model, _) = model_of(with_paths(json!({
            "/a": {"get": {"operationId": "foo", "responses": {
                "400": {"description": "refused", "headers": typed},
                "404": {"description": "missing", "headers": typed},
                "500": {"description": "failed", "headers": typed},
            }}},
            "/b": {"get": {"operationId": "fooBad", "responses": {
                "204": {"description": "done"},
            }}},
            "/c": {"get": {"operationId": "fooInternalServer", "responses": {
                "204": {"description": "done", "headers": typed},
            }}},
        })))?;
        assert_eq!(
            header_types(&model),
            [
                "foo.BadRequest: FooBadRequest2 / FooBadRequest2Headers",
                "foo.NotFound: FooNotFound / FooNotFoundHeaders",
                "foo.InternalServerError: FooInternalServerError2 / FooInternalServerError2Headers",
                "foo_bad.NoContent: none",
                "foo_internal_server.NoContent: FooInternalServerNoContent / FooInternalServerNoContentHeaders",
            ]
        );
    }

    /// Two arms whose `{Operation}{Arm}` meet are told apart in model order, the payload and its
    /// group together.
    ///
    /// No two arm names the model gives today end alike, so the arms here are renamed the way an
    /// arm named after a status phrase would be: `fooNot`'s `Found` meets `foo`'s `NotFound`.
    #[test_util::test]
    fn two_arms_whose_types_meet_are_told_apart_in_model_order() {
        let typed = json!({"X-Reason": {"schema": {"type": "string"}}});
        let (mut model, _) = model_of(with_paths(json!({
            "/a": {"get": {"operationId": "foo", "responses": {
                "404": {"description": "missing", "headers": typed},
            }}},
            "/b": {"get": {"operationId": "fooNot", "responses": {
                "302": {"description": "elsewhere", "headers": typed},
            }}},
        })))?;
        let found = model
            .operations
            .get_mut(1)
            .and_then(|operation| operation.responses.arms.first_mut())
            .ok_or_eyre("`fooNot`'s arm")?;
        found.rust_name = RustIdent::variant("Found");
        super::name_header_types(&mut model.operations);
        assert_eq!(
            header_types(&model),
            [
                "foo.NotFound: FooNotFound / FooNotFoundHeaders",
                "foo_not.Found: FooNotFound2 / FooNotFound2Headers",
            ]
        );
    }
}

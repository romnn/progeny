//! Declared pagination, resolved against the document that has to support it.
//!
//! **Never detected.** 62 of the corpus's 78 documents paginate and no two agree on how to say so:
//! the cursor parameter is called `offset` 541 times, `page` 319, `cursor` 213, `after` 198, and on
//! through `page_token`, `page[cursor]`, `PageToken` and `start`. The response side is the same —
//! `next`, `next_page`, `has_more`, `next_cursor`, `NextToken`, and a `Hasmore` that is somebody's
//! typo. Detection would be a table of vendor spellings pretending to be a rule, which is what the
//! predecessor did and what did not generalize to this corpus.
//!
//! So the caller declares it, and **every name in the declaration is checked against the document**
//! before anything is generated. A cursor parameter that no operation has, a member path that does
//! not resolve, an `items` path that is not a list — each is a hard error naming what it looked for
//! and what it found. The caller stated an intent about one named operation; generating a method
//! that cannot work, or quietly skipping it, would both be worse than refusing.

use crate::config::{Config, Pagination};
use crate::contract::{ContractKind, Contracts, Presence, RustIdent, TypeIndex, TypeRef};
use crate::diag::{JsonPointer, RejectError, RejectKind};

use super::{Location, OperationContract};

/// One operation's validated pagination, in the terms the renderer needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PaginationContract {
    /// The cursor parameter's Rust name, for the params field the stream sets.
    pub(crate) cursor_param: RustIdent,
    /// What the params field holds the cursor in, from the outside in.
    pub(crate) cursor_wraps: Vec<Wrap>,
    /// Whether the cursor can be a value that is written as no parameter, such as an empty list,
    /// which asks for the first page again.
    pub(crate) cursor_vanishes: bool,
    /// Member path to the next cursor, one step per member.
    pub(crate) next_cursor: Vec<Step>,
    /// Member path to the page's items, one step per member.
    pub(crate) items: Vec<Step>,
    /// The element type of `items`, which is what the stream yields.
    pub(crate) item: TypeRef,
    /// The variant of the response enum the stream reads, and its type.
    pub(crate) success: RustIdent,
}

/// One member on a path through the page.
///
/// The holder and the wire name are what a degradation at this member is reported under, so a
/// stream can ask a page's report whether the path it is about to walk was read intact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Step {
    /// The Rust name of the member.
    pub(crate) rust_name: RustIdent,
    /// The member's wire name.
    pub(crate) wire_name: String,
    /// The struct the member belongs to, in the form the response decodes into.
    pub(crate) holder: TypeIndex,
    /// What the member holds its value in, from the outside in.
    pub(crate) wraps: Vec<Wrap>,
}

/// Something that a stream takes a value out of, and puts the next cursor back into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wrap {
    Option,
    /// The type that tells absent from `null`.
    Presence,
    Box,
}

/// Attach every declaration to its operation, or refuse to generate.
pub(crate) fn attach(
    operations: &mut [OperationContract],
    contracts: &Contracts,
    config: &Config,
) -> Result<(), RejectError> {
    for (name, declared) in &config.pagination {
        // The one `Address` grammar every keyed map resolves through: a `/`-prefixed key is the
        // operation's position in the document, anything else is the generated method name — the
        // operation's namespace, as a component name is a type's.
        let address = crate::config::Address::parse(name);
        let Some(operation) = operations.iter_mut().find(|operation| {
            address.names(
                Some(operation.rust_name.as_str()),
                &operation.origin.to_string(),
            )
        }) else {
            return Err(RejectError::new(
                RejectKind::UnsatisfiableConfig,
                format!(
                    "the configuration declares pagination for `{name}`, which is not an operation \
                     this document has"
                ),
            ));
        };
        let resolved = resolve(operation, declared, contracts)?;
        operation.pagination = Some(resolved);
    }
    Ok(())
}

fn resolve(
    operation: &OperationContract,
    declared: &Pagination,
    contracts: &Contracts,
) -> Result<PaginationContract, RejectError> {
    let at = operation.origin.clone();
    let cursor = cursor_param(operation, declared, &at)?;

    let (success, response) = success_arm(operation).ok_or_else(|| {
        reject(
            &at,
            format!(
                "`{}` declares pagination and has no success response to read a page out of",
                operation.rust_name
            ),
        )
    })?;

    let Walked {
        steps: items,
        ty: item_ty,
        ..
    } = walk(
        &response,
        &declared.items,
        contracts,
        &at,
        operation,
        "items",
    )?;
    let item = match item_ty {
        TypeRef::Vec(inner) => *inner,
        other => {
            return Err(reject(
                &at,
                format!(
                    "`{}` declares its items at `{}`, which is {} rather than a list, so there is \
                     nothing for the stream to yield",
                    operation.rust_name,
                    declared.items,
                    describe(&other)
                ),
            ));
        }
    };

    let Walked {
        steps: next_cursor,
        ty: cursor_ty,
        presence: cursor_presence,
    } = walk(
        &response,
        &declared.next_cursor,
        contracts,
        &at,
        operation,
        "next-cursor",
    )?;
    // Having no next cursor to send is the only thing that ends the stream, so a member that is
    // always present would loop forever. Required rather than worked around: the alternatives —
    // stopping on an empty string, on an empty page — are conventions the declaration did not state
    // and this has no business assuming. Judged by what the description declares rather than by the
    // member's type: in a read form every member is an `Option`, and the one the service always
    // sends is no less always sent for it.
    if cursor_presence == Presence::Required {
        return Err(reject(
            &at,
            format!(
                "`{}` reads its next cursor from `{}`, which is always present; the stream ends \
                 when the service stops sending one, so that member has to be optional",
                operation.rust_name, declared.next_cursor
            ),
        ));
    }
    // The cursor goes back out through the parameter it came from, so the two have to be the same
    // shape. Checked rather than coerced: a cursor read as a number and sent as a string is the
    // kind of mismatch that only shows up against the live service.
    let (param_wraps, param_ty) = unwrapped(&cursor.ty, contracts);
    if cursor_ty != param_ty {
        return Err(reject(
            &at,
            format!(
                "`{}` reads its next cursor from `{}`, which is {}, and sends it as `{}`, which is \
                 {}; the stream would have to invent a conversion",
                operation.rust_name,
                declared.next_cursor,
                describe(&cursor_ty),
                declared.cursor_param,
                describe(&param_ty)
            ),
        ));
    }

    let optional = (!cursor.required).then_some(Wrap::Option);
    Ok(PaginationContract {
        cursor_param: cursor.rust_name.clone(),
        cursor_wraps: optional.into_iter().chain(param_wraps).collect(),
        cursor_vanishes: !cursor.style.content()
            && !matches!(
                param_ty,
                TypeRef::String
                    | TypeRef::Integer(_)
                    | TypeRef::F64
                    | TypeRef::Bool
                    | TypeRef::Format(_)
            ),
        next_cursor,
        items,
        item,
        success,
    })
}

/// The query parameter the declaration names as the cursor, or the refusal naming what it had.
fn cursor_param<'a>(
    operation: &'a OperationContract,
    declared: &Pagination,
    at: &JsonPointer,
) -> Result<&'a super::ParamContract, RejectError> {
    operation
        .params_at(Location::Query)
        .find(|param| param.wire_name == declared.cursor_param)
        .ok_or_else(|| {
            let had: Vec<&str> = operation
                .params_at(Location::Query)
                .map(|param| param.wire_name.as_str())
                .collect();
            reject(
                at,
                format!(
                    "`{}` declares its cursor as the query parameter `{}`, which it does not have; \
                     it has {}",
                    operation.rust_name,
                    declared.cursor_param,
                    if had.is_empty() {
                        "no query parameters".to_owned()
                    } else {
                        format!("`{}`", had.join("`, `"))
                    }
                ),
            )
        })
}

/// The one arm answering a 2xx, which is the page the stream reads.
///
/// Exactly one, not the first of several. When a document declares two success statuses the client
/// hands back an enum, and a stream would have to decide which variant carries a page — a decision
/// the document did not make and this is in no position to invent.
///
/// "Success" is [`super::StatusPattern::is_success`], the same rule the client's `send()` decodes
/// by.
/// A second spelling of the rule here once refused a document declaring only `2XX` — an arm the
/// client happily decodes — and that class of disagreement has produced a non-compiling client
/// before (`weather-gov`, at stage 5).
fn success_arm(operation: &OperationContract) -> Option<(RustIdent, TypeRef)> {
    let mut successes = operation
        .responses
        .arms
        .iter()
        .filter(|arm| arm.status.is_success());
    let Some(only) = successes.next() else {
        // No declared success at all: `send()` decodes the `default` arm as this operation's
        // success (see the client's `success_arms`), so the stream reads its page out of the
        // same arm. Refusing here while `send()` returns the typed page was the two-answers
        // disagreement the doc comment above warns about.
        let default = operation.responses.default.as_ref()?;
        return Some((default.rust_name.clone(), default.body.json_type()?.clone()));
    };
    if successes.next().is_some() {
        return None;
    }
    Some((only.rust_name.clone(), only.body.json_type()?.clone()))
}

/// Where a walk ended: the steps it took, and the last member's declared presence and the type of
/// the value it holds.
struct Walked {
    steps: Vec<Step>,
    ty: TypeRef,
    presence: Presence,
}

/// Follow a dotted path of wire names through named struct types.
fn walk(
    from: &TypeRef,
    path: &str,
    contracts: &Contracts,
    at: &JsonPointer,
    operation: &OperationContract,
    what: &str,
) -> Result<Walked, RejectError> {
    let (wraps, mut current) = unwrapped(from, contracts);
    if !wraps.is_empty() {
        return Err(reject(
            at,
            format!(
                "`{}` declares its {what} at `{path}`, and answers with a page that can be `null`, \
                 which has no members",
                operation.rust_name
            ),
        ));
    }
    let mut presence = Presence::Required;
    let mut steps = Vec::new();
    for (depth, segment) in path.split('.').enumerate() {
        // An optional member *inside* a path would make the generated access a question rather than
        // a field read, and the answer — skip the page, end the stream, treat it as empty — is not
        // one the declaration states. The last member may be optional: a next cursor that is absent
        // is exactly how a service says "this was the last page". Declared presence, not the
        // member's type: a read form makes every member an `Option`, and the question is what the
        // description promises.
        if depth > 0 && presence != Presence::Required {
            return Err(reject(
                at,
                format!(
                    "`{}` declares its {what} at `{path}`, and the member before `{segment}` is \
                     optional; a path through an absent member has no reading this can pick for you",
                    operation.rust_name
                ),
            ));
        }
        let TypeRef::Named(index) = current else {
            return Err(reject(
                at,
                format!(
                    "`{}` declares its {what} at `{path}`, and `{segment}` is being looked for in \
                     {}, which has no members",
                    operation.rust_name,
                    describe(&current)
                ),
            ));
        };
        let Some((holder, ContractKind::Struct { fields })) = contracts
            .get(index)
            .map(|contract| (index, contract.kind()))
        else {
            return Err(reject(
                at,
                format!(
                    "`{}` declares its {what} at `{path}`, and `{segment}` is being looked for in a \
                     type that is not a struct",
                    operation.rust_name
                ),
            ));
        };
        let Some(field) = fields.iter().find(|field| field.wire_name == segment) else {
            let had: Vec<&str> = fields
                .iter()
                .map(|field| field.wire_name.as_str())
                .collect();
            return Err(reject(
                at,
                format!(
                    "`{}` declares its {what} at `{path}`, and no member of that type is called \
                     `{segment}`; it has `{}`",
                    operation.rust_name,
                    had.join("`, `")
                ),
            ));
        };
        let (wraps, value) = unwrapped(&field.ty, contracts);
        steps.push(Step {
            rust_name: field.rust_name.clone(),
            wire_name: field.wire_name.clone(),
            holder,
            wraps,
        });
        presence = field.presence;
        current = value;
    }
    Ok(Walked {
        steps,
        ty: current,
        presence,
    })
}

/// What `ty` holds a value in, from the outside in, and the type of that value, with every alias on
/// the way replaced by what it names.
fn unwrapped(ty: &TypeRef, contracts: &Contracts) -> (Vec<Wrap>, TypeRef) {
    let mut wraps = Vec::new();
    let mut current = ty;
    loop {
        let (wrap, inner) = match contracts.unaliased(current) {
            TypeRef::Option(inner) => (Wrap::Option, inner),
            TypeRef::Presence(inner) => (Wrap::Presence, inner),
            TypeRef::Boxed(inner) => (Wrap::Box, inner),
            value => return (wraps, value.clone()),
        };
        wraps.push(wrap);
        current = inner;
    }
}

/// What a type is, in words a configuration error can use.
fn describe(ty: &TypeRef) -> String {
    match ty {
        TypeRef::Named(_) => "a named type".to_owned(),
        TypeRef::Vec(inner) => format!("a list of {}", describe(inner)),
        TypeRef::Map(_) => "a map".to_owned(),
        TypeRef::String => "a string".to_owned(),
        TypeRef::Bool => "a boolean".to_owned(),
        TypeRef::Integer(_) | TypeRef::F64 => "a number".to_owned(),
        TypeRef::Value => "arbitrary JSON".to_owned(),
        TypeRef::Unit => "nothing".to_owned(),
        other => format!("{other:?}"),
    }
}

fn reject(at: &JsonPointer, message: String) -> RejectError {
    RejectError::new(RejectKind::UnsatisfiableConfig, message).at(at.clone())
}

#[cfg(test)]
mod tests {
    use color_eyre::eyre::{self, OptionExt as _};
    use serde_json::{Value, json};

    use crate::config::{Config, Pagination};
    use crate::diag::Ctx;
    use crate::{contract, doc::parse as doc_parse, normalize, resolve, shape};

    /// A listing operation with a cursor, a next cursor and a page of items.
    fn document() -> Value {
        json!({
            "openapi": "3.1.0",
            "paths": {
                "/pets": {
                    "get": {
                        "operationId": "listPets",
                        "parameters": [
                            {"name": "cursor", "in": "query", "schema": {"type": "string"}},
                        ],
                        "responses": {"200": {
                            "description": "ok",
                            "content": {"application/json": {
                                "schema": {"$ref": "#/components/schemas/Page"},
                            }},
                        }},
                    },
                },
            },
            "components": {"schemas": {
                "Page": {
                    "type": "object",
                    "required": ["items"],
                    "properties": {
                        "items": {"type": "array", "items": {"$ref": "#/components/schemas/Pet"}},
                        "next": {"type": "string"},
                        "total": {"type": "integer"},
                    },
                },
                "Pet": {"type": "object", "properties": {"name": {"type": "string"}}},
            }},
        })
    }

    fn build(declared: Pagination) -> eyre::Result<()> {
        build_on(document(), declared)
    }

    fn build_on(document: Value, declared: Pagination) -> eyre::Result<()> {
        let config = Config {
            pagination: [("list_pets".to_owned(), declared)].into_iter().collect(),
            ..Config::default()
        };
        let mut ctx = Ctx::new();
        let normalized = normalize::normalize(document, &mut ctx)?;
        let parsed = doc_parse::document(normalized, &mut ctx);
        let resolved = resolve::resolve(parsed, &mut ctx);
        let shapes = shape::classify(&resolved, crate::config::IntegerWidth::Wide, &mut ctx);
        let contracts = contract::build(&resolved, &shapes, &config, &mut ctx)?;
        super::super::build(&resolved, &shapes, &contracts, &config, &mut ctx)?;
        Ok(())
    }

    fn declaring(cursor: &str, next: &str, items: &str) -> Pagination {
        Pagination {
            cursor_param: cursor.to_owned(),
            next_cursor: next.to_owned(),
            items: items.to_owned(),
        }
    }

    #[test_util::test]
    fn a_declaration_the_document_supports_is_accepted() {
        build(declaring("cursor", "next", "items"))?;
    }

    /// A `2XX` arm is the success the client renders, so it is the page the stream reads.
    ///
    /// The success rule is `StatusPattern::is_success`, not a locally spelled `Exact(2xx)`: an
    /// operation declaring only the range key used to be refused with "no success response" while
    /// the generated `send()` decoded that very arm as the success type — two answers to one
    /// question, and the stricter one was wrong.
    #[test_util::test]
    fn a_range_success_is_a_page_like_an_exact_one() {
        let mut document = document();
        let responses = &mut document["paths"]["/pets"]["get"]["responses"];
        let arm = responses
            .as_object_mut()
            .ok_or_eyre("test fixture should contain this value")?
            .remove("200")
            .ok_or_eyre("test fixture should contain this value")?;
        responses
            .as_object_mut()
            .ok_or_eyre("test fixture should contain this value")?
            .insert("2XX".to_owned(), arm);
        build_on(document, declaring("cursor", "next", "items"))?;
    }

    /// The `default` arm counts as the page only when nothing else claims success — the same
    /// rule the client's `success_arms` decodes by, and the same disagreement class as the
    /// range-key case above: `send()` returned the typed page while this refused to stream it.
    #[test_util::test]
    fn a_default_only_success_is_a_page_too() {
        let mut document = document();
        let responses = &mut document["paths"]["/pets"]["get"]["responses"];
        let arm = responses
            .as_object_mut()
            .ok_or_eyre("test fixture should contain this value")?
            .remove("200")
            .ok_or_eyre("test fixture should contain this value")?;
        responses
            .as_object_mut()
            .ok_or_eyre("test fixture should contain this value")?
            .insert("default".to_owned(), arm);
        build_on(document, declaring("cursor", "next", "items"))?;
    }

    /// Each refusal names what it looked for and what the document had instead.
    ///
    /// The message matters as much as the refusal: a caller who mistypes a member name is owed the
    /// list of members, not "invalid configuration". These are the four ways a declaration can be
    /// wrong, and the corpus survey is why they are worth spelling out — 62 documents paginate and
    /// every one of them will be declared by hand.
    #[test_util::test]
    fn a_cursor_parameter_the_operation_does_not_have_is_refused_by_name() {
        let error = build(declaring("page", "next", "items"))
            .err()
            .ok_or_eyre("the test expects this operation to fail")?;
        let error = error.to_string();
        assert!(error.contains("`page`"), "{error}");
        assert!(error.contains("`cursor`"), "{error}");
    }

    #[test_util::test]
    fn a_member_that_does_not_exist_is_refused_with_the_ones_that_do() {
        let error = build(declaring("cursor", "nextCursor", "items"))
            .err()
            .ok_or_eyre("the test expects this operation to fail")?;
        let error = error.to_string();
        assert!(error.contains("nextCursor"), "{error}");
        assert!(error.contains("`items`"), "{error}");
    }

    #[test_util::test]
    fn items_that_are_not_a_list_are_refused() {
        let error = build(declaring("cursor", "next", "total"))
            .err()
            .ok_or_eyre("the test expects this operation to fail")?;
        let error = error.to_string();
        assert!(error.contains("rather than a list"), "{error}");
    }

    /// A next cursor that is always present would never end the stream.
    #[test_util::test]
    fn a_required_next_cursor_is_refused() {
        let error = build(declaring("cursor", "items", "items"))
            .err()
            .ok_or_eyre("the test expects this operation to fail")?;
        let error = error.to_string();
        assert!(error.contains("always present"), "{error}");
    }

    /// A page that can be `null` would leave the stream nothing to read a member of.
    #[test_util::test]
    fn a_page_that_can_be_null_is_refused() {
        let mut document = document();
        document["components"]["schemas"]["MaybePage"] =
            json!({"anyOf": [{"$ref": "#/components/schemas/Page"}, {"type": "null"}]});
        document["paths"]["/pets"]["get"]["responses"]["200"]["content"]["application/json"]["schema"] =
            json!({"$ref": "#/components/schemas/MaybePage"});
        let error = build_on(document, declaring("cursor", "next", "items"))
            .err()
            .ok_or_eyre("the test expects this operation to fail")?;
        let error = error.to_string();
        assert!(error.contains("page that can be `null`"), "{error}");
    }

    #[test_util::test]
    fn a_declaration_for_an_operation_that_does_not_exist_is_refused() {
        let config = Config {
            pagination: [(
                "list_owners".to_owned(),
                declaring("cursor", "next", "items"),
            )]
            .into_iter()
            .collect(),
            ..Config::default()
        };
        let mut ctx = Ctx::new();
        let normalized = normalize::normalize(document(), &mut ctx)?;
        let parsed = doc_parse::document(normalized, &mut ctx);
        let resolved = resolve::resolve(parsed, &mut ctx);
        let shapes = shape::classify(&resolved, crate::config::IntegerWidth::Wide, &mut ctx);
        let contracts = contract::build(&resolved, &shapes, &config, &mut ctx)?;
        let error = super::super::build(&resolved, &shapes, &contracts, &config, &mut ctx)
            .err()
            .ok_or_eyre("an operation that does not exist cannot be declared")?;
        assert!(error.to_string().contains("list_owners"), "{error}");
    }
}

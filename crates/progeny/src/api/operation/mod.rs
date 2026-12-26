//! Walking the document's paths into operations.
//!
//! Three tolerance rules govern everything here, and they are the same rule seen from three
//! distances:
//!
//! * **A position degrades before an operation does.** A response body progeny cannot type becomes
//!   `serde_json::Value`; the operation stays. `miro` writes 612 references to a
//!   `components.responses` section it never declares, and skipping an operation per reference
//!   would delete most of that API over one missing member.
//! * **An operation degrades before it disappears.** An optional parameter with no defined
//!   serialization is omitted, because a caller who never sets it is unaffected.
//! * **An operation disappears only when calling it is impossible.** A *required* parameter with no
//!   defined serialization, or a path variable no parameter declares, leaves nothing that could be
//!   sent — and a method that cannot build its own request is worse than a method that is absent.
//!
//! One module per cluster: [`param`] what travels beside the body, [`body`] the one body and its
//! media type, [`response`] the status arms and the types their headers are generated as, and
//! [`header`] the headers each declares — and this file, which walks the paths and names what it
//! finds.

mod body;
mod header;
mod param;
mod response;

use super::route::{self, PathTemplate};
use super::style::Location;
use super::{ApiModel, Method, OperationContract, ParamContract};
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

use crate::config::Config;
use crate::contract::{Contracts, Namer, RustIdent, TypeRef};
use crate::diag::{Action, BreakageClass, Ctx, Diagnostic, JsonPointer, RejectError, RejectKind};
use crate::doc::{Operation, PathItem, Server};
use crate::resolve::ResolvedDocument;
use crate::schema::SchemaId;
use crate::shape::Docs;

/// Every operation the document declares, named and lowered.
///
/// # Errors
///
/// Returns a rejection when [`Config::media_types`] names a content position the document does
/// not have, or a media type the position does not declare. The caller picked a position by
/// pointer and stated an intent that cannot be honoured, and quietly ignoring it would be the
/// forbidden failure mode applied to the configuration instead of to the document.
pub(super) fn run(
    resolved: &ResolvedDocument,
    contracts: &Contracts,
    config: &Config,
    ctx: &mut Ctx,
) -> Result<ApiModel, RejectError> {
    let mut build = Build {
        resolved,
        contracts,
        config,
        content_positions: BTreeMap::new(),
        null_members: BTreeSet::new(),
        namer: Namer::holding(&super::MODULE_METHODS),
        stems: Namer::default(),
        schemes: super::security::schemes(resolved, ctx),
        servers: super::servers(resolved),
    };
    let mut operations = Vec::new();
    // Webhooks are deliberately absent: they are carried losslessly in the document model and are
    // not rendered in v1, and an operation the caller cannot call has no business in the catalogue
    // of operations the caller can call.
    let paths = resolved
        .document()
        .paths
        .as_ref()
        .map(|paths| &paths.items)
        .into_iter()
        .flatten();
    for (route, item) in paths {
        let Some(item) = resolved.item(item) else {
            continue;
        };
        build.path_item(item, route, &mut operations, ctx);
    }
    build.check_media_type_requests()?;
    response::name_header_types(&mut operations);

    super::registrable::classify(&mut operations, ctx);
    // A client holds a credential only to send it. When no operation requires a scheme the
    // client sends, a setter would hold a value that no request carries.
    let mut schemes = build.schemes;
    if operations
        .iter()
        .all(|operation| operation.security.is_empty())
    {
        schemes.clear();
    }
    super::security::name_setters(&mut schemes, &mut build.namer);
    Ok(ApiModel {
        operations,
        servers: build.servers,
        schemes,
    })
}

struct Build<'a> {
    resolved: &'a ResolvedDocument,
    contracts: &'a Contracts,
    config: &'a Config,
    /// Every content position visited and the media types it declares, recorded only while
    /// [`Config::media_types`] has entries to validate against.
    content_positions: BTreeMap<String, Vec<String>>,
    /// The multipart members already reported as unable to carry an explicit `null`, each with
    /// what it loses.
    ///
    /// A member is a schema property, which every operation sending that schema shares, so it is
    /// reported once per loss rather than once per operation; another operation's encoding can
    /// lose its `null` another way, which is reported too.
    null_members: BTreeSet<(JsonPointer, String, &'static str)>,
    /// Method names, kept unique across the whole client.
    namer: Namer,
    /// The camel stems the renderers build per-operation type names from (`X1Params`,
    /// `X1Response`), claimed beside the method names: the stem derivation is not injective
    /// (`x_1` and `x1` both camel to `X1`), so unique method names alone still let two
    /// operations' generated types collide.
    stems: Namer,
    /// The schemes the client sends, read before the walk so each operation can name the ones
    /// it requires.
    schemes: Vec<super::security::CredentialScheme>,
    /// The document's servers, read before the walk so each operation's own server can be
    /// settled against the default it would replace.
    servers: Vec<super::ServerEntry>,
}

impl Build<'_> {
    /// Every [`Config::media_types`] entry, checked against the positions the walk visited.
    fn check_media_type_requests(&self) -> Result<(), RejectError> {
        for (position, requested) in &self.config.media_types {
            let Some(declared) = self.content_positions.get(position) else {
                return Err(RejectError::new(
                    RejectKind::UnsatisfiableConfig,
                    format!(
                        "the configuration picks a media type at `{position}`, and no generated \
                         body or response has content there"
                    ),
                ));
            };
            if !declared.iter().any(|entry| entry == requested) {
                return Err(RejectError::new(
                    RejectKind::UnsatisfiableConfig,
                    format!(
                        "the configuration picks `{requested}` at `{position}`, and the position \
                         declares only {}",
                        declared
                            .iter()
                            .map(|entry| format!("`{entry}`"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                ));
            }
        }
        Ok(())
    }
}

impl Build<'_> {
    fn path_item(
        &mut self,
        item: &PathItem,
        route: &str,
        out: &mut Vec<OperationContract>,
        ctx: &mut Ctx,
    ) {
        let at = JsonPointer::root().child("paths").child(route);
        let template = match route::parse(route) {
            Ok(template) => template,
            Err(malformed) => {
                ctx.report(Diagnostic::new(
                    BreakageClass::UnregistrableRoute,
                    Action::Degrade,
                    at,
                    format!(
                        "{}; every operation on this path is skipped, because a request to it \
                         cannot be addressed",
                        malformed.detail
                    ),
                ));
                return;
            }
        };

        // The path item's server, settled by the first generated operation that inherits it, so
        // a server several operations share is reported once, where it is written.
        let shared = OnceCell::new();
        for (method, operation) in item.operations() {
            let at = at.child(method.slug());
            if let Some(built) =
                self.operation(operation, item, method, &template, route, &at, &shared, ctx)
            {
                out.extend(built);
            }
        }
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "an operation is the product of its document node, the path item above it, its \
                  method, its route, where it sits and the server its path item's operations \
                  share; threading them through a struct would put the same values one \
                  indirection further away"
    )]
    fn operation(
        &mut self,
        operation: &Operation,
        item: &PathItem,
        method: Method,
        template: &PathTemplate,
        route: &str,
        at: &JsonPointer,
        shared: &OnceCell<Option<super::ServerOverride>>,
        ctx: &mut Ctx,
    ) -> Option<Vec<OperationContract>> {
        let mut params = self.params(operation, item, at, ctx)?;

        // A parameter declared `in: path` whose name matches no template variable can ride no
        // URL: the client has nowhere to write it and the server extractor nothing to read, so
        // transcribing it — a required field per the path rule — would make a field nobody can
        // send and an extraction no request satisfies. It is left out instead.
        params.retain(|param| {
            let ghost = param.style.location() == Location::Path
                && !template.variables().any(|name| name == param.wire_name);
            if ghost {
                ctx.report(Diagnostic::new(
                    BreakageClass::UnregistrableRoute,
                    Action::Degrade,
                    at.child("parameters").child(param.wire_name.clone()),
                    format!(
                        "the path parameter `{}` matches no variable of `{route}`, so no \
                         request can carry it; it is left out",
                        param.wire_name
                    ),
                ));
            }
            !ghost
        });

        // A template variable nothing declares leaves a hole in the URL. Checked after the
        // parameters, because path-level parameters count and only the merge knows all of them.
        let declared: Vec<String> = params
            .iter()
            .filter(|param| param.style.location() == Location::Path)
            .map(|param| param.wire_name.clone())
            .collect();
        let unbound = route::unbound(template, &declared);
        if !unbound.is_empty() {
            ctx.report(Diagnostic::new(
                BreakageClass::UnregistrableRoute,
                Action::Degrade,
                at.clone(),
                format!(
                    "the path names {} that no path parameter declares, so the URL cannot be \
                     built; the operation is skipped",
                    unbound
                        .iter()
                        .map(|name| format!("`{name}`"))
                        .collect::<Vec<_>>()
                        .join(" and ")
                ),
            ));
            return None;
        }

        let security = self.security(operation, &mut params);
        // Settled only once the operation is known to be generated: a server nothing sends a
        // request to loses nothing.
        let server = self.operation_server(operation, item, at, shared, ctx);

        let rust_name = self.name(operation, method, route, at, ctx);
        // Body first, then responses: the order the struct literal used to evaluate them in, kept
        // so that hoisting the calls does not reorder their diagnostics under the fold cap.
        let bodies = self.bodies(operation, at, ctx);
        let mut responses = self.responses(operation, at, ctx);
        if method == Method::Head {
            // A `HEAD` response has no body on the wire — the transport strips it, whatever the
            // handler wrote — so the schemas these arms declare document the `GET` twin, not
            // anything this operation can receive. Decoding them is how the wire probe found this:
            // every `HEAD` in `jellyfin` failed on a body that HTTP guarantees is absent. The arms
            // and their statuses stay; only the payload type becomes what a bodiless response
            // actually carries.
            for arm in responses.arms.iter_mut().chain(responses.default.as_mut()) {
                arm.body = crate::api::ResponseBody::Empty;
            }
        }
        let (body, variants) = match bodies {
            Some(body::BodyVariants { primary, variants }) => (Some(primary), variants),
            None => (None, Vec::new()),
        };
        let primary = OperationContract {
            rust_name,
            method,
            path: template.clone(),
            params,
            body,
            responses,
            docs: docs_of(operation),
            // Filled in once every operation exists: whether a route collides is a question about
            // the whole set, so it cannot be answered while the set is still being built.
            registrable: None,
            body_variant: false,
            pagination: None,
            origin: at.clone(),
            security,
            server,
        };
        // One sibling method per further declared media type. Everything but the name, the body,
        // and the sentence saying which encoding it sends is the primary's: same route, same
        // parameters, same responses.
        let mut built = Vec::with_capacity(1 + variants.len());
        for (media_type, variant_body) in variants {
            let base = primary.rust_name.as_str();
            let suffix = body::method_suffix(&media_type);
            let rust_name = self.claim(&RustIdent::method(&[format!("{base}_{suffix}")]));
            let mut docs = docs_of(operation);
            let sent = format!(
                "The same operation as `{base}`, sending the `{media_type}` body this position \
                 also declares."
            );
            docs.description = Some(match docs.description.take() {
                Some(original) => indoc::formatdoc! {"
                    {sent}

                    {original}"},
                None => sent,
            });
            let mut variant = primary.clone();
            variant.rust_name = rust_name;
            variant.body = Some(variant_body);
            variant.docs = docs;
            variant.body_variant = true;
            built.push(variant);
        }
        built.insert(0, primary);
        Some(built)
    }

    /// The scheme alternatives the operation requires, marking the header parameters that carry
    /// one of the schemes' credentials on the way: such a parameter is as secret as the scheme.
    fn security(&self, operation: &Operation, params: &mut [ParamContract]) -> Vec<Vec<usize>> {
        for param in params.iter_mut() {
            if param.style.location() == Location::Header
                && self
                    .schemes
                    .iter()
                    .filter_map(|scheme| scheme.place.header())
                    .any(|header| header.eq_ignore_ascii_case(&param.wire_name))
            {
                param.credential = true;
            }
        }
        super::security::requirement(
            operation,
            self.resolved.document().security.as_ref(),
            &self.schemes,
        )
    }

    /// The method name, kept unique across the client.
    ///
    /// An `operationId` when there is one, because that is the name the document chose and a
    /// reader of both will look for it. Otherwise the method and the route, which is deterministic
    /// and says where the call goes.
    fn name(
        &mut self,
        operation: &Operation,
        method: Method,
        route: &str,
        at: &JsonPointer,
        ctx: &mut Ctx,
    ) -> RustIdent {
        let declared = operation
            .id
            .as_deref()
            .map(str::trim)
            .filter(|id| !id.is_empty());
        let wanted = if let Some(id) = declared {
            RustIdent::method(std::slice::from_ref(&id.to_owned()))
        } else {
            {
                let mut segments = vec![method.slug().to_owned()];
                segments.extend(
                    route
                        .split('/')
                        .filter(|segment| !segment.is_empty())
                        .map(|segment| segment.trim_matches(['{', '}']).to_owned()),
                );
                let synthesized = RustIdent::method(&segments);
                // The sentence names no identifier on purpose: a detail that varies per occurrence
                // cannot be aggregated, and most documents that omit one `operationId` omit every
                // one of them. The count is the finding; the names are in the generated source.
                ctx.report(Diagnostic::new(
                    BreakageClass::CollidingOperationId,
                    Action::Repair,
                    at.clone(),
                    "the operation declares no `operationId`, so its method is named after its \
                     method and path; adding one to the document pins the name",
                ));
                synthesized
            }
        };

        let unique = self.claim(&wanted);
        if unique != wanted {
            let message = match super::module_type_taken_by(&wanted.type_stem()) {
                Some(module_type) => format!(
                    "an operation called `{wanted}` would define a second `{module_type}` beside \
                     the generated module's own, so it is called `{unique}`"
                ),
                None if super::MODULE_METHODS.contains(&wanted.as_str()) => format!(
                    "an operation called `{wanted}` would define that method a second time beside \
                     the generated module's own, so it is called `{unique}`"
                ),
                None => format!(
                    "another operation is already called `{wanted}`, so this one is called \
                     `{unique}`; the two are told apart by a suffix because nothing in the \
                     document tells them apart"
                ),
            };
            ctx.report(Diagnostic::new(
                BreakageClass::CollidingOperationId,
                Action::Repair,
                at.clone(),
                message,
            ));
        }
        unique
    }

    /// A method name that is free in both spellings: its own, and the camel stem the renderers
    /// derive the operation's type names from. A taken stem sends the method name to its next
    /// suffix, so `x_1` beside `x1` becomes `x_12` rather than colliding at `X1Params`, and so
    /// does a stem whose types would take one of [`MODULE_TYPES`]: `decode` becomes `decode2`
    /// rather than defining a second `DecodeError`.
    ///
    /// [`MODULE_TYPES`]: crate::api::MODULE_TYPES
    fn claim(&mut self, wanted: &RustIdent) -> RustIdent {
        loop {
            let candidate = self.namer.unique(wanted.clone());
            // Keyed through `type_name` rather than verbatim, as it always was: the key folds
            // `GetXY` and `GetXy` together, which is stricter than the stems themselves, and
            // loosening it would rename operations existing consumers already spell.
            let stem = candidate.type_stem();
            // Claimed even when a module type then refuses it, so the refused stem still keeps a
            // later operation whose stem folds to the same key from taking it.
            let free = self
                .stems
                .take(&RustIdent::type_name(std::slice::from_ref(&stem)));
            if free && super::module_type_taken_by(&stem).is_none() {
                return candidate;
            }
        }
    }

    /// The type a schema at an API position became.
    fn type_at(&self, id: SchemaId) -> TypeRef {
        let key = crate::shape::key_of(self.resolved, id);
        self.contracts
            .type_of(&key)
            .cloned()
            .unwrap_or(TypeRef::Value)
    }
}

fn docs_of(operation: &Operation) -> Docs {
    Docs {
        title: operation.summary.clone(),
        description: operation.description.clone(),
        deprecated: operation.deprecated.unwrap_or(false),
    }
}

impl Build<'_> {
    /// The server an operation goes to in place of the document's: its own, or else the one its
    /// path item declares, which `shared` settles once for every operation inheriting it.
    fn operation_server(
        &self,
        operation: &Operation,
        item: &PathItem,
        at: &JsonPointer,
        shared: &OnceCell<Option<super::ServerOverride>>,
        ctx: &mut Ctx,
    ) -> Option<super::ServerOverride> {
        if let Some(servers) = &operation.servers {
            return self.server(Some(servers), at, ctx);
        }
        shared
            .get_or_init(|| {
                let mut item_at = at.clone();
                item_at.pop();
                self.server(item.servers.as_deref(), &item_at, ctx)
            })
            .clone()
    }

    /// The server an operation or a path item declares in place of the document's, settled
    /// against the document's own: the client sends the operation there only while it is pointed
    /// at the document's default server, which the override replaces.
    ///
    /// A server the client cannot use is reported where it is written, at `at`, and left to the
    /// client's base URL: one that is relative, templated or of another scheme, for the reason
    /// [`super::ApiModel::default_server_url`] declines them, and any server at all when the
    /// document has no default for it to replace.
    fn server(
        &self,
        servers: Option<&[Server]>,
        at: &JsonPointer,
        ctx: &mut Ctx,
    ) -> Option<super::ServerOverride> {
        let url = servers?.first()?.url.clone()?;
        // An empty URL is the document's own server, which the client already sends to.
        if url.is_empty() {
            return None;
        }
        let unusable = if !super::is_absolute(&url) {
            "is not an absolute `http` or `https` URL without variables"
        } else if let Some(default) = self
            .servers
            .first()
            .map(|server| server.url.as_str())
            .filter(|default| super::is_absolute(default))
        {
            return Some(super::ServerOverride {
                url: url.trim_end_matches('/').to_owned(),
                // Trimmed as the client trims the base URL it compares against.
                replaces: default.trim_end_matches('/').to_owned(),
            });
        } else {
            "has no default to replace, because the document's own server is not an absolute \
             `http` or `https` URL without variables"
        };
        ctx.report(Diagnostic::new(
            BreakageClass::UnsupportedConstruct,
            Action::Degrade,
            at.child("servers"),
            format!(
                "the server `{url}` declared here {unusable}; requests go to the client's base \
                 URL instead"
            ),
        ));
        None
    }
}

#[cfg(test)]
mod tests {
    use color_eyre::eyre::{self, OptionExt as _};
    use serde_json::json;

    use crate::api::tests::{model_of, with_paths};

    #[test_util::test]
    fn two_ids_whose_stems_collide_keep_distinct_type_names() {
        // `x1` and `x_1` are distinct method names, but both camel to `X1` — the stem every
        // generated `…Params` / `…Response` type is built from. The second operation's method
        // takes a suffix so the stems stay apart.
        let (model, _) = model_of(with_paths(json!({
            "/a": {"get": {"operationId": "x1", "responses": {"204": {"description": "done"}}}},
            "/b": {"get": {"operationId": "x_1", "responses": {"204": {"description": "done"}}}},
        })))?;
        let names: Vec<&str> = model
            .operations()
            .iter()
            .map(|operation| operation.rust_name.as_str())
            .collect();
        let stems: Vec<String> = model
            .operations()
            .iter()
            .map(|operation| operation.rust_name.type_stem())
            .collect();
        assert_eq!(names.len(), 2, "{names:?}");
        assert_ne!(stems[0], stems[1], "{names:?}");
    }

    #[test_util::test]
    fn an_operation_with_no_operation_id_is_named_after_its_method_and_path() {
        let (model, diagnostics) = model_of(with_paths(json!({
            "/pets/{petId}": {
                "get": {
                    "parameters": [{"name": "petId", "in": "path", "required": true, "schema": {"type": "string"}}],
                    "responses": {"200": {"description": "ok"}},
                },
            },
        })))?;
        assert_eq!(model.operations()[0].rust_name.as_str(), "get_pets_pet_id");
        assert!(
            diagnostics
                .iter()
                .any(|found| found.class() == crate::BreakageClass::CollidingOperationId)
        );
    }

    #[test_util::test]
    fn two_operations_that_want_one_name_are_told_apart_and_reported() {
        let (model, diagnostics) = model_of(with_paths(json!({
            "/a": {"get": {"operationId": "list-pets", "responses": {"200": {"description": "ok"}}}},
            "/b": {"get": {"operationId": "list_pets", "responses": {"200": {"description": "ok"}}}},
        })))?;
        let names: Vec<&str> = model
            .operations()
            .iter()
            .map(|operation| operation.rust_name.as_str())
            .collect();
        assert_eq!(names, ["list_pets", "list_pets2"]);
        assert_eq!(
            diagnostics
                .iter()
                .filter(|found| found.class() == crate::BreakageClass::CollidingOperationId)
                .count(),
            1
        );
    }

    #[test_util::test]
    fn an_operation_whose_types_would_take_a_module_type_takes_a_suffix() {
        // `decode` has a single arm, so it generates no `DecodeError`; it is renamed anyway, so an
        // operation's name does not depend on how many arms it declares.
        let done = json!({"204": {"description": "done"}});
        let (model, diagnostics) = model_of(with_paths(json!({
            "/a": {"get": {"operationId": "decode", "responses": done}},
            "/b": {"get": {"operationId": "header_decode", "responses": done}},
            "/c": {"get": {"operationId": "bodyRead", "responses": done}},
            "/d": {"get": {"operationId": "rejection", "responses": done}},
            "/e": {"get": {"operationId": "decode2", "responses": done}},
        })))?;
        let names: Vec<&str> = model
            .operations()
            .iter()
            .map(|operation| operation.rust_name.as_str())
            .collect();
        assert_eq!(
            names,
            [
                "decode2",
                "header_decode2",
                "body_read2",
                "rejection2",
                "decode22"
            ]
        );
        let reported: Vec<&str> = diagnostics
            .iter()
            .filter(|found| found.class() == crate::BreakageClass::CollidingOperationId)
            .map(crate::Diagnostic::detail)
            .collect();
        assert_eq!(reported.len(), 5, "{reported:#?}");
        for module_type in [
            "DecodeError",
            "HeaderDecodeError",
            "BodyReadError",
            "RejectionResponse",
        ] {
            assert!(
                reported
                    .iter()
                    .any(|detail| detail.contains(&format!("a second `{module_type}`"))),
                "{reported:#?}"
            );
        }
        assert!(
            reported
                .iter()
                .any(|detail| detail.contains("another operation is already called `decode2`")),
            "{reported:#?}"
        );
    }

    /// `clone` keeps its name, because the server calls each operation through its trait.
    #[test_util::test]
    fn an_operation_gives_way_to_the_client_s_own_method() {
        let done = json!({"204": {"description": "done"}});
        let (model, diagnostics) = model_of(with_paths(json!({
            "/a": {"get": {"operationId": "new", "responses": done}},
            "/b": {"get": {"operationId": "onRejection", "responses": done}},
            "/c": {"get": {"operationId": "clone", "responses": done}},
        })))?;
        let names: Vec<&str> = model
            .operations()
            .iter()
            .map(|operation| operation.rust_name.as_str())
            .collect();
        assert_eq!(names, ["new2", "on_rejection2", "clone"]);
        let reported: Vec<&str> = diagnostics
            .iter()
            .filter(|found| found.class() == crate::BreakageClass::CollidingOperationId)
            .map(crate::Diagnostic::detail)
            .collect();
        assert_eq!(reported.len(), 2, "{reported:#?}");
        assert!(
            reported
                .iter()
                .all(|detail| detail.contains("would define that method a second time")),
            "{reported:#?}"
        );
    }

    #[test_util::test]
    fn a_stem_a_module_type_refuses_still_keeps_its_folded_spelling_taken() {
        // `d_e_c_o_d_e`'s stem `DECODE` folds to the key `decode`'s refused stem `Decode` claimed,
        // so it keeps the `d_e_c_o_d_e3` it had before module types were reserved.
        let done = json!({"204": {"description": "done"}});
        let (model, _) = model_of(with_paths(json!({
            "/a": {"get": {"operationId": "decode", "responses": done}},
            "/b": {"get": {"operationId": "decode2", "responses": done}},
            "/c": {"get": {"operationId": "d_e_c_o_d_e", "responses": done}},
        })))?;
        let names: Vec<&str> = model
            .operations()
            .iter()
            .map(|operation| operation.rust_name.as_str())
            .collect();
        assert_eq!(names, ["decode2", "decode22", "d_e_c_o_d_e3"]);
    }

    #[test_util::test]
    fn a_path_variable_nothing_declares_takes_its_operation_with_it() {
        let (model, diagnostics) = model_of(with_paths(json!({
            "/pets/{petId}": {"get": {"operationId": "getPet", "responses": {"200": {"description": "ok"}}}},
        })))?;
        assert_eq!(model.operations(), []);
        let found = diagnostics
            .iter()
            .find(|found| found.class() == crate::BreakageClass::UnregistrableRoute)
            .ok_or_eyre("test fixture should contain this value")?;
        assert!(found.detail().contains("petId"), "{found}");
    }
}

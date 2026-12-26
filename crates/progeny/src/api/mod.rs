//! The API model: the catalogue of operations, and the only thing the client and server renderers
//! read.
//!
//! The third representation. It refers to types by [`TypeRef`] rather than restating them, so the
//! calling side, the serving side and the shared type layer cannot disagree about what a body is —
//! there is one answer and all three read it.
//!
//! Like the type contracts, this is **finalized before rendering**: a renderer receives
//! `&ApiModel` and has nowhere to put a decision. Every choice that affects the request on the
//! wire — which media type a body uses, how a parameter serializes, which status arms exist and
//! which one an undeclared status falls into — is made here and stored as data.
//!
//! What this layer adds that no earlier one has is **position**. A schema in the type layer is a
//! shape and nothing else; here it is a request body, or a `404` response, or a query parameter,
//! and several facts that were unanswerable before become ordinary: whether an
//! optional-and-nullable collapse is on the way in or on the way out, whether a type is on the
//! wire at all, and whether an example contradicts the schema it illustrates.

mod examples;
mod operation;
mod pagination;
// The payload gate is the only caller, and it is feature-gated. The module stays compiled in every
// test build so its own tests keep running.
#[cfg(any(feature = "harness", test))]
mod payload;
mod presence;
pub(crate) mod reading;
mod registrable;
mod route;
mod security;
mod style;

#[cfg(feature = "harness")]
pub(crate) use payload::{Skipped, collect as payloads};

use crate::config::Config;
use crate::contract::{Contracts, RustIdent, TypeRef};
use crate::diag::{Ctx, JsonPointer};
use crate::resolve::ResolvedDocument;
use crate::shape::{Docs, Shapes};

pub(crate) use pagination::{Held, PaginationContract};
pub(crate) use reading::{MemberReading, Reading};
pub(crate) use registrable::RegistrableRoute;
pub(crate) use route::{PathTemplate, Piece};
pub(crate) use security::{CredentialScheme, Place};
pub(crate) use style::{Location, Style, StyleContract};

/// Every operation a document declares, and the servers it declares them against.
#[derive(Debug, Default)]
pub(crate) struct ApiModel {
    operations: Vec<OperationContract>,
    servers: Vec<ServerEntry>,
    schemes: Vec<CredentialScheme>,
}

impl ApiModel {
    pub(crate) fn operations(&self) -> &[OperationContract] {
        &self.operations
    }

    /// The security schemes the client sends a credential for, numbered by position: the numbers
    /// [`OperationContract::security`] names them by.
    ///
    /// Empty when no operation requires one of them.
    pub(crate) fn schemes(&self) -> &[CredentialScheme] {
        &self.schemes
    }

    /// The server URL a generated `Default` can point at, when the document declares one.
    ///
    /// The first declared server, and only when its URL is usable exactly as written. Two shapes
    /// are declined, and the constructor still takes either: a *templated* URL has variables
    /// progeny does not substitute, and a *relative* one — `/api/v3`, which OpenAPI allows and
    /// means "relative to wherever this description is served" — is not a URL at all once the
    /// description is a file on disk, and only the caller knows what it was relative to.
    ///
    /// Decided here rather than in the renderer, because which URLs are usable is a fact about
    /// the document; the renderer's job is only to spell the `impl Default` when there is one.
    pub(crate) fn default_server_url(&self) -> Option<&str> {
        let url = self.servers.first()?.url.as_str();
        is_absolute(url).then_some(url)
    }
}

/// Whether a server URL is one the client can be pointed at as it is written: an absolute `http`
/// or `https` URL without variables.
pub(crate) fn is_absolute(url: &str) -> bool {
    !url.contains('{') && (url.starts_with("https://") || url.starts_with("http://"))
}

/// A server an operation declares in place of the document's own.
///
/// It replaces the document's server, not the caller's: the client sends the operation to `url`
/// only while its base URL is still `replaces`, so a client pointed at a mock server or a proxy
/// keeps every request there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ServerOverride {
    /// Absolute and without variables, as [`ApiModel::default_server_url`] requires.
    pub(crate) url: String,
    /// The document's default server, which the generated `Default` points the client at.
    pub(crate) replaces: String,
}

/// A base URL the document offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ServerEntry {
    pub(crate) url: String,
    pub(crate) description: Option<String>,
}

/// One callable operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OperationContract {
    pub(crate) rust_name: RustIdent,
    pub(crate) method: Method,
    pub(crate) path: PathTemplate,
    pub(crate) params: Vec<ParamContract>,
    pub(crate) body: Option<BodyContract>,
    pub(crate) responses: ResponseContract,
    pub(crate) docs: Docs,
    /// The route a router accepted for this operation, when it accepted one.
    ///
    /// `None` is a collision, and it costs the operation its place in the generated *server* and
    /// nothing else: a colliding route is still perfectly callable, and only a router has to tell
    /// two of them apart. Carried as a type only the classifier constructs, so an unregistrable
    /// route cannot reach the server renderer at all.
    pub(crate) registrable: Option<RegistrableRoute>,
    /// Whether this method sends one of the further media types its request body position
    /// declares, rather than the primary.
    ///
    /// A variant is a client method only: it shares its route and method with the primary, and a
    /// router that registered both would be registering one route twice. The generated server
    /// accepts the primary's media type, which the `multi-media-type` diagnostic states.
    pub(crate) body_variant: bool,
    /// How this operation paginates, when the configuration declared it and the document supported
    /// the declaration. Never detected — see [`pagination`].
    pub(crate) pagination: Option<PaginationContract>,
    /// Where the operation was written, for diagnostics that point at it.
    pub(crate) origin: JsonPointer,
    /// The alternatives the request's credentials are chosen from, each a list of
    /// [`ApiModel::schemes`] numbers; empty when the operation requires no scheme the client
    /// sends.
    pub(crate) security: Vec<Vec<usize>>,
    /// The server the operation or its path item declares in place of the document's.
    pub(crate) server: Option<ServerOverride>,
}

impl OperationContract {
    /// The parameters at one location.
    ///
    /// Ordered by wire name rather than by where the document wrote them: an operation's parameters
    /// come from two places — the path item and the operation — and merging them by `(name, in)` is
    /// what implements the specification's override rule, which leaves no single declaration order
    /// to preserve. Deterministic is what the output invariant actually needs.
    pub(crate) fn params_at(&self, location: Location) -> impl Iterator<Item = &ParamContract> {
        self.params
            .iter()
            .filter(move |param| param.style.location() == location)
    }
}

// The method enum lives beside `PathItem`, whose fields it mirrors, so the document walk can
// yield it with no fallback arm; the API model is where every consumer reads it from.
pub(crate) use crate::doc::Method;

/// One parameter, with the serialization already decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ParamContract {
    pub(crate) rust_name: RustIdent,
    /// The exact bytes the parameter has on the wire.
    pub(crate) wire_name: String,
    /// The validated (location, style, explode, shape) combination.
    pub(crate) style: StyleContract,
    pub(crate) required: bool,
    pub(crate) ty: TypeRef,
    pub(crate) docs: Docs,
    /// Whether the value is a credential, which the client sends as a sensitive header so it
    /// stays out of `Debug` output and logs.
    ///
    /// Only ever true for a header parameter.
    pub(crate) credential: bool,
    /// How the generated server reads the parameter's text back into its type.
    pub(crate) reading: Reading,
}

/// The one body a request carries, and how.
///
/// One media type per operation, chosen by the preference table in [`operation`]: generating one
/// faithful body beats generating several half-faithful ones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BodyContract {
    Json {
        ty: TypeRef,
        required: bool,
        /// The declared media type, exactly as the document spells it. `application/json` for
        /// most positions — but a `+json` structured-syntax type (`application/vnd.api+json`,
        /// a versioned vendor type) is the position's actual wire contract, and the client
        /// sends the declared spelling rather than the family default.
        content_type: String,
        /// The wildcard the document declared in place of a content type, such as `*/*`, which
        /// the generated server accepts where it would otherwise require `content_type`.
        accepts: Option<String>,
    },
    /// `application/x-www-form-urlencoded`: the same typed value as a JSON body, encoded with the
    /// form style row instead of as JSON. 109 bodies across 11 corpus documents, 103 of them an
    /// object with declared properties.
    Form {
        ty: TypeRef,
        /// What the body's `encoding` said about individual members, when it said anything. Empty
        /// for all but one corpus body.
        specs: Vec<FormSpec>,
        /// How the generated server reads the members' text back into the body's type.
        reading: Reading,
        required: bool,
    },
    /// `multipart/form-data`: one part per member of the typed value. 278 bodies across 27 corpus
    /// documents, which makes it the largest non-JSON body by a wide margin.
    Multipart {
        ty: TypeRef,
        /// What the document was specific about, member by member. Not the list of members: an
        /// `additionalProperties` member is real and absent from it, so the runtime walks the value
        /// and consults this rather than the other way round.
        parts: Vec<PartSpec>,
        /// How the generated server reads the parts back into the body's type.
        reading: Reading,
        required: bool,
    },
    /// A body that is text on the wire: `text/plain` and its relatives. 14 bodies across 5
    /// documents, all of them declaring `text/plain` and nothing else.
    Text {
        content_type: String,
        required: bool,
    },
    /// Anything progeny does not yet give a typed form: sent as bytes under the media type the
    /// document declared, which is faithful about the request and silent about its shape.
    Bytes {
        content_type: String,
        required: bool,
        /// The wildcard the document declared in place of a content type, such as `image/*`,
        /// which the generated server accepts where it would otherwise require `content_type`.
        accepts: Option<String>,
    },
}

impl BodyContract {
    pub(crate) fn required(&self) -> bool {
        match self {
            Self::Json { required, .. }
            | Self::Form { required, .. }
            | Self::Multipart { required, .. }
            | Self::Text { required, .. }
            | Self::Bytes { required, .. } => *required,
        }
    }

    /// The type the builder's `body` field holds, when the body has one.
    pub(crate) fn ty(&self) -> Option<&TypeRef> {
        match self {
            Self::Json { ty, .. } | Self::Form { ty, .. } | Self::Multipart { ty, .. } => Some(ty),
            Self::Text { .. } | Self::Bytes { .. } => None,
        }
    }
}

/// How one member of a multipart body becomes a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PartKind {
    /// Written as its text.
    Text,
    /// Written as its bytes, with a `filename`: what the document marked binary.
    File,
    /// Written as JSON, which is what every corpus body that names a `contentType` for a structured
    /// member names.
    Json,
}

/// What the document said about one member of a multipart body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PartSpec {
    pub(crate) wire_name: String,
    pub(crate) kind: PartKind,
    /// Whether the member is an array, and therefore becomes one part per element.
    ///
    /// Carried beside the kind rather than folded into it: the kind describes what one part holds
    /// and this describes how many there are, and a member typed `Value` that happens to hold an
    /// array at run time is one JSON part rather than several.
    pub(crate) repeated: bool,
    /// Whether a text part's text is the member's value as it is, because the member is a string
    /// on the wire.
    ///
    /// The server then keeps the text rather than reading the JSON it might spell, which a union of
    /// strings needs: `123` is one of its strings, and read as JSON it is a number no branch
    /// accepts.
    pub(crate) keeps_text: bool,
    /// The per-part content type the body's `encoding` declared, if it declared one.
    pub(crate) content_type: Option<String>,
}

/// What the document's `encoding` said about one member of a form body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FormSpec {
    pub(crate) wire_name: String,
    pub(crate) style: Style,
    pub(crate) explode: bool,
    /// Whether the member's schema says it is an array — the same fact a query parameter carries
    /// in its [`StyleContract`], for the same reason: a single-occurrence exploded array on the
    /// wire is byte-identical to a scalar, and only the schema can tell the reader which it was.
    ///
    /// `None` where it can also be a scalar, or when the schema does not declare the member at all
    /// — an `encoding` row can name a member captured only through `additionalProperties` — and the
    /// reader goes by what arrives rather than trusting a guess.
    pub(crate) array: Option<bool>,
    /// Whether the member's schema says it is an object, which a flat spelling alternates the
    /// members of; `None` where the schema does not declare the member.
    pub(crate) object: Option<bool>,
}

/// What each declared status yields.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ResponseContract {
    /// Exact codes and ranges, in the order overlap resolution puts them: exact before range.
    pub(crate) arms: Vec<ResponseArm>,
    /// The `default` arm, which catches what no other arm claims.
    pub(crate) default: Option<ResponseArm>,
    /// The media ranges the arms decode, deduplicated in arm order, and then any other: the
    /// request's `Accept`.
    ///
    /// Which of a response's media types arrives is the server's choice, and this is how it hears
    /// which ones the client reads.
    pub(crate) accept: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResponseArm {
    pub(crate) status: StatusPattern,
    pub(crate) body: ResponseBody,
    /// The declared headers that have a typed field, ordered by wire name.
    ///
    /// Empty when the response declares none, and when every one it declares was left to the
    /// raw headers with a diagnostic.
    pub(crate) headers: Vec<ResponseHeader>,
    /// The names of the types the arm's typed headers are generated as: `Some` exactly when
    /// [`Self::headers`] is not empty.
    pub(crate) header_types: Option<HeaderTypes>,
    pub(crate) docs: Docs,
    /// The variant name this arm contributes to the response enum.
    pub(crate) rust_name: RustIdent,
    /// The response's position in the document, which is what a degradation at the body's root
    /// — a skipped element of a top-level list, an unrecognized top-level union — is reported
    /// under.
    pub(crate) origin: JsonPointer,
}

/// The two types an arm that types a header is generated with, named once every operation is.
///
/// Allocated rather than spelled by the renderers, because `{Operation}{Arm}` is not unique by
/// construction: `foo`'s `400` is `FooBadRequest`, which is also `fooBad`'s request builder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HeaderTypes {
    /// What the client decodes the arm to, its body beside its typed headers:
    /// `{Operation}{Arm}`, numbered when another type has that name.
    pub(crate) payload: RustIdent,
    /// The struct holding the typed headers, in the server and the client alike: the payload's
    /// name followed by [`type_suffix::HEADERS`].
    pub(crate) group: RustIdent,
}

/// The tails the renderers append to an operation's type stem, one per type they may generate for
/// the operation, which the arms' [`HeaderTypes`] never take.
pub(crate) mod type_suffix {
    /// The client's params struct, `FooParams`.
    pub(crate) const PARAMS: &str = "Params";
    /// The client's request builder, `FooRequest`.
    pub(crate) const REQUEST: &str = "Request";
    /// The client's enum of several successes, `FooSuccess`.
    pub(crate) const SUCCESS: &str = "Success";
    /// The client's enum of several failures, `FooError`.
    pub(crate) const ERROR: &str = "Error";
    /// The server's response enum, `FooResponse`.
    pub(crate) const RESPONSE: &str = "Response";
    /// The server's path parameter group, `FooPath`.
    pub(crate) const PATH: &str = "Path";
    /// The server's query parameter group, `FooQuery`.
    pub(crate) const QUERY: &str = "Query";
    /// The server's header parameter group, `FooHeader`.
    pub(crate) const HEADER: &str = "Header";
    /// The server's cookie parameter group, `FooCookie`.
    pub(crate) const COOKIE: &str = "Cookie";

    /// Every tail above.
    pub(crate) const ALL: [&str; 9] = [
        PARAMS, REQUEST, SUCCESS, ERROR, RESPONSE, PATH, QUERY, HEADER, COOKIE,
    ];

    /// The tail of an arm's header group, after its payload's name: `FooCreatedHeaders`.
    pub(crate) const HEADERS: &str = "Headers";
}

/// The types the generated `client` and `server` modules hold beside the operations' own: their
/// fixed items and the support types they re-export.
///
/// An operation's types share those modules, so none of them may take one of these names:
/// `decode`'s enum of failures would be `DecodeError`, the client's re-exported decoding error.
pub(crate) const MODULE_TYPES: [&str; 15] = [
    // The client module.
    "BodyReadError",
    "BodyTooLarge",
    "Client",
    "DecodeError",
    "Degraded",
    "Degradations",
    "Error",
    "HeaderDecodeError",
    "HeaderProblem",
    "Observer",
    "ResponseValue",
    // The server module.
    "Api",
    "ErrorResponse",
    "Rejection",
    "RejectionResponse",
];

/// The methods the generated `Client` and `Api` have beside the operations' own.
///
/// An operation is a method of both, so none of them may take one of these names.
pub(crate) const MODULE_METHODS: [&str; 7] = [
    // The client.
    "base_url",
    "client",
    "new",
    "observe",
    "response_body_limit",
    "with_client",
    // The server.
    "on_rejection",
];

/// The module type that one of the operation types built from `stem` would take, if any.
pub(crate) fn module_type_taken_by(stem: &str) -> Option<&'static str> {
    type_suffix::ALL.into_iter().find_map(|suffix| {
        let name = RustIdent::stem_type(stem, suffix);
        MODULE_TYPES
            .into_iter()
            .find(|module_type| *module_type == name.as_str())
    })
}

/// One declared response header with a typed field.
///
/// Only a header whose declaration the `simple` style can write and read back unchanged gets
/// one: a scalar, a string enum, a list of either, or any value declared as one JSON document
/// that cannot be `null`.
/// Every other declared header, and every undeclared one, travels in the arm's raw headers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResponseHeader {
    /// The field name exactly as the description spells it, which is a valid HTTP field name and
    /// unique within the response however it is cased.
    pub(crate) wire_name: String,
    /// The field in the arm's header group; never `raw`, which the group's raw headers hold.
    pub(crate) rust_name: RustIdent,
    /// The read form of the declared type, without the `null` a header has no spelling for, or
    /// the text `simple` carries where the schema says nothing about the value.
    pub(crate) ty: TypeRef,
    pub(crate) required: bool,
    /// The `simple` style, with the shape the type gives it and whether the value is one JSON
    /// document.
    pub(crate) style: StyleContract,
    /// Whether the value's text, or each list element's, is read back as the JSON scalar it
    /// spells — a boolean or a number — rather than kept as the text itself, which is what a
    /// string, a formatted string, a string enum and a value its schema says nothing about are.
    ///
    /// Always `false` for a JSON document, whose text is parsed whole.
    pub(crate) spelled: bool,
    pub(crate) docs: Docs,
    /// Where the response declares the header, which is the position a reference to a
    /// `components.headers` entry is written at, not the entry.
    pub(crate) origin: JsonPointer,
}

/// What one response arm carries on the wire.
///
/// The kind owns the payload type where the wire has one, so a JSON decoder cannot accidentally be
/// paired with a raw body. Text and bytes have no schema-derived Rust type: their wire kind decides
/// the representation directly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ResponseBody {
    Json {
        ty: TypeRef,
        /// The exact declared spelling — `application/problem+json`, a vendor type — which is
        /// what the generated server writes; `application/json` is only the common case.
        content_type: String,
    },
    Text {
        content_type: String,
    },
    Bytes {
        content_type: String,
    },
    Empty,
}

impl ResponseBody {
    /// The schema-derived type reached by this response, when the response is JSON.
    pub(crate) fn json_type(&self) -> Option<&TypeRef> {
        match self {
            Self::Json { ty, .. } => Some(ty),
            Self::Text { .. } | Self::Bytes { .. } | Self::Empty => None,
        }
    }
}

/// Which statuses an arm claims.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum StatusPattern {
    Exact(u16),
    /// An OpenAPI range key: `2XX` is `Range(2)`.
    Range(u8),
}

impl StatusPattern {
    /// Whether this pattern claims a successful status.
    pub(crate) fn is_success(self) -> bool {
        match self {
            Self::Exact(code) => (200..300).contains(&code),
            Self::Range(hundreds) => hundreds == 2,
        }
    }

    /// Whether HTTP sends every response of this pattern without a body ([RFC 9110]).
    ///
    /// [RFC 9110]: https://www.rfc-editor.org/rfc/rfc9110#section-6.4.1
    fn is_bodiless(self) -> bool {
        match self {
            Self::Exact(code) => matches!(code, 100..200 | 204 | 205 | 304),
            Self::Range(hundreds) => hundreds == 1,
        }
    }

    /// Exact before range, so overlap resolution is the order rather than a rule a reader has to
    /// remember. Within each, ascending.
    fn precedence(self) -> (u8, u16) {
        match self {
            Self::Exact(code) => (0, code),
            Self::Range(hundreds) => (1, u16::from(hundreds)),
        }
    }
}

/// Build the API model.
///
/// Runs whether or not a client or a server will be rendered: the diagnostics it produces are
/// findings about the document, and a caller that asked for types only is still entitled to know
/// that two operations collide or that an example contradicts its schema.
pub(crate) fn build(
    resolved: &ResolvedDocument,
    shapes: &Shapes,
    contracts: &Contracts,
    config: &Config,
    ctx: &mut Ctx,
) -> Result<ApiModel, crate::diag::RejectError> {
    let mut model = operation::run(resolved, contracts, config, ctx)?;
    // After the operations exist and before anything renders: a declaration that the document
    // cannot support has to stop generation rather than produce a method that cannot work.
    pagination::attach(&mut model.operations, contracts, config)?;
    presence::report(resolved, contracts, &model, ctx);
    examples::report(resolved, shapes, ctx);
    Ok(model)
}

pub(crate) fn servers(resolved: &ResolvedDocument) -> Vec<ServerEntry> {
    resolved
        .document()
        .servers
        .iter()
        .flatten()
        .filter_map(|server| {
            Some(ServerEntry {
                url: server.url.clone()?,
                description: server.description.clone(),
            })
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use color_eyre::eyre::{self, OptionExt as _};
    use serde_json::{Value, json};

    use super::{ApiModel, MemberReading, Reading, build};
    use crate::config::Config;
    use crate::diag::{Ctx, Diagnostic};
    use crate::doc::parse as doc_parse;
    use crate::{contract, normalize, resolve, shape};

    /// Build the API model for a document, keeping what was said about it.
    pub(crate) fn model_of(document: Value) -> eyre::Result<(ApiModel, Vec<Diagnostic>)> {
        model_with(document, &Config::default())
    }

    /// The same, under a caller-supplied configuration.
    pub(crate) fn model_with(
        document: Value,
        config: &Config,
    ) -> eyre::Result<(ApiModel, Vec<Diagnostic>)> {
        let (model, _, diagnostics) = model_and_contracts(document, config)?;
        Ok((model, diagnostics))
    }

    /// The same, with the contracts the model's types are among.
    pub(crate) fn model_and_contracts(
        document: Value,
        config: &Config,
    ) -> eyre::Result<(ApiModel, contract::Contracts, Vec<Diagnostic>)> {
        let mut ctx = Ctx::new();
        let normalized = normalize::normalize(document, &mut ctx)?;
        let parsed = doc_parse::document(normalized, &mut ctx);
        let resolved = resolve::resolve(parsed, &mut ctx);
        let shapes = shape::classify(&resolved, crate::config::IntegerWidth::Wide, &mut ctx);
        let contracts = contract::build(&resolved, &shapes, config, &mut ctx)?;
        let model = build(&resolved, &shapes, &contracts, config, &mut ctx)?;
        Ok((model, contracts, ctx.into_diagnostics()))
    }

    pub(crate) fn with_paths(paths: Value) -> Value {
        let mut root = serde_json::Map::new();
        root.insert("openapi".to_owned(), Value::String("3.1.0".to_owned()));
        root.insert("paths".to_owned(), paths);
        Value::Object(root)
    }

    /// `nullable` moves an `anyOf` and an `allOf` into a branch of an `anyOf` of its own, and a
    /// reference to a position in one still finds what the document wrote there.
    #[test_util::test]
    fn a_reference_into_a_nullable_composition_finds_what_was_written() {
        let mut document = with_paths(json!({}));
        document["openapi"] = json!("3.0.3");
        document["components"] = json!({"schemas": {
            "Branch": {"$ref": "#/components/schemas/T/anyOf/0/anyOf/1"},
            "Later": {"$ref": "#/components/schemas/T/anyOf/1"},
            "Member": {"$ref": "#/components/schemas/T/allOf/0/properties/a"},
            "T": {
                "nullable": true,
                "allOf": [{"type": "object", "properties": {"a": {"type": "boolean"}}}],
                "anyOf": [{"anyOf": [{"type": "integer"}, {"type": "number"}]}, {"type": "string"}],
            },
        }});
        let (_, contracts, _) = model_and_contracts(document, &Config::default())?;
        for (name, expected) in [
            ("Branch", contract::TypeRef::F64),
            ("Later", contract::TypeRef::String),
            ("Member", contract::TypeRef::Bool),
        ] {
            let mut types = contracts.types().iter();
            let alias = types
                .find(|contract| contract.rust_name().as_str() == name)
                .ok_or_eyre("the component has a type")?;
            assert_eq!(
                alias.kind(),
                &contract::ContractKind::Alias { target: expected }
            );
        }
    }

    #[test_util::test]
    fn an_operation_is_named_after_its_operation_id() {
        let (model, diagnostics) = model_of(with_paths(json!({
            "/pets": {"get": {"operationId": "listPets", "responses": {"200": {"description": "ok"}}}},
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(model.operations().len(), 1);
        assert_eq!(model.operations()[0].rust_name.as_str(), "list_pets");
        assert_eq!(model.operations()[0].method, super::Method::Get);
    }

    /// An object parameter's plan reads each member by its type, so the server keeps a string
    /// member's text and re-reads the others.
    #[test_util::test]
    fn an_object_parameter_plans_each_member_by_its_type() {
        let mut document = with_paths(json!({"/items": {"get": {
            "operationId": "list",
            "parameters": [{
                "name": "page", "in": "query", "style": "form", "explode": false,
                "schema": {"$ref": "#/components/schemas/Page"},
            }],
            "responses": {"200": {"description": "ok"}},
        }}}));
        document["components"] = json!({"schemas": {"Page": {
            "type": "object",
            "properties": {"number": {"type": "integer"}, "cursor": {"type": "string"}},
        }}});
        let (model, _) = model_of(document)?;
        let param = model.operations()[0]
            .params
            .first()
            .ok_or_eyre("the parameter")?;
        assert_eq!(
            param.reading,
            Reading::Object {
                members: vec![
                    MemberReading {
                        wire_name: "cursor".to_owned(),
                        reading: Reading::Keep,
                    },
                    MemberReading {
                        wire_name: "number".to_owned(),
                        reading: Reading::Spelled,
                    },
                ],
                others: Box::new(Reading::Spelled),
            }
        );
    }

    /// An operation, or else its path item, may name a server of its own, and the operation goes
    /// there; one with variables, or one with no default server to replace, is reported where it
    /// is written and left to the client's base URL.
    #[test_util::test]
    fn an_operation_goes_to_the_server_it_declares() {
        let ok = json!({"200": {"description": "ok"}});
        let mut document = with_paths(json!({
            "/assets": {
                "servers": [{"url": "https://uploads.example.test/"}],
                "post": {"operationId": "upload", "responses": ok},
                // Two media types make two client methods of one declaration.
                "put": {
                    "operationId": "replace",
                    "requestBody": {"content": {
                        "application/json": {"schema": {"type": "string"}},
                        "text/plain": {"schema": {"type": "string"}},
                    }},
                    "responses": ok,
                },
                "get": {
                    "operationId": "list",
                    "servers": [{"url": "https://cdn.example.test"}],
                    "responses": ok,
                },
            },
            "/regional": {"get": {
                "operationId": "regional",
                "servers": [{"url": "https://{region}.example.test"}],
                "responses": ok,
            }},
            "/plain": {"get": {"operationId": "plain", "responses": ok}},
            // Skipped, because no parameter binds `{id}`: a server nothing sends a request to
            // loses nothing, whether the path item or the operation declares it.
            "/ghost/{id}": {
                "servers": [{"url": "https://ghost.example.test"}],
                "get": {"operationId": "ghost", "responses": ok},
                "put": {
                    "operationId": "haunt",
                    "servers": [{"url": "https://haunt.example.test"}],
                    "responses": ok,
                },
            },
        }));
        let (without_root, dropped) = model_of(document.clone())?;
        document["servers"] = json!([{"url": "https://api.example.test/"}]);
        let (model, diagnostics) = model_of(document)?;
        let server = |model: &ApiModel, name: &str| {
            model
                .operations()
                .iter()
                .find(|operation| operation.rust_name.as_str() == name)
                .map(|operation| {
                    operation
                        .server
                        .as_ref()
                        .map(|server| (server.url.clone(), server.replaces.clone()))
                })
        };
        let over = |url: &str| {
            Some(Some((
                url.to_owned(),
                "https://api.example.test".to_owned(),
            )))
        };
        assert_eq!(
            server(&model, "upload"),
            over("https://uploads.example.test")
        );
        assert_eq!(server(&model, "list"), over("https://cdn.example.test"));
        assert_eq!(server(&model, "regional"), Some(None));
        assert_eq!(server(&model, "plain"), Some(None));
        // With no server of the document's own, there is nothing for an override to replace.
        // Each unused declaration is reported once, where it is written: the path item's, which
        // three methods share, and the operation's own.
        assert_eq!(server(&without_root, "upload"), Some(None));
        let unused: Vec<(String, u32)> = dropped
            .iter()
            .filter(|diagnostic| diagnostic.detail().contains("has no default to replace"))
            .map(|diagnostic| {
                (
                    diagnostic.location().to_string(),
                    diagnostic.occurrences().get(),
                )
            })
            .collect();
        assert_eq!(
            unused,
            [
                ("/paths/~1assets/get/servers".to_owned(), 1),
                ("/paths/~1assets/servers".to_owned(), 1),
            ]
        );
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.detail().contains("{region}")),
            "{diagnostics:?}"
        );
    }

    #[test_util::test]
    fn servers_are_carried_for_the_client_to_default_to() {
        let mut document = with_paths(json!({
            "/pets": {"get": {"operationId": "listPets", "responses": {"200": {"description": "ok"}}}},
        }));
        document
            .as_object_mut()
            .ok_or_eyre("test fixture should contain this value")?
            .insert(
                "servers".to_owned(),
                json!([{"url": "https://example.invalid/v1", "description": "production"}]),
            );
        let (model, _) = model_of(document)?;
        assert_eq!(model.servers.len(), 1);
        assert_eq!(model.servers[0].url, "https://example.invalid/v1");
        assert_eq!(
            model.default_server_url(),
            Some("https://example.invalid/v1")
        );
    }
}

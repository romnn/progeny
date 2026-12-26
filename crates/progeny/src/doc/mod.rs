//! The lossless document model: a typed OpenAPI 3.1 tree.
//!
//! Two rules shape every node here.
//!
//! **Every node carries its uninterpreted members.** `x-*` extensions, members from a version
//! that does not exist yet, and members whose value had the wrong shape all live in
//! `extensions`, verbatim. That is what makes the model a superset rather than a filter, and it
//! is why a document can round-trip through it unchanged.
//!
//! **Optional means optional, including where OpenAPI says required.** `Response::description`
//! is required by the specification and missing from real documents; typing it as `Option`
//! means a document that omits it is read, diagnosed by the layer that needs it, and written
//! back as it was — rather than rejected at the edge, which would be the harshest possible
//! response to the most common defect.

pub(crate) mod node;
pub(crate) mod parse;
// Serializing the model back to a value is what makes the round-trip property checkable, and
// today the corpus harness is its only caller.
#[cfg(any(feature = "harness", test))]
pub(crate) mod serialize;

use std::collections::BTreeMap;

use serde_json::Value;

use crate::schema::{ExternalDocs, SchemaId, SchemaStore};

/// Which way a type travels between the caller and its peer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// The caller builds and sends it, as it would a request.
    Sent,
    /// The caller receives and reads it, as it would a response.
    Received,
    /// Both.
    Both,
}

impl Direction {
    pub(crate) fn sent(self) -> bool {
        matches!(self, Self::Sent | Self::Both)
    }

    pub(crate) fn received(self) -> bool {
        matches!(self, Self::Received | Self::Both)
    }
}

/// A JSON Schema bundle's root, as the schema that defines it, read by [`crate::bundle`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Selected {
    pub(crate) id: SchemaId,
    pub(crate) name: String,
    pub(crate) direction: Direction,
}

/// A parsed document, together with the arena holding every schema it mentions.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ParsedDocument {
    pub(crate) document: Document,
    pub(crate) schemas: SchemaStore,
    /// Whether the document declared 3.0, carried for the one rewrite that cannot happen before
    /// resolution: a schema at a position nothing parsed, proven to be one by a `$ref`.
    pub(crate) dialect_30: bool,
    /// The types a JSON Schema bundle's caller exchanges, which are its wire in place of
    /// operations; empty for an OpenAPI document.
    pub(crate) roots: Vec<Selected>,
    /// For a JSON Schema bundle, whether it declares draft-07 or an earlier draft, for the
    /// schemas only a `$ref` proves are schemas; `None` for an OpenAPI document.
    pub(crate) bundle_dialect: Option<bool>,
    /// Each position normalization moved, so a `$ref` to it as written reaches what is there.
    pub(crate) moves: Vec<crate::normalize::Move>,
    /// For a JSON Schema bundle, each schema of a definition that repeats the one an earlier
    /// namespace gives its name, with the schema at the same place in that one.
    ///
    /// A reference to the repeat, by pointer, `$id` or anchor, reaches the earlier schema, so
    /// the two are one type.
    /// A schema read only once a reference reaches it, inside a keyword progeny does not read,
    /// keeps its own identity.
    pub(crate) repeats: BTreeMap<SchemaId, SchemaId>,
}

/// Either a reference to a component or the component itself.
///
/// A reference is a distinct shape rather than an optional field so that a later layer cannot
/// read a response's `description` out of a node that is really a pointer somewhere else.
/// Schemas are the deliberate exception: 2020-12 gives `$ref` siblings meaning, so a schema's
/// reference is one of its keywords.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum MaybeRef<T> {
    Reference(Reference),
    Item(T),
}

/// A Reference Object.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Reference {
    /// The `$ref` string, held as written.
    pub(crate) target: Option<String>,
    pub(crate) summary: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) extensions: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Document {
    pub(crate) openapi: Option<String>,
    pub(crate) info: Option<Info>,
    pub(crate) json_schema_dialect: Option<String>,
    pub(crate) servers: Option<Vec<Server>>,
    pub(crate) paths: Option<Paths>,
    pub(crate) webhooks: Option<BTreeMap<String, MaybeRef<PathItem>>>,
    pub(crate) components: Option<Components>,
    pub(crate) security: Option<Vec<SecurityRequirement>>,
    pub(crate) tags: Option<Vec<Tag>>,
    pub(crate) external_docs: Option<ExternalDocs>,
    pub(crate) extensions: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Info {
    pub(crate) title: Option<String>,
    pub(crate) summary: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) terms_of_service: Option<String>,
    pub(crate) contact: Option<Contact>,
    pub(crate) license: Option<License>,
    pub(crate) version: Option<String>,
    pub(crate) extensions: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Contact {
    pub(crate) name: Option<String>,
    pub(crate) url: Option<String>,
    pub(crate) email: Option<String>,
    pub(crate) extensions: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct License {
    pub(crate) name: Option<String>,
    pub(crate) identifier: Option<String>,
    pub(crate) url: Option<String>,
    pub(crate) extensions: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Server {
    pub(crate) url: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) variables: Option<BTreeMap<String, ServerVariable>>,
    pub(crate) extensions: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ServerVariable {
    pub(crate) enumeration: Option<Vec<String>>,
    pub(crate) default: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) extensions: BTreeMap<String, Value>,
}

/// The Paths Object: an open map whose keys are path templates.
///
/// Modelled as its own node rather than a bare map because the object itself may carry `x-*`
/// members, and because a member that is not a path template has to go somewhere that survives
/// serialization.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Paths {
    pub(crate) items: BTreeMap<String, MaybeRef<PathItem>>,
    pub(crate) extensions: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct PathItem {
    pub(crate) summary: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) get: Option<Operation>,
    pub(crate) put: Option<Operation>,
    pub(crate) post: Option<Operation>,
    pub(crate) delete: Option<Operation>,
    pub(crate) options: Option<Operation>,
    pub(crate) head: Option<Operation>,
    pub(crate) patch: Option<Operation>,
    pub(crate) trace: Option<Operation>,
    pub(crate) servers: Option<Vec<Server>>,
    pub(crate) parameters: Option<Vec<MaybeRef<Parameter>>>,
    pub(crate) extensions: BTreeMap<String, Value>,
}

impl PathItem {
    /// Every operation this path item declares, with the method member it was written under.
    ///
    /// The one walk over the method fields. Seven copies of this list used to exist across the
    /// crate, and the failure mode of a copy missing a method is the forbidden one: the
    /// operation's examples, payloads and statistics silently vanish from their gates. A method
    /// added to this struct without extending this list is caught by the mirror test beside the
    /// parser, which counts the members a maximal path item round-trips.
    pub(crate) fn operations(&self) -> impl Iterator<Item = (Method, &Operation)> {
        [
            (Method::Get, &self.get),
            (Method::Put, &self.put),
            (Method::Post, &self.post),
            (Method::Delete, &self.delete),
            (Method::Options, &self.options),
            (Method::Head, &self.head),
            (Method::Patch, &self.patch),
            (Method::Trace, &self.trace),
        ]
        .into_iter()
        .filter_map(|(method, operation)| Some((method, operation.as_ref()?)))
    }
}

/// An HTTP method, as a closed set: a renderer cannot be handed one that is not a method.
///
/// Defined beside [`PathItem`], whose fields are the eight members a document can write, so that
/// [`PathItem::operations`] can yield it directly — a string-to-method mapping anywhere else
/// would need a fallback arm, and every wrong answer for that arm is one of the forbidden ones:
/// a panic, or an operation silently skipped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Method {
    Get,
    Put,
    Post,
    Delete,
    Options,
    Head,
    Patch,
    Trace,
}

impl Method {
    /// The uppercase name the request line carries.
    pub(crate) fn wire(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Put => "PUT",
            Self::Post => "POST",
            Self::Delete => "DELETE",
            Self::Options => "OPTIONS",
            Self::Head => "HEAD",
            Self::Patch => "PATCH",
            Self::Trace => "TRACE",
        }
    }

    /// The lowercase name the document writes, and the one an operation is named after.
    pub(crate) fn slug(self) -> &'static str {
        match self {
            Self::Get => "get",
            Self::Put => "put",
            Self::Post => "post",
            Self::Delete => "delete",
            Self::Options => "options",
            Self::Head => "head",
            Self::Patch => "patch",
            Self::Trace => "trace",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Operation {
    pub(crate) tags: Option<Vec<String>>,
    pub(crate) summary: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) external_docs: Option<ExternalDocs>,
    pub(crate) id: Option<String>,
    pub(crate) parameters: Option<Vec<MaybeRef<Parameter>>>,
    pub(crate) request_body: Option<MaybeRef<RequestBody>>,
    pub(crate) responses: Option<Responses>,
    pub(crate) callbacks: Option<BTreeMap<String, MaybeRef<Callback>>>,
    pub(crate) deprecated: Option<bool>,
    pub(crate) security: Option<Vec<SecurityRequirement>>,
    pub(crate) servers: Option<Vec<Server>>,
    pub(crate) extensions: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Parameter {
    pub(crate) name: Option<String>,
    /// The `in` member, held as written. Which locations mean something is the API model's
    /// business; an unknown one has to survive to be diagnosed there.
    pub(crate) location: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) required: Option<bool>,
    pub(crate) deprecated: Option<bool>,
    pub(crate) allow_empty_value: Option<bool>,
    pub(crate) style: Option<String>,
    pub(crate) explode: Option<bool>,
    pub(crate) allow_reserved: Option<bool>,
    pub(crate) schema: Option<SchemaId>,
    pub(crate) example: Option<Value>,
    pub(crate) examples: Option<BTreeMap<String, MaybeRef<Example>>>,
    pub(crate) content: Option<BTreeMap<String, MediaType>>,
    pub(crate) extensions: BTreeMap<String, Value>,
}

/// A Header Object: a parameter without a `name` or an `in`.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Header {
    pub(crate) description: Option<String>,
    pub(crate) required: Option<bool>,
    pub(crate) deprecated: Option<bool>,
    pub(crate) allow_empty_value: Option<bool>,
    pub(crate) style: Option<String>,
    pub(crate) explode: Option<bool>,
    pub(crate) allow_reserved: Option<bool>,
    pub(crate) schema: Option<SchemaId>,
    pub(crate) example: Option<Value>,
    pub(crate) examples: Option<BTreeMap<String, MaybeRef<Example>>>,
    pub(crate) content: Option<BTreeMap<String, MediaType>>,
    pub(crate) extensions: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct RequestBody {
    pub(crate) description: Option<String>,
    pub(crate) content: Option<BTreeMap<String, MediaType>>,
    pub(crate) required: Option<bool>,
    pub(crate) extensions: BTreeMap<String, Value>,
}

/// Whether a media type is one progeny reads and writes as JSON: `application/json` and the
/// `+json` structured-syntax suffix.
///
/// Defined beside the document model because two layers ask the question — the API model, to
/// pick a body's encoding, and the type layer, to know which response positions a lenient
/// client decodes — and one answer keeps them from disagreeing about what JSON is.
pub(crate) fn is_json_media_type(media_type: &str) -> bool {
    let base = media_type.split(';').next().unwrap_or(media_type).trim();
    base.eq_ignore_ascii_case("application/json") || base.to_ascii_lowercase().ends_with("+json")
}

/// Whether a body of this media type can be JSON: it is a JSON media type, or a wildcard whose
/// range covers `application/json`.
///
/// Defined here for the same reason: a response declared only as `*/*` is decoded by what its
/// schema says, and the type layer has to give that schema a read form.
pub(crate) fn admits_json(media_type: &str) -> bool {
    let base = media_type.split(';').next().unwrap_or(media_type).trim();
    let is_open = |range: &&str| base.eq_ignore_ascii_case(range);
    is_json_media_type(base) || ["*/*", "*", "application/*"].iter().any(is_open)
}

/// Whether `base`, a media type without its parameters, is a type and a subtype, either of which
/// may be `*`.
///
/// A document can write anything as the key of a `content` map, such as another member of the
/// response in the wrong place, and neither a header nor a server can name that.
pub(crate) fn is_media_range(base: &str) -> bool {
    let is_token = |part: &str| {
        let is_token_char = |it: char| it.is_ascii_alphanumeric() || "*!#$&^_.+-".contains(it);
        !part.is_empty() && part.chars().all(is_token_char)
    };
    base.split_once('/')
        .is_some_and(|(kind, subtype)| is_token(kind) && is_token(subtype))
}

/// Whether a media type is `multipart/form-data`, whatever its parameters.
///
/// Defined here for the same reason: the type layer gives a multipart body its own form, and
/// both its lowering and its reach have to agree on which bodies those are.
pub(crate) fn is_multipart_media_type(media_type: &str) -> bool {
    let base = media_type.split(';').next().unwrap_or(media_type).trim();
    base.eq_ignore_ascii_case("multipart/form-data")
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct MediaType {
    pub(crate) schema: Option<SchemaId>,
    pub(crate) example: Option<Value>,
    pub(crate) examples: Option<BTreeMap<String, MaybeRef<Example>>>,
    pub(crate) encoding: Option<BTreeMap<String, Encoding>>,
    pub(crate) extensions: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Encoding {
    pub(crate) content_type: Option<String>,
    pub(crate) headers: Option<BTreeMap<String, MaybeRef<Header>>>,
    pub(crate) style: Option<String>,
    pub(crate) explode: Option<bool>,
    pub(crate) allow_reserved: Option<bool>,
    pub(crate) extensions: BTreeMap<String, Value>,
}

/// The Responses Object: `default` plus an open map keyed by status code or range.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Responses {
    pub(crate) default: Option<MaybeRef<Response>>,
    pub(crate) statuses: BTreeMap<String, MaybeRef<Response>>,
    pub(crate) extensions: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Response {
    pub(crate) description: Option<String>,
    pub(crate) headers: Option<BTreeMap<String, MaybeRef<Header>>>,
    pub(crate) content: Option<BTreeMap<String, MediaType>>,
    pub(crate) links: Option<BTreeMap<String, MaybeRef<Link>>>,
    pub(crate) extensions: BTreeMap<String, Value>,
}

/// Whether a response header declaration is one OpenAPI says to ignore: `Content-Type`, which
/// the response's media type writes.
///
/// Defined beside the document model because two layers ask: the type layer, which seeds no read
/// form for an ignored declaration, and the API model, which gives it no typed field.
pub(crate) fn ignored_response_header(name: &str) -> bool {
    name.eq_ignore_ascii_case("content-type")
}

/// A Callback Object: an open map keyed by runtime expression.
///
/// Carried losslessly and not interpreted by later layers, which report it rather than pretend
/// to support it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Callback {
    pub(crate) expressions: BTreeMap<String, MaybeRef<PathItem>>,
    pub(crate) extensions: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Example {
    pub(crate) summary: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) value: Option<Value>,
    pub(crate) external_value: Option<String>,
    pub(crate) extensions: BTreeMap<String, Value>,
}

/// A Link Object. Carried losslessly and not interpreted by later layers.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Link {
    pub(crate) operation_ref: Option<String>,
    pub(crate) operation_id: Option<String>,
    pub(crate) parameters: Option<BTreeMap<String, Value>>,
    pub(crate) request_body: Option<Value>,
    pub(crate) description: Option<String>,
    pub(crate) server: Option<Server>,
    pub(crate) extensions: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Components {
    pub(crate) schemas: Option<BTreeMap<String, SchemaId>>,
    pub(crate) responses: Option<BTreeMap<String, MaybeRef<Response>>>,
    pub(crate) parameters: Option<BTreeMap<String, MaybeRef<Parameter>>>,
    pub(crate) examples: Option<BTreeMap<String, MaybeRef<Example>>>,
    pub(crate) request_bodies: Option<BTreeMap<String, MaybeRef<RequestBody>>>,
    pub(crate) headers: Option<BTreeMap<String, MaybeRef<Header>>>,
    pub(crate) security_schemes: Option<BTreeMap<String, MaybeRef<SecurityScheme>>>,
    pub(crate) links: Option<BTreeMap<String, MaybeRef<Link>>>,
    pub(crate) callbacks: Option<BTreeMap<String, MaybeRef<Callback>>>,
    pub(crate) path_items: Option<BTreeMap<String, MaybeRef<PathItem>>>,
    pub(crate) extensions: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Tag {
    pub(crate) name: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) external_docs: Option<ExternalDocs>,
    pub(crate) extensions: BTreeMap<String, Value>,
}

/// A Security Requirement Object: scheme name to the scopes it needs.
///
/// An empty map is meaningful — it makes security optional for the operation — so this is never
/// collapsed with an absent `security` member.
pub(crate) type SecurityRequirement = BTreeMap<String, Vec<String>>;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SecurityScheme {
    /// The `type` member, held as written.
    pub(crate) kind: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) name: Option<String>,
    /// The `in` member, held as written.
    pub(crate) location: Option<String>,
    pub(crate) scheme: Option<String>,
    pub(crate) bearer_format: Option<String>,
    pub(crate) flows: Option<OAuthFlows>,
    pub(crate) open_id_connect_url: Option<String>,
    pub(crate) extensions: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct OAuthFlows {
    pub(crate) implicit: Option<OAuthFlow>,
    pub(crate) password: Option<OAuthFlow>,
    pub(crate) client_credentials: Option<OAuthFlow>,
    pub(crate) authorization_code: Option<OAuthFlow>,
    pub(crate) extensions: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct OAuthFlow {
    pub(crate) authorization_url: Option<String>,
    pub(crate) token_url: Option<String>,
    pub(crate) refresh_url: Option<String>,
    pub(crate) scopes: Option<BTreeMap<String, String>>,
    pub(crate) extensions: BTreeMap<String, Value>,
}

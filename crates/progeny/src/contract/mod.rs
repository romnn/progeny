//! The wire contract: one record per generated type, and the only thing a renderer reads.
//!
//! This is the whole of Lesson 2. Every choice that affects the bytes on the wire — the name a
//! field serializes under, whether an absent key is legal, how a union is tagged, how long a tuple
//! is, which derives appear — is decided here and stored as data. A renderer receives
//! `&TypeContract` and has nowhere to put a decision, so the two historical bugs (a customization
//! changing the wire contract after eligibility had been decided; a fixed-arity check dropped in
//! the buffering path) have no phase to live in.
//!
//! The order is load-bearing: shapes are lowered into *provisional* contracts, the caller's
//! customization is applied to those, and only then does [`finalize`] decide derive eligibility and
//! the serde strategy. Nothing may run after `finalize`.
//!
//! *Enforcement:* [`TypeContract`]'s fields are private and it has no public constructor; the only
//! thing that builds one is [`finalize::run`], which consumes the provisional form and the
//! [`Config`] together.

mod cycle;
mod dedup;
mod finalize;
mod lower;
mod name;
mod reach;
mod select;
mod twin;
mod unit;

use std::collections::BTreeMap;

use serde_json::Value;

use crate::config::{Config, Derive, UnknownFields};
use crate::diag::{Ctx, JsonPointer};
use crate::doc::Direction;
use crate::resolve::ResolvedDocument;
pub(crate) use crate::shape::Format;
use crate::shape::{Docs, IntType, ShapeKey, Shapes};

#[cfg(feature = "harness")]
pub(crate) use finalize::BASE as BASE_DERIVES;
pub(crate) use lower::{Collapse, CollapseKind};
pub(crate) use name::{Namer, REPORT, RustIdent};

/// Which of a type's two possible forms a contract is, and where its other half lives.
///
/// A response is decoded leniently and a request is built strictly, and where the two shapes
/// differ a type has one contract per form. See [`twin`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Form {
    /// The description's shape, required members and all: what a caller builds and sends.
    Strict {
        /// The read twin, when a response reaches this type and its read form differs.
        twin: Option<TypeIndex>,
    },
    /// One contract for both directions: nothing in it differs between the two forms.
    Shared,
    /// The read form: every member optional, undeclared members kept.
    ///
    /// What a response decodes into. Placed in the `read` module of the type layer, beside
    /// re-exports of every shared type a response can yield.
    Lenient {
        /// The strict twin, when a request reaches this type too; `None` for a type only
        /// responses reach, which has no other form.
        strict: Option<TypeIndex>,
    },
}

impl Form {
    /// Whether a response decodes into this contract, so it needs the lenient decoder.
    pub(crate) fn is_read(self) -> bool {
        matches!(self, Self::Shared | Self::Lenient { .. })
    }

    /// Whether the contract has the lenient shape and lives in the `read` module.
    pub(crate) fn is_lenient(self) -> bool {
        matches!(self, Self::Lenient { .. })
    }
}

/// Which generated type, by position in [`Contracts`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct TypeIndex(u32);

impl TypeIndex {
    fn index(self) -> usize {
        self.0 as usize
    }

    /// The index as a graph node, for the cycle analysis.
    fn raw(self) -> u32 {
        self.0
    }
}

/// Rewrite both sides of an index map through `remap`, as [`TypeRef::remap`] does a reference.
fn remap_indices(map: &mut BTreeMap<TypeIndex, TypeIndex>, remap: &BTreeMap<TypeIndex, TypeIndex>) {
    let renumbered = |index: TypeIndex| remap.get(&index).copied().unwrap_or(index);
    *map = map
        .iter()
        .map(|(&from, &to)| (renumbered(from), renumbered(to)))
        .collect();
}

/// The multipart form a body's type stands for, or `None` where it names no struct that has one.
///
/// The body's schema can name the struct through an alias, such as a single-branch `oneOf` the
/// document named, and through nullable wrappers.
/// Lowering gives the form to the struct at the end of that chain, so the lookup follows the
/// aliases to it, and keeps the wrappers around the form.
/// `forms` maps each form to its ordinary type, and `kind_of` reads a type's kind.
fn multipart_body<'a>(
    ty: &TypeRef,
    forms: &BTreeMap<TypeIndex, TypeIndex>,
    kind_of: &impl Fn(TypeIndex) -> Option<&'a ContractKind>,
    followed: &mut std::collections::BTreeSet<TypeIndex>,
) -> Option<TypeRef> {
    match ty {
        TypeRef::Option(inner) => Some(TypeRef::Option(Box::new(multipart_body(
            inner, forms, kind_of, followed,
        )?))),
        TypeRef::Named(index) => {
            if let Some((&form, _)) = forms.iter().find(|(_, ordinary)| *ordinary == index) {
                return Some(TypeRef::Named(form));
            }
            match kind_of(*index) {
                // A cycle of aliases ends where it closes.
                Some(ContractKind::Alias { target }) if followed.insert(*index) => {
                    multipart_body(target, forms, kind_of, followed)
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// A Rust type, as a renderer needs to write it.
///
/// Structural rather than named wherever it can be: only [`TypeRef::Named`] needs identity, and
/// everything else — an option, a list, a map — is spelled out at the use site, so there is no
/// generated type whose entire content is `Vec<String>`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum TypeRef {
    Named(TypeIndex),
    /// `()`. What a `type: "null"` schema and an empty response body are.
    Unit,
    Bool,
    /// An integer: `i64` or `u64` by its sign, or the width its `format` names where the
    /// configuration sizes integers by format.
    Integer(IntType),
    F64,
    String,
    /// A format with a `Config`-chosen type.
    Format(Format),
    /// `support::Upload`: a binary member of a `multipart/form-data` body.
    ///
    /// Only there — a binary string anywhere else stays [`TypeRef::Format`]. A file part is
    /// bytes, which a `String` cannot hold, and it carries a `filename` and its own
    /// `Content-Type`, which no schema property declares; the support type is the one place all
    /// three fit.
    Upload,
    /// `serde_json::Value`: the degradation target.
    Value,
    Option(Box<TypeRef>),
    /// `support::Presence<T>`: an optional and nullable property without presence collapse.
    Presence(Box<TypeRef>),
    Vec(Box<TypeRef>),
    /// The `Config`-chosen map type, keyed by `String`.
    Map(Box<TypeRef>),
    /// `[T; N]`.
    Array(Box<TypeRef>, u32),
    Tuple(Vec<TypeRef>),
    /// An indirection: every enum payload that holds a value has one, and so does a reference
    /// that closes a cycle rustc would otherwise reject.
    Boxed(Box<TypeRef>),
}

impl TypeRef {
    /// Whether the spelled-out type names `support::Upload` anywhere.
    ///
    /// Exhaustive so a future container variant cannot silently hide an upload from the
    /// support-module decision that reads this.
    pub(crate) fn holds_upload(&self) -> bool {
        match self {
            Self::Upload => true,
            Self::Option(inner)
            | Self::Presence(inner)
            | Self::Vec(inner)
            | Self::Map(inner)
            | Self::Array(inner, _)
            | Self::Boxed(inner) => inner.holds_upload(),
            Self::Tuple(items) => items.iter().any(Self::holds_upload),
            // A named type is its own contract, scanned on its own turn.
            Self::Named(_)
            | Self::Unit
            | Self::Bool
            | Self::Integer(_)
            | Self::F64
            | Self::String
            | Self::Format(_)
            | Self::Value => false,
        }
    }

    /// Whether the spelled-out type names `support::Presence` anywhere.
    pub(crate) fn holds_presence(&self) -> bool {
        match self {
            Self::Presence(_) => true,
            Self::Option(inner)
            | Self::Vec(inner)
            | Self::Map(inner)
            | Self::Array(inner, _)
            | Self::Boxed(inner) => inner.holds_presence(),
            Self::Tuple(items) => items.iter().any(Self::holds_presence),
            Self::Named(_)
            | Self::Unit
            | Self::Bool
            | Self::Integer(_)
            | Self::F64
            | Self::String
            | Self::Format(_)
            | Self::Upload
            | Self::Value => false,
        }
    }

    /// The named types this reference reaches, and whether it reaches them indirectly.
    ///
    /// A cycle through a `Vec`, a map or a `Box` is fine; a cycle through none of them is a type of
    /// infinite size. `Option<T>` indirects nothing — it is `T`'s size plus a discriminant — which
    /// is why it passes the flag through unchanged.
    fn reaches(&self, indirect: bool, out: &mut Vec<(TypeIndex, bool)>) {
        match self {
            Self::Named(index) => out.push((*index, indirect)),
            // Neither an option nor a fixed array indirects: both are their content's size plus at
            // most a discriminant.
            Self::Option(inner) | Self::Presence(inner) | Self::Array(inner, _) => {
                inner.reaches(indirect, out);
            }
            Self::Vec(inner) | Self::Map(inner) | Self::Boxed(inner) => inner.reaches(true, out),
            Self::Tuple(items) => {
                for item in items {
                    item.reaches(indirect, out);
                }
            }
            Self::Unit
            | Self::Bool
            | Self::Integer(_)
            | Self::F64
            | Self::String
            | Self::Format(_)
            | Self::Upload
            | Self::Value => {}
        }
    }

    /// Every named type this reference reaches, however it is wrapped.
    pub(crate) fn named(&self, out: &mut Vec<TypeIndex>) {
        let mut reached = Vec::new();
        self.reaches(false, &mut reached);
        out.extend(reached.into_iter().map(|(index, _)| index));
    }

    /// Rewrite every named reference through `remap`, which dedup fills in.
    ///
    /// Exhaustive like [`Self::reaches`] above, and for a sharper reason: a composite variant a
    /// wildcard arm absorbed here would keep its *stale* indices after dedup renumbers — a valid,
    /// wrong type name in the output, which is the forbidden failure mode. The compiler hands the
    /// next variant's author this match; a `_` would hand them nothing.
    fn remap(&mut self, remap: &BTreeMap<TypeIndex, TypeIndex>) {
        match self {
            Self::Named(index) => {
                if let Some(&target) = remap.get(index) {
                    *index = target;
                }
            }
            Self::Option(inner)
            | Self::Presence(inner)
            | Self::Vec(inner)
            | Self::Map(inner)
            | Self::Boxed(inner)
            | Self::Array(inner, _) => inner.remap(remap),
            Self::Tuple(items) => {
                for item in items {
                    item.remap(remap);
                }
            }
            Self::Unit
            | Self::Bool
            | Self::Integer(_)
            | Self::F64
            | Self::String
            | Self::Format(_)
            | Self::Upload
            | Self::Value => {}
        }
    }
}

/// Whether a member may be absent, null, both, or neither.
///
/// Kept independently of the generated type so the contract records the document's fact whether
/// configuration preserves it or prices its collapse onto one [`Option`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Presence {
    /// The key is always there and never null.
    Required,
    /// The key may be absent.
    Optional,
    /// The key is always there and may be null.
    Nullable,
    /// The key may be absent *or* null, and the document says those are different.
    OptionalNullable,
}

/// When a member is left out of the serialized form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum SkipRule {
    /// Always written, `null` included.
    Never,
    /// Left out when it is `None`.
    WhenNone,
    /// Left out when its explicit presence state is `Omitted`.
    WhenOmitted,
}

/// Which `Deserialize` implementation a type gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum DeserStrategy {
    /// The serde derive. The escape hatch, and the only strategy in `DeriveAlways` mode.
    Derive,
    /// Hand-written, buffering the members before assigning them: the compile-speed path.
    HandWrittenBuffered {
        /// What the emitted implementation does with an undeclared member.
        ///
        /// Carried in the strategy so the renderer receives the answer instead of re-deriving
        /// it. `Capture` lands the leftovers in the type's flattened capture member, which the
        /// buffer already holds once the declared names are taken.
        unknown: UnknownFields,
    },
    /// Hand-written with no buffering, for a fieldless enum.
    HandWrittenFieldless,
    /// Hand-written, buffering the payload to read its tag member, for a carried-tag enum.
    ///
    /// The only strategy such an enum can take, whatever the configuration says: serde's derive
    /// repertoire — external, `tag`, `tag`+`content`, `untagged` — has no encoding that reads a
    /// tag and leaves it in the payload. Nothing is conceded to non-self-describing formats by
    /// this, because the encodings a tagged union could otherwise take (`tag = "…"`, `untagged`)
    /// buffer through serde's private `Content` and already require a self-describing format.
    HandWrittenCarriedTag,
    /// Hand-written `Deserialize` for a keyed enum, beside the derived `Serialize`.
    ///
    /// The only strategy such an enum takes: serde's derive also reads a unit variant from an
    /// object, `{"approved": null}`, and writes it back as the string, which turns a payload the
    /// open arm should keep into a different one.
    HandWrittenKeyed,
}

/// What kind of Rust item a type is.
///
/// **Every enum kind is open.**
/// Each carries a `fallback` variant that holds a value the description does not list: the raw
/// string for a string enum, the raw JSON for a union whose tag names no variant or whose payload
/// fits no variant's shape.
/// A closed enum turns one unexpected value into the failure of the whole payload that holds it,
/// and the value was already on the wire; keeping it and writing it back unchanged is the only
/// reading that loses nothing.
/// The fallback is always `Unknown`, and a declared value spelled `unknown` is `Unknown_` instead
/// ([`name::RustIdent::declared_variant`]), so the fallback's name never moves when the document
/// declares or drops a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ContractKind {
    Struct {
        fields: Vec<FieldContract>,
    },
    /// A data-carrying enum matched by shape, and the common case: the variants differ in a way a
    /// payload shows, so nothing on the wire names them.
    Enum {
        variants: Vec<VariantContract>,
        /// The variant holding a payload no declared variant accepts, as `serde_json::Value`.
        fallback: RustIdent,
    },
    /// A data-carrying enum whose payload names its own variant in a member, which the union
    /// consumes.
    ///
    /// Used only where matching by shape would be unsound, because consuming the tag costs each
    /// variant type the property that carries it ([`crate::shape`]). A kind of its own rather than
    /// a tagging flag beside [`ContractKind::Enum`], because the two say different things about a
    /// variant: a tagged variant always has the exact bytes its tag member reads, and an untagged
    /// one never does. As two kinds with two variant types, a tagged variant without a value —
    /// which serde would fill by writing the *Rust* variant name onto the wire — cannot be
    /// constructed at all, where it used to be a pairing four comments asserted and nothing
    /// enforced.
    TaggedEnum {
        /// The member of every payload that carries its variant's name.
        tag: String,
        variants: Vec<TaggedVariant>,
        /// The variant holding a payload whose tag names no variant, as `serde_json::Value`.
        fallback: RustIdent,
    },
    /// A data-carrying enum whose payload names its own variant in a member that the variant
    /// types keep: the union reads the member to pick a variant and replays the whole payload —
    /// tag included — into it, and serializing writes the variant with a tag that names it.
    ///
    /// Used where matching by shape would be unsound *and* the tag cannot be consumed.
    /// Either some variant type also puts the property on the wire somewhere else
    /// ([`crate::shape`]), or the union reads a tag it would not write back — an alias, or a
    /// missing or `null` tag — which only the variant's own member can remember.
    /// A kind of its own rather than a flag beside [`ContractKind::TaggedEnum`] for the same reason
    /// that kind is one beside [`ContractKind::Enum`]: the two render nothing alike — a consumed
    /// tag is a serde attribute, a carried one is a pair of hand-written impls — and a flag would
    /// put that ruling back inside the renderer.
    CarriedTagEnum {
        /// The member of every payload that carries its variant's name.
        tag: String,
        variants: Vec<TaggedVariant>,
        /// The variants no tag names: values that are not objects, and closed objects that never
        /// carry the tag, each tried in order for a payload without the tag member, before the
        /// tag is read.
        kinds: Vec<VariantContract>,
        /// The variants a payload is when its tag member is missing or `null`.
        routes: TagRoutes,
        /// The variant holding a payload whose tag names no variant, as `serde_json::Value`.
        fallback: RustIdent,
    },
    /// serde's externally tagged enum: a unit variant is its string on the wire, and a data variant
    /// is an object whose one key names it and whose value is its payload.
    ///
    /// A kind of its own because the wire names the variant without a tag member: there is no
    /// property for [`ContractKind::TaggedEnum`] to name, and a unit variant has no payload type.
    KeyedEnum {
        variants: Vec<KeyedVariant>,
        /// The variant holding a string or object that names no variant, as `serde_json::Value`.
        fallback: RustIdent,
    },
    /// An enum of strings: the serde path that never buffers.
    StringEnum {
        variants: Vec<StringVariant>,
        /// The variant holding a string the description does not list, verbatim.
        fallback: RustIdent,
        /// The description admits any other string, so a value in the fallback is one it allows
        /// rather than drift a lenient decode reports.
        any_other: bool,
    },
    /// A wrapper with an identity of its own.
    Newtype {
        inner: TypeRef,
    },
    /// A fixed-arity sequence. The arity is `items.len()`, which is why the end-of-sequence check
    /// the serde renderer emits comes from data rather than from a code path someone has to
    /// remember.
    Tuple {
        items: Vec<TypeRef>,
    },
    /// A name for another type.
    Alias {
        target: TypeRef,
    },
}

impl ContractKind {
    /// Every type reference this kind holds.
    pub(crate) fn references(&self) -> Vec<&TypeRef> {
        match self {
            Self::Struct { fields } => fields.iter().map(|field| &field.ty).collect(),
            Self::Enum { variants, .. } => variants.iter().map(|variant| &variant.ty).collect(),
            Self::TaggedEnum { variants, .. } => {
                variants.iter().map(|variant| &variant.ty).collect()
            }
            Self::CarriedTagEnum {
                variants, kinds, ..
            } => variants
                .iter()
                .map(|variant| &variant.ty)
                .chain(kinds.iter().map(|kind| &kind.ty))
                .collect(),
            Self::KeyedEnum { variants, .. } => variants
                .iter()
                .filter_map(|variant| variant.payload.as_ref())
                .collect(),
            Self::StringEnum { .. } => Vec::new(),
            Self::Newtype { inner } | Self::Alias { target: inner } => vec![inner],
            Self::Tuple { items } => items.iter().collect(),
        }
    }
}

/// A direction that `required` holds in, for a member that OpenAPI demands in one alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OneWay {
    pub(crate) only: Direction,
    /// Whether the member can hold a `null` that is a value of its type, as arbitrary JSON does.
    pub(crate) holds_null: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FieldContract {
    pub(crate) rust_name: RustIdent,
    /// The exact bytes the member has on the wire.
    pub(crate) wire_name: String,
    /// The object that declares the member, where it is another schema than the type's own, which
    /// the type merges.
    pub(crate) declared_in: Option<JsonPointer>,
    pub(crate) ty: TypeRef,
    pub(crate) presence: Presence,
    /// The one direction in which `presence` demands the member, where `readOnly` or `writeOnly`
    /// confines `required` to one.
    ///
    /// Once [`twin::run`] knows which way a type travels, `presence` demands it only in types that
    /// travel in this direction alone.
    pub(crate) one_way: Option<OneWay>,
    /// Validated against `ty`, or dropped with a diagnostic. A default that does not typecheck is
    /// worse than no default.
    pub(crate) default: Option<Value>,
    /// Derived from `presence`, never free-form.
    pub(crate) skip_serializing_if: SkipRule,
    /// Set only for the member that holds the members no other field claims.
    pub(crate) capture: Option<Capture>,
    pub(crate) docs: Docs,
}

impl FieldContract {
    /// Whether this is the capture member: flattened into the object rather than keyed by name.
    pub(crate) fn is_capture(&self) -> bool {
        self.capture.is_some()
    }
}

/// Why a struct holds the members its declared fields do not claim.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Capture {
    /// The schema's own `additionalProperties` says such members may appear and what they are:
    /// they arrive by contract and a lenient decode does not report them.
    Declared,
    /// The read form keeps what the description never mentioned, so drift toward members the
    /// description does not declare is visible; a lenient decode reports each one.
    Undeclared,
    /// The `oneOf`/`anyOf` declared beside the struct's members is what the others are.
    ///
    /// The member is that union rather than a map, read from every member the fields leave and
    /// written back among them, so it is never iterated as entries.
    Union,
}

/// One variant of an untagged union: a name for the reader, a type for the payload, and nothing
/// for the wire, because an untagged union writes no variant names there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VariantContract {
    pub(crate) rust_name: RustIdent,
    pub(crate) ty: TypeRef,
}

/// One variant of a tagged union.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TaggedVariant {
    pub(crate) rust_name: RustIdent,
    pub(crate) ty: TypeRef,
    /// The canonical spelling of this variant's tag, the exact bytes the union writes for it —
    /// what lets the renderer write a `rename` without asking whether it should.
    pub(crate) tag_value: String,
    /// Other spellings of the tag that name this variant too, read and kept but never written in
    /// place of [`TaggedVariant::tag_value`].
    ///
    /// Always empty in a [`ContractKind::TaggedEnum`], which writes the tag itself.
    pub(crate) aliases: Vec<String>,
}

/// The variants of a carried-tag union a payload is when its tag member names none by its text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct TagRoutes {
    /// The position of the variant a payload without the tag member is.
    pub(crate) absent: Option<usize>,
    /// The position of the variant a payload whose tag is `null` is.
    pub(crate) null: Option<usize>,
}

impl TaggedVariant {
    /// Every spelling of this variant's tag, the written one first.
    pub(crate) fn spellings(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.tag_value.as_str()).chain(self.aliases.iter().map(String::as_str))
    }
}

/// One variant of a keyed union.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KeyedVariant {
    pub(crate) rust_name: RustIdent,
    /// The string, or the object's one key: the exact bytes on the wire.
    pub(crate) wire_name: String,
    /// The value under the key, or `None` for a variant written as its bare string.
    pub(crate) payload: Option<TypeRef>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StringVariant {
    pub(crate) rust_name: RustIdent,
    /// The exact bytes on the wire, which the Rust name may not match at all.
    pub(crate) wire_name: String,
}

/// Everything about one generated type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TypeContract {
    rust_name: RustIdent,
    docs: Docs,
    kind: ContractKind,
    unknown_fields: UnknownFields,
    derives: Vec<Derive>,
    /// The caller's open derives, one entry per rule that reached this type.
    extra_derives: Vec<GatedDerives>,
    /// Whether the type gets a `schemars::JsonSchema` impl, and behind what.
    json_schema: Option<Gate>,
    deser: DeserStrategy,
    form: Form,
    origin: JsonPointer,
}

/// Whether an opt-in item is always compiled, or only when a feature of the consuming crate is on.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Gate {
    Always,
    /// `#[cfg(feature = "…")]`, evaluated in the crate the generated source is compiled in.
    Feature(String),
}

impl Gate {
    pub(crate) fn of(feature: Option<&str>) -> Self {
        feature.map_or(Self::Always, |feature| Self::Feature(feature.to_owned()))
    }
}

/// Derives from one of the caller's [`crate::config::ExtraDerives`] rules, behind its gate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GatedDerives {
    pub(crate) gate: Gate,
    /// Derive macro paths, validated by the configuration before anything is generated.
    pub(crate) paths: Vec<String>,
}

impl TypeContract {
    pub(crate) fn rust_name(&self) -> &RustIdent {
        &self.rust_name
    }

    pub(crate) fn form(&self) -> Form {
        self.form
    }

    pub(crate) fn docs(&self) -> &Docs {
        &self.docs
    }

    pub(crate) fn kind(&self) -> &ContractKind {
        &self.kind
    }

    pub(crate) fn unknown_fields(&self) -> UnknownFields {
        self.unknown_fields
    }

    pub(crate) fn derives(&self) -> &[Derive] {
        &self.derives
    }

    pub(crate) fn extra_derives(&self) -> &[GatedDerives] {
        &self.extra_derives
    }

    pub(crate) fn json_schema(&self) -> Option<&Gate> {
        self.json_schema.as_ref()
    }

    pub(crate) fn deser(&self) -> DeserStrategy {
        self.deser
    }

    pub(crate) fn origin(&self) -> &JsonPointer {
        &self.origin
    }
}

/// The frozen set of contracts a document produces.
#[derive(Debug, Default)]
pub(crate) struct Contracts {
    types: Vec<TypeContract>,
    /// The type each classified shape lowered to.
    ///
    /// The API model's only way in: an operation holds a `SchemaId`, the shape layer turns that
    /// into a [`ShapeKey`], and this says which Rust type the key became — after dedup, so a body
    /// and a component that classified alike name the one type that survived. Keeping it here
    /// rather than recomputing means the API model cannot disagree with the type layer about what
    /// a schema is.
    by_shape: BTreeMap<ShapeKey, TypeRef>,
    /// Optional-and-nullable collapses, still waiting for the position that says what each cost.
    collapses: Vec<Collapse>,
    /// Each twinned strict type's read twin.
    twins: BTreeMap<TypeIndex, TypeIndex>,
    /// Each multipart form's ordinary type, by the form's index.
    multipart: BTreeMap<TypeIndex, TypeIndex>,
}

impl Contracts {
    pub(crate) fn types(&self) -> &[TypeContract] {
        &self.types
    }

    /// The read form of a type reference: every twinned type replaced by its twin.
    ///
    /// What a response position names. A type without a twin is its own read form — shared, or
    /// only ever reached by responses — so the reference comes back unchanged.
    pub(crate) fn read_form(&self, ty: &TypeRef) -> TypeRef {
        let mut read = ty.clone();
        read.remap(&self.twins);
        read
    }

    /// The type a `multipart/form-data` body sends, given the type its schema lowered to.
    ///
    /// See [`multipart_body`]; a type with no multipart form comes back unchanged.
    pub(crate) fn multipart_form(&self, ty: &TypeRef) -> TypeRef {
        multipart_body(
            ty,
            &self.multipart,
            &|index| self.get(index).map(TypeContract::kind),
            &mut std::collections::BTreeSet::new(),
        )
        .unwrap_or_else(|| ty.clone())
    }

    /// The type a reference spells once every alias it names is replaced by what it names.
    ///
    /// The reference itself when it names no alias.
    /// A cycle of aliases ends the walk where it closes, though finalization leaves none.
    pub(crate) fn unaliased<'a>(&'a self, ty: &'a TypeRef) -> &'a TypeRef {
        let mut current = ty;
        let mut followed = std::collections::BTreeSet::new();
        while let TypeRef::Named(index) = current
            && followed.insert(*index)
            && let Some(ContractKind::Alias { target }) = self.get(*index).map(TypeContract::kind)
        {
            current = target;
        }
        current
    }

    /// What `ty` is without the wrappers, aliases and newtypes around it, and the last name that
    /// leads there, if one does.
    ///
    /// `None` where the names only lead back to each other.
    pub(crate) fn underlying<'a>(
        &'a self,
        ty: &'a TypeRef,
    ) -> Option<(Option<TypeIndex>, &'a TypeRef)> {
        let mut followed = std::collections::BTreeSet::new();
        let mut name = None;
        let mut ty = ty;
        loop {
            match ty {
                TypeRef::Option(inner) | TypeRef::Presence(inner) | TypeRef::Boxed(inner) => {
                    ty = inner;
                }
                TypeRef::Named(index) => {
                    if !followed.insert(*index) {
                        return None;
                    }
                    name = Some(*index);
                    match self.get(*index).map(TypeContract::kind) {
                        Some(
                            ContractKind::Alias { target: inner } | ContractKind::Newtype { inner },
                        ) => ty = inner,
                        _ => return Some((name, ty)),
                    }
                }
                _ => return Some((name, ty)),
            }
        }
    }

    /// The members of `ty`, where it is a struct or leads to one.
    pub(crate) fn members_of(&self, ty: &TypeRef) -> Option<&[FieldContract]> {
        let (Some(index), _) = self.underlying(ty)? else {
            return None;
        };
        match self.get(index)?.kind() {
            ContractKind::Struct { fields } => Some(fields),
            _ => None,
        }
    }

    /// The type the document declared that a generated type is a form of: the strict half of a
    /// read twin, the ordinary type of a multipart form, or the index itself for every other type.
    ///
    /// What a question about the description's own graph — which direction reaches a member —
    /// asks, so that a response position naming a twin, or a multipart body naming its form,
    /// still counts as reaching the type the document declared.
    pub(crate) fn declared_form(&self, index: TypeIndex) -> TypeIndex {
        if let Some(&ordinary) = self.multipart.get(&index) {
            return ordinary;
        }
        match self.get(index).map(TypeContract::form) {
            Some(Form::Lenient {
                strict: Some(strict),
            }) => strict,
            _ => index,
        }
    }

    /// Whether any type has a read form of its own, and therefore whether the type layer carries
    /// a `read` module.
    pub(crate) fn has_read_forms(&self) -> bool {
        self.types.iter().any(|contract| contract.form().is_read())
    }

    /// Whether any type holds an upload, and therefore whether the types module names
    /// `support::Upload`.
    pub(crate) fn uses_upload(&self) -> bool {
        self.types.iter().any(|contract| {
            contract
                .kind()
                .references()
                .iter()
                .any(|ty| ty.holds_upload())
        })
    }

    /// Whether any field names the generated three-state presence support type.
    pub(crate) fn uses_presence(&self) -> bool {
        self.types.iter().any(|contract| {
            contract
                .kind()
                .references()
                .iter()
                .any(|ty| ty.holds_presence())
        })
    }

    pub(crate) fn get(&self, index: TypeIndex) -> Option<&TypeContract> {
        self.types.get(index.index())
    }

    /// The type a classified shape became, if it was reached at all.
    pub(crate) fn type_of(&self, key: &ShapeKey) -> Option<&TypeRef> {
        self.by_shape.get(key)
    }

    /// Every optional-and-nullable collapse, with the type it happened in.
    pub(crate) fn collapses(&self) -> &[Collapse] {
        &self.collapses
    }
}

/// Turn classified shapes into the frozen contracts a renderer reads.
///
/// # Errors
///
/// Returns a rejection when the caller's configuration asks, by name, for something a type cannot
/// be given. Everything the *document* gets wrong is a diagnostic; this is the one thing the
/// *caller* can get wrong badly enough to stop generation.
pub(crate) fn build(
    resolved: &ResolvedDocument,
    shapes: &Shapes,
    config: &Config,
    ctx: &mut Ctx,
) -> Result<Contracts, crate::diag::RejectError> {
    let mut lowered = lower::run(resolved, shapes, config, ctx);
    if let Some(conflict) = lowered.name_conflicts.first() {
        return Err(crate::diag::RejectError::new(
            crate::diag::RejectKind::UnsatisfiableConfig,
            format!(
                "the configuration names this type `{}`, but that identifier already belongs \
                 to another generated type; a configured name cannot be suffixed behind the \
                 caller's back, so pick one nothing else uses",
                conflict.chosen
            ),
        )
        .at(conflict.at.clone()));
    }
    // Validated against the shapes that were actually reserved, which is exactly the universe the
    // keyed lookups consulted during lowering — a key that matched nothing here matched nothing
    // anywhere, and honoring the configuration around it would be a silent no-op.
    let unmatched = config.unmatched_keys(|address| {
        lowered.types.iter().any(|provisional| {
            address.names(
                provisional.component.as_deref(),
                &provisional.origin.to_string(),
            )
        })
    });
    if let Some((key, table)) = unmatched.first() {
        return Err(crate::diag::RejectError::new(
            crate::diag::RejectKind::UnsatisfiableConfig,
            format!(
                "the configuration's `{table}` names `{key}`, which is neither a component name \
                 nor the JSON Pointer of any schema in this document"
            ),
        ));
    }
    for key in config.type_unknown_fields.keys() {
        select::unknown_fields(&lowered.types, key)?;
    }
    let deduped = dedup::run(
        lowered.types,
        &mut lowered.by_shape,
        &mut lowered.multipart,
        &mut lowered.collapses,
    );
    // Which direction each type travels is a fact about the document, read here so the forms
    // exist before anything is frozen.
    let mut reach = reach::run(
        resolved,
        &lowered.by_shape,
        |ty| {
            multipart_body(
                ty,
                &lowered.multipart,
                &|index| deduped.get(index.index()).map(|contract| &contract.kind),
                &mut std::collections::BTreeSet::new(),
            )
            .unwrap_or_else(|| ty.clone())
        },
        |index| {
            let mut reached = Vec::new();
            if let Some(contract) = deduped.get(index.index()) {
                for ty in contract.kind.references() {
                    ty.named(&mut reached);
                }
            }
            reached
        },
        deduped.len(),
    );
    // Before the forms, because a tag-only branch is a unit variant only where no read form would
    // give its payload something to hold.
    let mut deduped = unit::run(
        deduped,
        config,
        &mut lowered.by_shape,
        &mut lowered.multipart,
        &mut lowered.collapses,
        &lowered.tag_branches,
        &mut reach,
    );
    let twinned = twin::run(&mut deduped, &reach, config.decoding);
    // A response type leaves off a named derive for its multipart form only where a request
    // sends that form; one lowered from an unused `requestBodies` entry promises nothing.
    let sent: BTreeMap<TypeIndex, TypeIndex> = lowered
        .multipart
        .iter()
        .filter(|(form, _)| reach.get(form.index()).is_some_and(|reach| reach.request))
        .map(|(&form, &ordinary)| (form, ordinary))
        .collect();
    let mut contracts = finalize::run(deduped, config, &sent, ctx)?;
    contracts.by_shape = lowered.by_shape;
    contracts.collapses = lowered.collapses;
    contracts.twins = twinned.twins;
    contracts.multipart = lowered.multipart;
    Ok(contracts)
}

#[cfg(test)]
mod tests {
    use color_eyre::eyre::{self, OptionExt as _};
    use serde_json::{Value, json};

    use super::{ContractKind, Contracts, TypeContract, TypeRef, build};
    use crate::config::{Config, Derive, SchemaType};
    use crate::diag::{Ctx, Diagnostic};
    use crate::doc::parse as doc_parse;
    use crate::{normalize, resolve, shape};

    pub(super) fn contracts_of(
        document: Value,
        config: &Config,
    ) -> eyre::Result<(Contracts, Vec<Diagnostic>)> {
        let mut ctx = Ctx::new();
        let normalized = normalize::normalize(document, &mut ctx)?;
        let parsed = doc_parse::document(normalized, &mut ctx);
        let resolved = resolve::resolve(parsed, &mut ctx);
        let shapes = shape::classify(&resolved, crate::config::IntegerWidth::Wide, &mut ctx);
        let contracts = build(&resolved, &shapes, config, &mut ctx)?;
        Ok((contracts, ctx.into_diagnostics()))
    }

    pub(super) fn with_schemas(schemas: Value) -> Value {
        // Built member by member rather than with `json!`, which would only borrow `schemas`.
        let mut components = serde_json::Map::new();
        components.insert("schemas".to_owned(), schemas);
        let mut root = serde_json::Map::new();
        root.insert("openapi".to_owned(), Value::String("3.1.0".to_owned()));
        root.insert("paths".to_owned(), Value::Object(serde_json::Map::new()));
        root.insert("components".to_owned(), Value::Object(components));
        Value::Object(root)
    }

    pub(super) fn named<'a>(
        contracts: &'a Contracts,
        name: &str,
    ) -> eyre::Result<&'a TypeContract> {
        let found = contracts
            .types()
            .iter()
            .find(|contract| contract.rust_name().as_str() == name);
        found.ok_or_else(|| {
            let names: Vec<&str> = contracts
                .types()
                .iter()
                .map(|contract| contract.rust_name().as_str())
                .collect();
            eyre::eyre!("no type called {name}; there is {names:?}")
        })
    }

    pub(super) fn index_of(contracts: &Contracts, name: &str) -> eyre::Result<super::TypeIndex> {
        let position = contracts
            .types()
            .iter()
            .position(|contract| contract.rust_name().as_str() == name)
            .ok_or_else(|| eyre::eyre!("no type called {name}"))?;
        Ok(super::TypeIndex(u32::try_from(position)?))
    }

    pub(super) fn type_names(contracts: &Contracts) -> Vec<&str> {
        contracts
            .types()
            .iter()
            .map(|contract| contract.rust_name().as_str())
            .collect()
    }

    /// The one struct shape both halves of the dedup table are written against.
    fn same_shape() -> Value {
        json!({"type": "object", "required": ["a"], "properties": {"a": {"type": "string"}}})
    }

    #[test_util::test]
    fn two_inline_shapes_that_behave_alike_become_one_type() {
        let (contracts, _) = contracts_of(
            with_schemas(json!({
                "Holder": {
                    "type": "object",
                    "properties": {"left": same_shape(), "right": same_shape()},
                },
            })),
            &Config::default(),
        )?;
        // `Holder` plus one shared inline type, not two.
        assert_eq!(contracts.types().len(), 2);
        let ContractKind::Struct { fields } = named(&contracts, "Holder")?.kind() else {
            panic!("expected a struct");
        };
        assert_eq!(fields[0].ty, fields[1].ty);
    }

    #[test_util::test]
    fn an_inline_shape_becomes_a_reference_to_the_type_the_document_named() {
        let (contracts, _) = contracts_of(
            with_schemas(json!({
                "Pet": same_shape(),
                "Holder": {"type": "object", "properties": {"pet": same_shape()}},
            })),
            &Config::default(),
        )?;
        // Two types, not three: the anonymous twin became a reference.
        assert_eq!(contracts.types().len(), 2);
        let ContractKind::Struct { fields } = named(&contracts, "Holder")?.kind() else {
            panic!("expected a struct");
        };
        let TypeRef::Option(inner) = &fields[0].ty else {
            panic!("expected an option");
        };
        assert_eq!(**inner, TypeRef::Named(index_of(&contracts, "Pet")?));
    }

    #[test_util::test]
    fn two_types_the_document_named_never_merge() {
        let (contracts, _) = contracts_of(
            with_schemas(json!({"Cat": same_shape(), "Dog": same_shape()})),
            &Config::default(),
        )?;
        // Names are API. `Cat` and `Dog` look the same today and may not tomorrow.
        assert_eq!(type_names(&contracts), ["Cat", "Dog"]);
    }

    #[test_util::test]
    fn a_difference_no_reader_of_the_source_can_see_still_blocks_a_merge() {
        let (contracts, _) = contracts_of(
            with_schemas(json!({
                "Holder": {
                    "type": "object",
                    "properties": {
                        "open": same_shape(),
                        // Identical fields; only the policy for undeclared members differs, which
                        // changes how the type *deserializes* and nothing about how it serializes.
                        "closed": {
                            "type": "object",
                            "required": ["a"],
                            "properties": {"a": {"type": "string"}},
                            "additionalProperties": false,
                        },
                    },
                },
            })),
            &Config::default(),
        )?;
        assert_eq!(contracts.types().len(), 3);
    }

    #[test_util::test]
    fn documentation_is_not_part_of_the_merge_key() {
        let (contracts, _) = contracts_of(
            with_schemas(json!({
                "Holder": {
                    "type": "object",
                    "properties": {
                        "left": {"description": "the left one", "type": "object", "required": ["a"], "properties": {"a": {"type": "string"}}},
                        "right": {"description": "the right one", "type": "object", "required": ["a"], "properties": {"a": {"type": "string"}}},
                    },
                },
            })),
            &Config::default(),
        )?;
        assert_eq!(contracts.types().len(), 2);
    }

    #[test_util::test]
    fn a_name_the_caller_chose_is_a_declaration_of_identity() {
        let config = Config {
            names: [
                (
                    "/components/schemas/Holder/properties/left".to_owned(),
                    "Left".to_owned(),
                ),
                (
                    "/components/schemas/Holder/properties/right".to_owned(),
                    "Right".to_owned(),
                ),
            ]
            .into_iter()
            .collect(),
            ..Config::default()
        };
        let (contracts, _) = contracts_of(
            with_schemas(json!({
                "Holder": {
                    "type": "object",
                    "properties": {"left": same_shape(), "right": same_shape()},
                },
            })),
            &config,
        )?;
        // Structurally identical, and named apart on purpose.
        assert_eq!(type_names(&contracts), ["Holder", "Left", "Right"]);
    }

    /// A component that extends an earlier one is known by its own name and address, and so are the
    /// members it adds and the types inside it.
    #[test_util::test]
    fn a_component_that_extends_another_is_known_by_its_own_address() {
        let config = Config {
            names: [("Base", "Root"), ("Child", "Kid")]
                .map(|(component, name)| (component.to_owned(), name.to_owned()))
                .into(),
            // `note` keeps its three states.
            nullability_overrides: [(
                "/components/schemas/Child/allOf/1/properties/note".to_owned(),
                SchemaType::String,
            )]
            .into(),
            ..Config::default()
        };
        let maybe = json!({"type": ["string", "null"]});
        let (contracts, _) = contracts_of(
            with_schemas(json!({
                "Base": {"type": "object", "properties": {"id": maybe}},
                "Child": {"allOf": [
                    {"$ref": "#/components/schemas/Base"},
                    {"properties": {"note": maybe, "detail": same_shape()}},
                ]},
            })),
            &config,
        )?;
        assert_eq!(type_names(&contracts), ["Root", "Kid", "ChildDetail"]);
        let kid = named(&contracts, "Kid")?;
        assert_eq!(kid.origin().to_string(), "/components/schemas/Child");
        let ContractKind::Struct { fields } = kid.kind() else {
            eyre::bail!("`Kid` is a struct");
        };
        let declared_in = fields.iter().map(|field| field.declared_in.as_ref());
        let declared_in: Vec<_> = declared_in.map(|at| at.map(ToString::to_string)).collect();
        let part = Some("/components/schemas/Child/allOf/1".to_owned());
        let base = Some("/components/schemas/Base".to_owned());
        assert_eq!(declared_in, [part.clone(), base, part]);
        for collapse in contracts.collapses() {
            assert_eq!(
                collapse.at.to_string(),
                "/components/schemas/Base/properties/id"
            );
        }
    }

    /// A union flattened beside members has the address of its struct, also where a reference to the
    /// schema names it, so no key reaches the union alone.
    #[test_util::test]
    fn a_flattened_union_is_known_by_the_address_of_its_struct() {
        let requiring = |member: &str| {
            json!({
                "type": "object",
                "required": [member],
                "properties": {member: {"type": "string"}},
            })
        };
        let document = with_schemas(json!({
            "Alias": {"$ref": "#/components/schemas/Target"},
            "Target": {
                "properties": {"id": {"type": "string"}},
                "oneOf": [requiring("url"), requiring("file")],
            },
        }));
        let named = |component: &str| Config {
            names: [(
                format!("/components/schemas/{component}"),
                "Source".to_owned(),
            )]
            .into(),
            ..Config::default()
        };
        let (contracts, _) = contracts_of(document.clone(), &named("Target"))?;
        assert!(type_names(&contracts).contains(&"Source"));
        assert!(contracts_of(document.clone(), &named("Alias")).is_err());

        // An entry for one struct leaves the union it shares with another one alone.
        let patch = json!({
            "properties": {"reason": {"type": "string"}},
            "oneOf": [requiring("url"), requiring("file")],
        });
        let mut document = document;
        document["components"]["schemas"]["Patch"] = patch;
        let unions = |config: &Config| -> eyre::Result<Vec<String>> {
            let (contracts, _) = contracts_of(document.clone(), config)?;
            let types = type_names(&contracts).into_iter();
            let unions = types.filter(|name| name.contains("Variant"));
            Ok(unions.map(str::to_owned).collect())
        };
        assert_eq!(unions(&named("Patch"))?, unions(&Config::default())?);
    }

    /// An inline schema that merges components is named after its place, and each of them keeps its
    /// name.
    #[test_util::test]
    fn an_inline_schema_that_merges_a_component_leaves_it_its_name() {
        let format = json!({"type": "string", "enum": ["none", "atmos"]});
        let (contracts, _) = contracts_of(
            with_schemas(json!({
                "Format": format,
                "Again": {"type": "object", "properties": {"format": {
                    "enum": ["none", "atmos"],
                    "allOf": [{"$ref": "#/components/schemas/Format"}],
                }}},
                "Batch": {"type": "object", "properties": {"item": {
                    "allOf": [
                        {"$ref": "#/components/schemas/Child"},
                        {"$ref": "#/components/schemas/Metadata"},
                    ],
                }}},
                "Child": {"allOf": [
                    {"$ref": "#/components/schemas/Row"},
                    {"properties": {"label": {"type": "string"}}},
                ]},
                "Metadata": {"properties": {"revision": {"type": "integer"}}},
                "Row": same_shape(),
            })),
            &Config::default(),
        )?;
        let mut names = type_names(&contracts);
        names.sort_unstable();
        assert_eq!(
            names,
            [
                "Again",
                "Batch",
                "BatchItem",
                "Child",
                "Format",
                "Metadata",
                "Row"
            ]
        );
    }

    /// An anonymous type that an entry asks something of keeps to itself, because the entry would be
    /// lost with it.
    #[test_util::test]
    fn an_anonymous_type_an_entry_configures_does_not_merge() {
        let document = with_schemas(json!({
            "Full": same_shape(),
            "Holder": {"type": "object", "properties": {"left": same_shape(), "right": same_shape()}},
        }));
        let left = "/components/schemas/Holder/properties/left".to_owned();
        let config = Config {
            type_derives: [(left, [Derive::Eq].into())].into(),
            ..Config::default()
        };
        let (contracts, _) = contracts_of(document, &config)?;
        assert_eq!(type_names(&contracts), ["Full", "Holder", "HolderLeft"]);
        assert!(
            named(&contracts, "HolderLeft")?
                .derives()
                .contains(&Derive::Eq)
        );
        assert!(!named(&contracts, "Full")?.derives().contains(&Derive::Eq));
    }

    /// The step to the branch beside `null` says nothing, so neither the type there nor those
    /// inside it have it in their names.
    #[test_util::test]
    fn a_nullable_inline_shape_is_named_after_where_its_union_sits() {
        let nullable = |schema: Value| json!({"anyOf": [schema, {"type": "null"}]});
        let object = |member: Value| json!({"type": "object", "properties": {"by": member}});
        let approval = nullable(object(nullable(object(json!({"type": "string"})))));
        let (contracts, _) = contracts_of(
            with_schemas(json!({"Transfer": object(approval)})),
            &Config::default(),
        )?;
        assert_eq!(
            type_names(&contracts),
            ["Transfer", "TransferBy", "TransferByBy"]
        );
    }

    /// A component that refers to another one leaves the shared type the name of the one it is written
    /// in, wherever it stands and however either says that it may be `null`.
    #[test_util::test]
    fn the_component_that_declares_a_type_names_it() {
        let reference = json!({"$ref": "#/components/schemas/User"});
        let config = Config {
            names: [("User".to_owned(), "Person".to_owned())].into(),
            ..Config::default()
        };
        let nullable = |schema: Value| json!({"anyOf": [schema, {"type": "null"}]});
        let listing = json!({"type": ["object", "null"], "properties": {"id": {"type": "string"}}});
        for (author, user) in [
            (reference.clone(), listing.clone()),
            (nullable(reference.clone()), listing),
            (nullable(reference), nullable(same_shape())),
        ] {
            let document = with_schemas(json!({"Author": author, "User": user}));
            let (contracts, _) = contracts_of(document.clone(), &Config::default())?;
            assert_eq!(type_names(&contracts), ["User"], "{author} {user}");
            let (contracts, _) = contracts_of(document, &config)?;
            assert_eq!(type_names(&contracts), ["Person"], "{author} {user}");
        }
    }

    /// A component has its own name, whichever type is lowered first, and a name from a position steps
    /// around it.
    #[test_util::test]
    fn a_position_does_not_take_the_name_of_a_component() {
        let document = with_schemas(json!({
            "User": {"type": "object", "properties": {"role": same_shape()}},
            "UserRole": {"type": "object", "properties": {"scope": {"type": "string"}}},
        }));
        let (contracts, diagnostics) = contracts_of(document, &Config::default())?;
        let mut names = type_names(&contracts);
        names.sort_unstable();
        assert_eq!(names, ["User", "UserRole", "UserRole2"]);
        let role = named(&contracts, "UserRole")?.origin().to_string();
        assert_eq!(role, "/components/schemas/UserRole");
        let reported = diagnostics.iter().map(|found| found.location().to_string());
        let reported: Vec<String> = reported.collect();
        assert_eq!(reported, ["/components/schemas/User/properties/role"]);
    }

    /// A component with a configured name leaves its own to whoever asks for it.
    #[test_util::test]
    fn a_renamed_component_leaves_its_name_to_a_position() {
        let document = with_schemas(json!({
            "User": {"type": "object", "properties": {"role": same_shape()}},
            "UserRole": {"type": "object", "properties": {"scope": {"type": "string"}}},
        }));
        let config = Config {
            names: [("UserRole".to_owned(), "AccountRole".to_owned())].into(),
            ..Config::default()
        };
        let (contracts, diagnostics) = contracts_of(document, &config)?;
        let mut names = type_names(&contracts);
        names.sort_unstable();
        assert_eq!(names, ["AccountRole", "User", "UserRole"]);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test_util::test]
    fn an_inline_shape_is_named_after_where_it_sits() {
        let (contracts, _) = contracts_of(
            with_schemas(json!({
                "Pet": {
                    "type": "object",
                    "properties": {
                        "collar": {"type": "object", "properties": {"colour": {"type": "string"}}},
                        "toys": {
                            "type": "array",
                            "items": {"type": "object", "properties": {"name": {"type": "string"}}},
                        },
                    },
                },
            })),
            &Config::default(),
        )?;
        assert_eq!(type_names(&contracts), ["Pet", "PetCollar", "PetToysItem"]);
    }

    #[test_util::test]
    fn a_cycle_gets_exactly_one_box() {
        let (contracts, _) = contracts_of(
            with_schemas(json!({
                "Node": {
                    "type": "object",
                    "required": ["next"],
                    "properties": {"next": {"$ref": "#/components/schemas/Node"}},
                },
            })),
            &Config::default(),
        )?;
        let ContractKind::Struct { fields } = named(&contracts, "Node")?.kind() else {
            panic!("expected a struct");
        };
        assert!(
            matches!(fields[0].ty, TypeRef::Boxed(_)),
            "{:?}",
            fields[0].ty
        );
    }

    /// A union's payloads are boxed in the contract itself, which is where the cycle breaker
    /// reads them as indirections.
    #[test_util::test]
    fn a_union_payload_is_boxed_in_the_contract() {
        let (contracts, _) = contracts_of(
            with_schemas(json!({
                "Either": {"oneOf": [{"type": "string"}, {"type": "integer"}]},
            })),
            &Config::default(),
        )?;
        let ContractKind::Enum { variants, .. } = named(&contracts, "Either")?.kind() else {
            eyre::bail!("`Either` is an untagged union");
        };
        assert_eq!(variants.len(), 2, "{variants:?}");
        assert!(
            variants
                .iter()
                .all(|variant| matches!(variant.ty, TypeRef::Boxed(_))),
            "{variants:?}"
        );
    }

    #[test_util::test]
    fn a_cycle_through_a_list_needs_no_box() {
        let (contracts, _) = contracts_of(
            with_schemas(json!({
                "Node": {
                    "type": "object",
                    "required": ["children"],
                    "properties": {
                        "children": {"type": "array", "items": {"$ref": "#/components/schemas/Node"}},
                    },
                },
            })),
            &Config::default(),
        )?;
        let ContractKind::Struct { fields } = named(&contracts, "Node")?.kind() else {
            panic!("expected a struct");
        };
        // A `Vec` already indirects, so boxing here would be a wart with no purpose.
        assert_eq!(
            fields[0].ty,
            TypeRef::Vec(Box::new(TypeRef::Named(index_of(&contracts, "Node")?)))
        );
    }

    #[test_util::test]
    fn a_recursive_alias_becomes_a_newtype_because_rust_has_no_recursive_aliases() {
        let (contracts, _) = contracts_of(
            with_schemas(json!({
                // `type Tree = Vec<Tree>` is E0391 even though the `Vec` indirects.
                "Tree": {"type": "array", "items": {"$ref": "#/components/schemas/Tree"}},
            })),
            &Config::default(),
        )?;
        assert!(
            matches!(
                named(&contracts, "Tree")?.kind(),
                ContractKind::Newtype { .. }
            ),
            "{:?}",
            named(&contracts, "Tree")?.kind()
        );
    }

    #[test_util::test]
    fn a_plain_component_that_is_not_a_struct_is_a_name_for_the_shape() {
        let (contracts, _) = contracts_of(
            with_schemas(json!({"Names": {"type": "array", "items": {"type": "string"}}})),
            &Config::default(),
        )?;
        assert_eq!(
            named(&contracts, "Names")?.kind(),
            &ContractKind::Alias {
                target: TypeRef::Vec(Box::new(TypeRef::String))
            }
        );
    }

    #[test_util::test]
    fn a_30_nullable_allof_reference_on_a_required_member_is_an_option() {
        // oxide `InstanceUpdate.auto_restart_policy`, in miniature: 3.0, required, and
        // `{nullable: true, allOf: [$ref]}` — the vendor documents `null` as the way to unset
        // the policy, so a type that cannot hold the null narrows the API.
        let mut ctx = Ctx::new();
        let document = serde_json::json!({
            "openapi": "3.0.3",
            "paths": {},
            "components": {"schemas": {
                "Policy": {"oneOf": [
                    {"description": "no", "type": "string", "enum": ["never"]},
                    {"description": "yes", "type": "string", "enum": ["best_effort"]},
                ]},
                "InstanceUpdate": {
                    "type": "object",
                    "required": ["policy"],
                    "properties": {
                        "policy": {
                            "nullable": true,
                            "description": "`null` unsets the policy.",
                            "allOf": [{"$ref": "#/components/schemas/Policy"}],
                        },
                    },
                },
            }},
        });
        let normalized = normalize::normalize(document, &mut ctx)?;
        let parsed = doc_parse::document(normalized, &mut ctx);
        let resolved = resolve::resolve(parsed, &mut ctx);
        let shapes = shape::classify(&resolved, crate::config::IntegerWidth::Wide, &mut ctx);
        let contracts = build(&resolved, &shapes, &Config::default(), &mut ctx)?;
        let ContractKind::Struct { fields } = named(&contracts, "InstanceUpdate")?.kind() else {
            panic!("expected a struct");
        };
        assert_eq!(fields.len(), 1);
        assert_eq!(fields[0].presence, super::Presence::Nullable, "{fields:?}");
        assert!(
            matches!(&fields[0].ty, TypeRef::Option(inner) if matches!(inner.as_ref(), TypeRef::Named(_))),
            "{:?}",
            fields[0].ty
        );
    }

    /// A configured name names the struct, and the union flattened beside its members is named
    /// after the struct rather than given the same name a second time.
    #[test_util::test]
    fn a_configured_name_names_a_flattened_unions_struct_and_not_the_union() {
        let mut config = Config::default();
        config.names.insert("Image".to_owned(), "Photo".to_owned());
        let (contracts, _) = contracts_of(
            with_schemas(json!({
                "Image": {
                    "type": "object",
                    "properties": {"detail": {"type": "string"}},
                    "anyOf": [
                        {"type": "object", "required": ["url"],
                         "properties": {"url": {"type": "string"}}},
                        {"type": "object", "required": ["fileId"],
                         "properties": {"fileId": {"type": "string"}}},
                    ],
                },
            })),
            &config,
        )?;
        let names: Vec<&str> = contracts
            .types()
            .iter()
            .map(|contract| contract.rust_name().as_str())
            .collect();
        assert!(names.contains(&"Photo"), "{names:?}");
        assert!(names.contains(&"PhotoVariant"), "{names:?}");
    }

    #[test_util::test]
    fn a_configured_name_the_namer_cannot_honor_stops_generation() {
        let mut config = Config::default();
        config.names.insert("Widget".to_owned(), "Pet".to_owned());
        let result = contracts_of(
            with_schemas(json!({
                "Pet": {"type": "object", "properties": {"name": {"type": "string"}}},
                "Widget": {"type": "object", "properties": {"size": {"type": "integer"}}},
            })),
            &config,
        );
        // `Pet` claims its own name first; suffixing the configured name behind the caller's
        // back — or emitting `pub struct Pet` twice — are both worse than stopping.
        let Err(err) = result else {
            eyre::bail!("the collision is a rejection");
        };
        assert!(err.to_string().contains("already belongs"), "{err}");
    }

    /// The report names are in `types` only under lenient decoding, so a component gives way there
    /// alone.
    #[test_util::test]
    fn a_component_gives_way_to_the_report_of_a_lenient_decode() {
        let document = with_schemas(json!({
            "Site": {"type": "object", "properties": {"id": {"type": "string"}}},
        }));
        let (contracts, diagnostics) = contracts_of(document.clone(), &Config::default())?;
        named(&contracts, "Site2")?;
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.detail().contains("taken already")),
            "{diagnostics:?}"
        );
        let strict = Config {
            decoding: crate::config::Decoding::Strict,
            ..Config::default()
        };
        let (contracts, _) = contracts_of(document, &strict)?;
        named(&contracts, "Site")?;
    }

    #[test_util::test]
    fn a_configured_name_claims_first_and_a_later_component_steps_aside() {
        let mut config = Config::default();
        config.names.insert("AWidget".to_owned(), "Pet".to_owned());
        let (contracts, diagnostics) = contracts_of(
            with_schemas(json!({
                "AWidget": {"type": "object", "properties": {"size": {"type": "integer"}}},
                "Pet": {"type": "object", "properties": {"name": {"type": "string"}}},
            })),
            &config,
        )?;
        named(&contracts, "Pet")?;
        named(&contracts, "Pet2")?;
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.detail().contains("taken already")),
            "{diagnostics:?}"
        );
    }

    #[test_util::test]
    fn an_inline_nullable_nameable_is_a_named_option_not_arbitrary_json() {
        let (contracts, _) = contracts_of(
            with_schemas(json!({
                "Holder": {
                    "type": "object",
                    "required": ["data", "state", "either"],
                    "properties": {
                        "data": {
                            "type": ["object", "null"],
                            "required": ["id"],
                            "properties": {"id": {"type": "string"}},
                        },
                        "state": {"type": ["string", "null"], "enum": ["on", "off", null]},
                        "either": {"anyOf": [
                            {"type": "object", "required": ["a"], "properties": {"a": {"type": "string"}}},
                            {"type": "object", "required": ["b"], "properties": {"b": {"type": "string"}}},
                            {"type": "null"},
                        ]},
                    },
                },
            })),
            &Config::default(),
        )?;
        let ContractKind::Struct { fields } = named(&contracts, "Holder")?.kind() else {
            panic!("expected a struct");
        };
        // Every member is an inline nullable *nameable* — a struct, a string enum, a union —
        // and each has to come out as an `Option` of a named type. Testing the unpeeled shape
        // in `names_needed` sent all three to `serde_json::Value`, silently.
        for field in fields {
            let TypeRef::Option(inner) = &field.ty else {
                panic!("`{}` is {:?}, not an Option", field.wire_name, field.ty);
            };
            assert!(
                matches!(inner.as_ref(), TypeRef::Named(_)),
                "`{}` holds {inner:?}, not a named type",
                field.wire_name
            );
        }
    }

    #[test_util::test]
    fn presence_records_all_four_cases_and_the_collapse_is_reported() {
        let (contracts, diagnostics) = contracts_of(
            with_schemas(json!({
                "Thing": {
                    "type": "object",
                    "required": ["plain", "nullable"],
                    "properties": {
                        "plain": {"type": "string"},
                        "nullable": {"type": ["string", "null"]},
                        "optional": {"type": "string"},
                        "both": {"type": ["string", "null"]},
                    },
                },
            })),
            &Config::default(),
        )?;
        let ContractKind::Struct { fields } = named(&contracts, "Thing")?.kind() else {
            panic!("expected a struct");
        };
        let presence: Vec<(&str, super::Presence, super::SkipRule)> = fields
            .iter()
            .map(|field| {
                (
                    field.wire_name.as_str(),
                    field.presence,
                    field.skip_serializing_if,
                )
            })
            .collect();
        assert_eq!(
            presence,
            [
                (
                    "both",
                    super::Presence::OptionalNullable,
                    super::SkipRule::WhenNone
                ),
                (
                    "nullable",
                    super::Presence::Nullable,
                    super::SkipRule::Never
                ),
                (
                    "optional",
                    super::Presence::Optional,
                    super::SkipRule::WhenNone
                ),
                ("plain", super::Presence::Required, super::SkipRule::Never),
            ]
        );
        // The collapse of the last case onto one `Option` is recorded rather than silent — and
        // recorded rather than *reported*, because what it costs depends on whether the type is on
        // the way in or on the way out, and nothing here knows a position. The API model turns
        // these into diagnostics ([`crate::api::presence`]); the contract's job is not to lose them.
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(contracts.collapses().len(), 1);
        assert_eq!(
            contracts.collapses()[0].at.to_string(),
            "/components/schemas/Thing/properties/both"
        );
    }

    /// A type that reads `null` as a value of its own makes an optional member nullable too.
    #[test_util::test]
    fn an_optional_member_whose_type_holds_null_is_optional_and_nullable() {
        use super::CollapseKind;

        let document = with_schemas(json!({
            "Anything": {},
            "Wrapped": {"anyOf": [{"type": ["string", "null"]}]},
            "Maybe": {"type": ["object", "null"], "properties": {"a": {"type": "string"}}},
            "Doubled": {
                "type": ["string", "null"],
                "anyOf": [{"type": "string"}, {"type": "null"}],
            },
            "Thing": {
                "type": "object",
                "required": ["kept"],
                "properties": {
                    "any": {},
                    "named": {"$ref": "#/components/schemas/Anything"},
                    "named_wrapped": {"$ref": "#/components/schemas/Wrapped"},
                    "maybe": {"$ref": "#/components/schemas/Maybe"},
                    "doubled": {"$ref": "#/components/schemas/Doubled"},
                    "nothing": {"type": "null"},
                    "wrapped": {"anyOf": [{"type": ["string", "null"]}]},
                    "either": {"anyOf": [{"type": "string"}, {}]},
                    "mixed": {"type": ["string", "integer", "null"]},
                    "kept": {},
                },
            },
        }));
        let presence =
            |contracts: &Contracts| -> eyre::Result<Vec<(String, super::Presence, TypeRef)>> {
                let ContractKind::Struct { fields } = named(contracts, "Thing")?.kind() else {
                    eyre::bail!("expected a struct");
                };
                Ok(fields
                    .iter()
                    .map(|field| (field.wire_name.clone(), field.presence, field.ty.clone()))
                    .collect())
            };

        // By default an optional member collapses its `null` onto absent, and says so.
        // An `Option` writes a `null` out only when the value it holds can be `null` itself.
        let (contracts, _) = contracts_of(document.clone(), &Config::default())?;
        let collapsed: Vec<(String, CollapseKind)> = contracts
            .collapses()
            .iter()
            .map(|collapse| (collapse.at.to_string(), collapse.kind))
            .collect();
        let at = |name: &str| format!("/components/schemas/Thing/properties/{name}");
        assert_eq!(
            collapsed,
            [
                (at("any"), CollapseKind::NullReadsAbsent),
                (at("doubled"), CollapseKind::Presence),
                (at("either"), CollapseKind::NullReadsAbsent),
                (at("maybe"), CollapseKind::Presence),
                (at("mixed"), CollapseKind::NullReadsAbsent),
                (at("named"), CollapseKind::NullReadsAbsent),
                (at("named_wrapped"), CollapseKind::Presence),
                (at("nothing"), CollapseKind::NullReadsAbsent),
                (at("wrapped"), CollapseKind::Presence),
            ]
        );
        for (wire, presence, ty) in presence(&contracts)? {
            // A required member holds its `null` in its own type.
            if wire == "kept" {
                assert_eq!(presence, super::Presence::Required);
                assert_eq!(ty, TypeRef::Value);
            } else {
                assert_eq!(presence, super::Presence::OptionalNullable, "{wire}");
                assert!(matches!(ty, TypeRef::Option(_)), "{wire}: {ty:?}");
            }
        }

        // Preserved, the member keeps `null` apart from absent.
        let preserving = Config {
            preserve_optional_nullable: true,
            ..Config::default()
        };
        let (contracts, _) = contracts_of(document, &preserving)?;
        assert_eq!(contracts.collapses(), []);
        for (wire, _, ty) in presence(&contracts)? {
            if wire != "kept" {
                assert!(matches!(ty, TypeRef::Presence(_)), "{wire}: {ty:?}");
            }
        }
    }

    #[test_util::test]
    fn a_default_that_cannot_be_a_value_of_the_field_is_dropped() {
        let (contracts, diagnostics) = contracts_of(
            with_schemas(json!({
                "Thing": {
                    "type": "object",
                    "properties": {
                        "count": {"type": "integer", "default": "seven"},
                        "name": {"type": "string", "default": "unnamed"},
                    },
                },
            })),
            &Config::default(),
        )?;
        let ContractKind::Struct { fields } = named(&contracts, "Thing")?.kind() else {
            panic!("expected a struct");
        };
        assert_eq!(fields[0].wire_name, "count");
        assert_eq!(fields[0].default, None);
        assert_eq!(fields[1].default, Some(json!("unnamed")));
        assert!(
            diagnostics
                .iter()
                .any(|d| d.class() == crate::BreakageClass::InvalidDefault)
        );
    }

    /// A default is any of the variants that list its tag, so one only a later such variant reads
    /// is kept, and one none of them reads is dropped.
    #[test_util::test]
    fn a_default_may_be_any_variant_listing_its_tag() {
        let closed = |kind: &str, member: &str| {
            json!({
                "type": "object", "additionalProperties": false, "required": ["type"],
                "properties": {
                    "type": {"type": "string", "enum": [kind]},
                    member: {"type": "string"},
                },
            })
        };
        let field =
            |default: Value| json!({"$ref": "#/components/schemas/Field", "default": default});
        let branches =
            ["A", "B", "C"].map(|name| json!({"$ref": format!("#/components/schemas/{name}")}));
        let (_, diagnostics) = contracts_of(
            with_schemas(json!({
                "A": closed("s", "a"),
                "B": closed("s", "b"),
                "C": closed("c", "c"),
                "Field": {"anyOf": branches},
                "Request": {"type": "object", "properties": {
                    "later": field(json!({"type": "s", "b": "keep"})),
                    "none": field(json!({"type": "s", "c": "lost"})),
                }},
            })),
            &Config::default(),
        )?;
        let dropped: Vec<String> = diagnostics
            .iter()
            .filter(|d| d.class() == crate::BreakageClass::InvalidDefault)
            .map(|d| d.location().to_string())
            .collect();
        assert_eq!(
            dropped,
            ["/components/schemas/Request/properties/none/default"]
        );
    }

    /// An enum that admits any other string takes an unlisted default as one of its values, where
    /// an enum that lists every value it allows drops it.
    #[test_util::test]
    fn an_unlisted_default_fits_only_the_enum_that_admits_any_other_string() {
        let (contracts, diagnostics) = contracts_of(
            with_schemas(json!({
                "Request": {
                    "type": "object",
                    "properties": {
                        "open": {
                            "anyOf": [
                                {"type": "string", "enum": ["small", "large"]},
                                {"type": "string"},
                            ],
                            "default": "custom",
                        },
                        "shut": {"type": "string", "enum": ["small", "large"], "default": "custom"},
                    },
                },
            })),
            &Config::default(),
        )?;
        let ContractKind::Struct { fields } = named(&contracts, "Request")?.kind() else {
            panic!("expected a struct");
        };
        assert_eq!(fields[0].wire_name, "open");
        assert_eq!(fields[0].default, Some(json!("custom")));
        assert_eq!(fields[1].default, None);
        let dropped: Vec<String> = diagnostics
            .iter()
            .filter(|d| d.class() == crate::BreakageClass::InvalidDefault)
            .map(|d| d.location().to_string())
            .collect();
        assert_eq!(
            dropped,
            ["/components/schemas/Request/properties/shut/default"]
        );
    }

    /// A capture the configuration asks for keeps what the document never mentioned, but does
    /// not turn it into something the document declared: a lenient decode still reports it.
    #[test_util::test]
    fn a_configured_capture_keeps_undeclared_members_as_undeclared() {
        let config = Config {
            unknown_fields: crate::config::UnknownFields::Capture,
            ..Config::default()
        };
        let (contracts, _) = contracts_of(
            with_schemas(json!({
                "Thing": {"type": "object", "properties": {"a": {"type": "string"}}},
            })),
            &config,
        )?;
        let contract = named(&contracts, "Thing")?;
        let ContractKind::Struct { fields } = contract.kind() else {
            panic!("expected a struct");
        };
        let extra = fields
            .iter()
            .find(|field| field.is_capture())
            .ok_or_eyre("the configured capture member")?;
        assert_eq!(extra.capture, Some(super::Capture::Undeclared));
        assert_eq!(extra.ty, TypeRef::Map(Box::new(TypeRef::Value)));
    }

    #[test_util::test]
    fn a_typed_catch_all_becomes_a_flattened_member_and_captures() {
        let (contracts, _) = contracts_of(
            with_schemas(json!({
                "Thing": {
                    "type": "object",
                    "properties": {"a": {"type": "string"}},
                    "additionalProperties": {"type": "integer"},
                },
            })),
            &Config::default(),
        )?;
        let contract = named(&contracts, "Thing")?;
        assert_eq!(
            contract.unknown_fields(),
            crate::config::UnknownFields::Capture
        );
        let ContractKind::Struct { fields } = contract.kind() else {
            panic!("expected a struct");
        };
        let extra = fields
            .last()
            .ok_or_eyre("test fixture should contain this value")?;
        assert_eq!(extra.capture, Some(super::Capture::Declared));
        assert_eq!(
            extra.ty,
            TypeRef::Map(Box::new(TypeRef::Integer(crate::shape::IntType::I64)))
        );
    }

    #[test_util::test]
    fn a_derive_the_caller_asked_for_by_name_and_cannot_have_stops_generation() {
        let config = Config {
            type_derives: [(
                "Thing".to_owned(),
                [crate::config::Derive::Eq].into_iter().collect(),
            )]
            .into_iter()
            .collect(),
            ..Config::default()
        };
        let document = with_schemas(json!({
            "Thing": {"type": "object", "properties": {"ratio": {"type": "number"}}},
        }));
        let mut ctx = Ctx::new();
        let normalized = normalize::normalize(document, &mut ctx)?;
        let parsed = doc_parse::document(normalized, &mut ctx);
        let resolved = resolve::resolve(parsed, &mut ctx);
        let shapes = shape::classify(&resolved, crate::config::IntegerWidth::Wide, &mut ctx);
        let error = build(&resolved, &shapes, &config, &mut ctx)
            .err()
            .ok_or_eyre("the test expects this operation to fail")?;
        assert_eq!(error.kind(), crate::RejectKind::UnsatisfiableConfig);
        assert!(error.detail().contains("Eq"), "{error}");
    }

    /// A key that names nothing is a typo, and a typo must not be a silent no-op.
    ///
    /// Before this refusal, `names = { "Peet" = "Pet" }` generated exactly as though the entry were
    /// not there: the caller asked for a rename and got nothing, with nothing saying so — the
    /// forbidden failure mode applied to the configuration instead of to the document. The message
    /// names the key and the map it sits in, because the caller's next step is to fix one of them.
    #[test_util::test]
    fn a_config_key_that_names_nothing_stops_generation() {
        let document = with_schemas(json!({
            "Thing": {"type": "object", "properties": {"ratio": {"type": "number"}}},
        }));
        let config = Config {
            names: [("Thingg".to_owned(), "Item".to_owned())]
                .into_iter()
                .collect(),
            ..Config::default()
        };
        let mut ctx = Ctx::new();
        let normalized = normalize::normalize(document, &mut ctx)?;
        let parsed = doc_parse::document(normalized, &mut ctx);
        let resolved = resolve::resolve(parsed, &mut ctx);
        let shapes = shape::classify(&resolved, crate::config::IntegerWidth::Wide, &mut ctx);
        let error = build(&resolved, &shapes, &config, &mut ctx)
            .err()
            .ok_or_eyre("the test expects this operation to fail")?;
        assert_eq!(error.kind(), crate::RejectKind::UnsatisfiableConfig);
        assert!(error.detail().contains("`Thingg`"), "{error}");
        assert!(error.detail().contains("names"), "{error}");
    }

    /// Both spellings of the one grammar reach the same type.
    #[test_util::test]
    fn a_pointer_key_and_a_name_key_reach_the_same_type() {
        let document = with_schemas(json!({
            "Thing": {"type": "object", "properties": {"name": {"type": "string"}}},
        }));
        for key in ["Thing", "/components/schemas/Thing"] {
            let config = Config {
                names: [(key.to_owned(), "Renamed".to_owned())]
                    .into_iter()
                    .collect(),
                ..Config::default()
            };
            let (contracts, _) = contracts_of(document.clone(), &config)?;
            assert!(
                contracts
                    .types()
                    .iter()
                    .any(|it| it.rust_name().as_str() == "Renamed"),
                "key `{key}` did not rename the type"
            );
        }
    }

    #[test_util::test]
    fn a_crate_wide_derive_a_type_cannot_have_is_skipped_and_reported() {
        let config = Config {
            derives: [crate::config::Derive::Eq].into_iter().collect(),
            ..Config::default()
        };
        let (contracts, diagnostics) = contracts_of(
            with_schemas(json!({
                "Exact": {"type": "object", "properties": {"name": {"type": "string"}}},
                "Fuzzy": {"type": "object", "properties": {"ratio": {"type": "number"}}},
            })),
            &config,
        )?;
        assert!(
            named(&contracts, "Exact")?
                .derives()
                .contains(&crate::config::Derive::Eq)
        );
        // Nor does it leave behind the `PartialEq` that `Eq` would have needed.
        assert_eq!(
            named(&contracts, "Fuzzy")?.derives(),
            [crate::config::Derive::Clone, crate::config::Derive::Debug]
        );
        assert!(
            diagnostics
                .iter()
                .any(|d| d.class() == crate::BreakageClass::UnsatisfiableDerive)
        );
    }

    /// Every type derives `Clone` and `Debug`, so asking for them is never unsatisfiable.
    #[test_util::test]
    fn asking_for_a_base_derive_is_always_satisfied() {
        let document = with_schemas(json!({
            "Path": {"type": "string"},
            "Pet": {"type": "object", "required": ["name"], "properties": {
                "name": {"type": "string"}
            }},
            "Choice": {"type": "string", "enum": ["a", "b"]},
        }));

        // Asked of every type, the base derives raise nothing, while `Default` on an enum is
        // still a real finding.
        let crate_wide = Config {
            derives: [Derive::Clone, Derive::Debug, Derive::Default]
                .into_iter()
                .collect(),
            ..Config::default()
        };
        let (contracts, diagnostics) = contracts_of(document.clone(), &crate_wide)?;
        let unsatisfiable: Vec<_> = diagnostics
            .iter()
            .filter(|d| d.class() == crate::BreakageClass::UnsatisfiableDerive)
            .collect();
        assert_eq!(unsatisfiable.len(), 1, "{unsatisfiable:?}");
        assert!(
            unsatisfiable[0].detail().contains("`Default`"),
            "{unsatisfiable:?}"
        );
        assert!(
            named(&contracts, "Choice")?
                .derives()
                .contains(&Derive::Clone)
        );

        // Asked of one type by name, they are accepted rather than rejecting the document.
        let by_name = Config {
            type_derives: [("Pet".to_owned(), [Derive::Clone, Derive::Debug].into())].into(),
            ..Config::default()
        };
        let (contracts, diagnostics) = contracts_of(document, &by_name)?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let pet = named(&contracts, "Pet")?.derives();
        assert!(pet.contains(&Derive::Clone) && pet.contains(&Derive::Debug));
    }

    /// The two lists add up, a derive brings the ones it needs, and one asked of a type by name
    /// also lands on what the type holds, and on nothing that the type derives without.
    #[test_util::test]
    fn a_configured_derive_comes_with_everything_it_does_not_compile_without() {
        let document = with_schemas(json!({
            "Order": {"type": "object", "properties": {"pet": {"$ref": "#/components/schemas/Pet"}}},
            "Pet": {"type": "object", "properties": {"kind": {"$ref": "#/components/schemas/Kind"}}},
            "Kind": {"type": "string", "enum": ["cat", "dog"]},
            "Tags": {"type": "object", "additionalProperties": {"type": "string"}},
        }));
        let of = |everywhere: &[Derive], name: &str, by_name: &[Derive]| {
            let config = Config {
                derives: everywhere.iter().copied().collect(),
                type_derives: [(name.to_owned(), by_name.iter().copied().collect())].into(),
                ..Config::default()
            };
            let (contracts, diagnostics) = contracts_of(document.clone(), &config)?;
            assert!(diagnostics.is_empty(), "{diagnostics:?}");
            let added = |name: &str| -> eyre::Result<String> {
                let derives = named(&contracts, name)?.derives().iter();
                let added =
                    derives.filter(|derive| !matches!(derive, Derive::Clone | Derive::Debug));
                Ok(added
                    .map(|derive| derive.name())
                    .collect::<Vec<_>>()
                    .join(" "))
            };
            Ok::<_, eyre::Report>([added("Order")?, added("Pet")?, added("Kind")?])
        };
        assert_eq!(
            of(&[Derive::PartialEq], "Order", &[Derive::Hash])?,
            ["PartialEq Hash", "PartialEq Hash", "PartialEq Hash"]
        );
        assert_eq!(
            of(&[], "Pet", &[Derive::Ord])?,
            [
                "",
                "PartialEq Eq PartialOrd Ord",
                "PartialEq Eq PartialOrd Ord"
            ]
        );
        // An `Option` has a default whatever is in it.
        assert_eq!(of(&[], "Order", &[Derive::Default])?, ["Default", "", ""]);
        // An alias has the derives of what it names, here a standard map.
        assert_eq!(of(&[], "Tags", &[Derive::Eq])?, ["", "", ""]);
    }

    /// Only an object that the description leaves open has undeclared members to decide about.
    #[test_util::test]
    fn an_unknown_field_policy_that_cannot_apply_stops_generation() {
        let object = |member: &str| {
            json!({"type": "object", "required": [member, "at"], "properties": {
                member: {"type": "string"}, "at": {"type": "string"},
            }})
        };
        let branches = json!([
            {"$ref": "#/components/schemas/Card"},
            {"$ref": "#/components/schemas/Cash"},
        ]);
        let mut closed = object("number");
        closed["additionalProperties"] = json!(false);
        let beside_a_union = json!({
            "type": "object", "properties": {"id": {"type": "string"}}, "anyOf": branches,
        });
        let document = with_schemas(json!({
            "Card": object("number"),
            "Cash": object("amount"),
            "Closed": closed,
            "Order": beside_a_union,
            "Payment": {"oneOf": branches},
            "State": {"type": "string", "enum": ["on", "off"]},
            "Tags": {"type": "object", "additionalProperties": {"$ref": "#/components/schemas/Card"}},
        }));
        let refused = |name: &str| {
            let config = Config {
                type_unknown_fields: [(name.to_owned(), crate::config::UnknownFields::Capture)]
                    .into(),
                ..Config::default()
            };
            contracts_of(document.clone(), &config)
                .err()
                .map(|error| error.to_string())
        };
        assert_eq!(refused("Card"), None);
        for (name, end) in [
            ("Closed", "the description leaves open"),
            ("Order", "the description leaves open"),
            ("Payment", "name its objects instead: `Card`, `Cash`"),
            ("State", "the description leaves open"),
            ("Tags", "the description leaves open"),
        ] {
            let why = refused(name).unwrap_or_default();
            assert!(why.contains(&format!("names `{name}`")), "{name}: {why}");
            assert!(why.ends_with(end), "{name}: {why}");
        }
    }

    #[test_util::test]
    fn default_is_configurable_and_propagates_only_through_defaultable_members() {
        let config = Config {
            derives: [crate::config::Derive::Default].into_iter().collect(),
            ..Config::default()
        };
        let (contracts, _) = contracts_of(
            with_schemas(json!({
                "Leaf": {"type": "object", "properties": {"name": {"type": "string"}}},
                "Choice": {"type": "string", "enum": ["a", "b"]},
                "Good": {"type": "object", "properties": {
                    "leaf": {"$ref": "#/components/schemas/Leaf"}
                }},
                // Required, because an optional member is an `Option`, and an `Option` has a
                // default whatever it holds.
                "Blocked": {"type": "object", "required": ["choice"], "properties": {
                    "choice": {"$ref": "#/components/schemas/Choice"}
                }},
                "Address": {"type": "string", "format": "ip"},
                "BlockedAddress": {"type": "object", "required": ["address"], "properties": {
                    "address": {"$ref": "#/components/schemas/Address"}
                }},
                "Relaxed": {"type": "object", "properties": {
                    "choice": {"$ref": "#/components/schemas/Choice"},
                    "addresses": {"type": "array", "items": {"$ref": "#/components/schemas/Address"}}
                }},
            })),
            &config,
        )?;

        for name in ["Leaf", "Good", "Relaxed"] {
            assert!(
                named(&contracts, name)?
                    .derives()
                    .contains(&crate::config::Derive::Default),
                "{name} should carry `Default`"
            );
        }
        for name in ["Choice", "Blocked", "Address", "BlockedAddress"] {
            assert!(
                !named(&contracts, name)?
                    .derives()
                    .contains(&crate::config::Derive::Default),
                "{name} cannot carry `Default`"
            );
        }
    }

    #[test_util::test]
    fn a_component_becomes_a_struct_named_after_itself() {
        let (contracts, diagnostics) = contracts_of(
            with_schemas(json!({
                "Pet": {
                    "type": "object",
                    "required": ["name"],
                    "properties": {
                        "name": {"type": "string"},
                        "tag": {"type": "string"},
                    },
                },
            })),
            &Config::default(),
        )?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(type_names(&contracts), ["Pet"]);
        let ContractKind::Struct { fields } = named(&contracts, "Pet")?.kind() else {
            panic!("expected a struct");
        };
        assert_eq!(fields.len(), 2);
        assert_eq!(fields[0].wire_name, "name");
        assert_eq!(fields[0].rust_name.as_str(), "name");
    }

    /// A union whose branches are written inline with a `title` each, as a schema exported from
    /// Rust writes its variants.
    ///
    /// `detail` names a second member each, so the branches are structs rather than the keys of
    /// a keyed union, and differs per union so that no two unions share a branch.
    fn titled_branches(first: &str, second: &str, detail: &str) -> Value {
        json!({"oneOf": [
            {"title": first, "type": "object", "required": ["url"],
             "properties": {"url": {"type": "string"}, detail: {"type": "string"}}},
            {"title": second, "type": "object", "required": ["fileId"],
             "properties": {"fileId": {"type": "integer"}, detail: {"type": "string"}}},
        ]})
    }

    /// An inline branch is named after its title rather than its position, so reordering the
    /// branches does not rename them.
    #[test_util::test]
    fn an_inline_schema_is_named_by_its_title() {
        let (contracts, diagnostics) = contracts_of(
            with_schemas(
                json!({"ImageSource": titled_branches("UrlUserInput", "FileIdUserInput", "detail")}),
            ),
            &Config::default(),
        )?;
        let names = type_names(&contracts);
        assert!(names.contains(&"UrlUserInput"), "{names:?}");
        assert!(names.contains(&"FileIdUserInput"), "{names:?}");
        assert!(!names.contains(&"ImageSource0"), "{names:?}");
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    /// A title is not used where it would mislead or guess: one that takes a component's name,
    /// which is reported, and silently a shared one, a prose one, a lowercase label, or one that
    /// repeats its member.
    #[test_util::test]
    fn a_title_that_is_not_a_unique_name_keeps_the_positional_name() {
        let (contracts, diagnostics) = contracts_of(
            with_schemas(json!({
                // Taken by a component, which wins whichever is lowered first.
                "Clash": titled_branches("Taken", "Fine", "clash"),
                "Taken": {"type": "object", "properties": {"a": {"type": "string"}}},
                // Shared by two shapes, so it names neither.
                "SharedOne": titled_branches("Shared", "OnlyOne", "one"),
                "SharedTwo": titled_branches("Shared", "OnlyTwo", "two"),
                // Two spellings of one name are one title, whichever is lowered first.
                "Spelling": titled_branches("FooBar", "Foo_Bar", "spelling"),
                // Prose, and a title that repeats its member's name.
                "Labels": {"type": "object", "properties": {
                    "prose": {"title": "A Prose Title", "type": "object",
                              "properties": {"b": {"type": "string"}}},
                    "member": {"title": "Member", "type": "object",
                               "properties": {"c": {"type": "string"}}},
                    "spelled": {"title": "SPELLED_", "type": "object",
                                "properties": {"d": {"type": "string"}}},
                    "label": {"title": "int64", "type": "object",
                              "properties": {"e": {"type": "string"}}},
                }},
            })),
            &Config::default(),
        )?;
        let names = type_names(&contracts);
        for expected in [
            "Clash0",
            "Fine",
            "SharedOne0",
            "SharedTwo0",
            "OnlyOne",
            "OnlyTwo",
        ] {
            assert!(names.contains(&expected), "{expected}: {names:?}");
        }
        assert!(names.contains(&"LabelsProse"), "{names:?}");
        assert!(names.contains(&"LabelsMember"), "{names:?}");
        // A repeat in another case is still a repeat, and a lowercase title is a label.
        assert!(names.contains(&"LabelsSpelled"), "{names:?}");
        assert!(names.contains(&"LabelsLabel"), "{names:?}");
        assert!(!names.contains(&"Shared"), "{names:?}");
        assert!(names.contains(&"Spelling0"), "{names:?}");
        assert!(names.contains(&"Spelling1"), "{names:?}");
        assert!(!names.contains(&"FooBar"), "{names:?}");
        // Only the title that would take a component's name is a finding.
        let titled: Vec<_> = diagnostics
            .iter()
            .filter(|found| found.detail().contains("title asks for"))
            .collect();
        assert_eq!(titled.len(), 1, "{diagnostics:?}");
        assert_eq!(
            titled[0].location().to_string(),
            "/components/schemas/Clash/oneOf/0"
        );
    }

    /// A body sent as multipart and as JSON, beside two alike responses that merge into one type
    /// and a union whose tag-only branches become unit variants: both renumber every type after
    /// them, the multipart form included.
    #[test_util::test]
    fn a_multipart_form_keeps_its_ordinary_type_through_renumbering() {
        let reply = json!({"200": {"description": "done", "content": {"application/json": {"schema": {
            "type": "object", "properties": {"id": {"type": "string"}},
        }}}}});
        let tag_only = |title: &str, tag: &str| {
            json!({"title": title, "type": "object", "required": ["type"], "properties": {
                "type": {"enum": [tag], "type": "string"},
            }})
        };
        let document = json!({
            "openapi": "3.1.0",
            "paths": {
                "/files": {"post": {
                    "operationId": "createFile",
                    "requestBody": {"content": {
                        "application/json": {"schema": {"$ref": "#/components/schemas/Attachment"}},
                        "multipart/form-data": {"schema": {"$ref": "#/components/schemas/Attachment"}},
                    }},
                    "responses": reply.clone(),
                }},
                "/notes": {"post": {"operationId": "createNote", "responses": reply}},
            },
            "components": {"schemas": {
                "Attachment": {"type": "object", "properties": {
                    "file": {"type": "string", "contentMediaType": "application/octet-stream"},
                }},
                "Kind": {"oneOf": [tag_only("AKind", "a"), tag_only("BKind", "b")]},
            }},
        });
        let (contracts, _) = contracts_of(document, &Config::default())?;
        let ordinary = index_of(&contracts, "Attachment")?;
        let form = index_of(&contracts, "AttachmentMultipart")?;
        // A multipart body naming the ordinary type sends the form, and the form still counts as
        // the type the document declared.
        assert_eq!(
            contracts.multipart_form(&TypeRef::Named(ordinary)),
            TypeRef::Named(form)
        );
        assert_eq!(contracts.declared_form(form), ordinary);
    }

    /// A multipart form nothing sends, lowered from an unused `requestBodies` entry, does not
    /// excuse the response type from a derive the configuration names.
    #[test_util::test]
    fn a_named_derive_an_unsent_multipart_form_takes_still_stops_generation() {
        let config = Config {
            type_derives: [(
                "Attachment".to_owned(),
                [
                    Derive::PartialEq,
                    Derive::Eq,
                    Derive::PartialOrd,
                    Derive::Ord,
                ]
                .into_iter()
                .collect(),
            )]
            .into_iter()
            .collect(),
            ..Config::default()
        };
        let attachment = json!({"$ref": "#/components/schemas/Attachment"});
        let document = json!({
            "openapi": "3.1.0",
            "paths": {"/attachments": {"get": {
                "operationId": "getAttachment",
                "responses": {"200": {"description": "ok", "content": {"application/json": {
                    "schema": attachment,
                }}}},
            }}},
            "components": {
                "schemas": {
                    "Attachment": {"type": "object", "properties": {
                        "file": {"type": "string", "contentMediaType": "application/octet-stream"},
                    }},
                },
                "requestBodies": {"Unused": {"content": {"multipart/form-data": {
                    "schema": attachment,
                }}}},
            },
        });
        let mut ctx = Ctx::new();
        let normalized = normalize::normalize(document, &mut ctx)?;
        let parsed = doc_parse::document(normalized, &mut ctx);
        let resolved = resolve::resolve(parsed, &mut ctx);
        let shapes = shape::classify(&resolved, crate::config::IntegerWidth::Wide, &mut ctx);
        let error = build(&resolved, &shapes, &config, &mut ctx)
            .err()
            .ok_or_eyre("a derive nothing can take should stop generation")?;
        assert_eq!(error.kind(), crate::RejectKind::UnsatisfiableConfig);
    }

    /// The type only responses reach, beside the multipart form a request sends, is the read
    /// form of that request type: a derive named for the schema that its capture map rules out is
    /// left off there and reported, and the form still takes it.
    #[test_util::test]
    fn a_named_derive_the_read_form_cannot_take_stays_on_the_multipart_form() {
        let config = Config {
            type_derives: [(
                "Attachment".to_owned(),
                [
                    Derive::PartialEq,
                    Derive::Eq,
                    Derive::PartialOrd,
                    Derive::Ord,
                ]
                .into_iter()
                .collect(),
            )]
            .into_iter()
            .collect(),
            ..Config::default()
        };
        let document = json!({
            "openapi": "3.1.0",
            "paths": {"/attachments": {"post": {
                "operationId": "attach",
                "requestBody": {"content": {"multipart/form-data": {"schema": {"$ref": "#/components/schemas/Attachment"}}}},
                "responses": {"200": {"description": "ok", "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Attachment"}}}}},
            }}},
            "components": {"schemas": {
                "Attachment": {"type": "object", "properties": {
                    "file": {"type": "string", "contentMediaType": "application/octet-stream"},
                }},
            }},
        });
        let (contracts, diagnostics) = contracts_of(document, &config)?;
        let ordinary = named(&contracts, "Attachment")?;
        assert_eq!(ordinary.form(), super::Form::Lenient { strict: None });
        assert!(!ordinary.derives().contains(&Derive::Ord));
        assert!(
            named(&contracts, "AttachmentMultipart")?
                .derives()
                .contains(&Derive::Ord)
        );
        assert!(
            diagnostics.iter().any(|found| {
                found.class() == crate::BreakageClass::UnsatisfiableDerive
                    && found.detail().contains("kept on the form a request sends")
            }),
            "{diagnostics:?}"
        );
    }
}

//! Classification: schemas become one closed set of shapes.
//!
//! Every payload shape reachable from the API surface is classified exactly once, into an enum
//! small enough to reason about. This is where narrowness pays: the engine recognizes the shapes
//! real OpenAPI documents produce, and anything outside that set degrades to
//! [`Shape::Any`] — `serde_json::Value` — with a diagnostic, rather than growing machinery for a
//! construct nothing uses. There is no general fallback path, because generating `Value` loudly
//! *is* the designed behaviour.
//!
//! # Identity, and why a shape is keyed by a set of schemas
//!
//! A [`ShapeKey`] is the set of schemas whose constraints all have to hold. That one decision
//! carries three things that would otherwise each need their own mechanism:
//!
//! * **`$ref` is transparent.** `Foo: {$ref: Bar}` yields the same key as `Bar`, so a reference
//!   position uses the type the target names instead of a copy of it — without a `Reference` arm
//!   for every reader to remember to follow.
//! * **`allOf` is a merge, not an inheritance relation.** `{allOf: [{$ref: Base}, {…}]}` yields
//!   the key `{Base, …}`, and classifying that key merges both. 2020-12's rule that keywords
//!   beside a `$ref` also apply falls out of the same expansion.
//!   The one exception is a base whose own `oneOf` or `anyOf` lists the subtype back, which a
//!   merge would fold into the subtype it names; [`inheritance`] reads that family instead.
//! * **Cycles cost nothing.** A key is a value, so a schema that refers to itself produces a key
//!   that has already been classified, and the walk stops without a visited set to maintain.
//!
//! Annotations deliberately do **not** make a schema part of a key: `{$ref: Pet, description: …}`
//! is by far the most common reference form in the corpus, and if a description forced a merge,
//! every one of those would become a distinct anonymous type instead of a reference to `Pet`.
//! Documentation is read at the position that carries it and travels with the field.
//!
//! Two keys are not a set of schemas alone, because no schema states what they stand for on its
//! own, and it still needs a key to be named and settled by.
//! [`ShapeKey::branches`] is the union a set of schemas declares, apart from the members declared
//! beside it, which a struct holding those members flattens as a type of its own.
//! Whether `null` is a value ([`null`]) is a part of the key too: a nullable schema is an `Option` of
//! what the same schemas are without it.

mod admit;
mod classify;
mod discriminate;
mod fit;
mod inheritance;
mod listed;
mod merge;
mod null;
mod roots;
mod trail;

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::diag::{Ctx, Diagnostic, JsonPointer};
use crate::doc::Direction;
use crate::resolve::ResolvedDocument;
use crate::schema::{Schema, SchemaId};

pub(crate) use fit::Fit;
use null::Null;
pub(crate) use roots::{Root, RootKind};
pub(crate) use trail::Trail;

/// The largest fixed-length array progeny emits.
///
/// `[T; N]` is a distinct type per length, and serde's own array impls stop being free above the
/// small sizes; past this a longer `minItems == maxItems` array is a `Vec`, which accepts a
/// superset — the sound direction.
const MAX_FIXED_ARRAY: u32 = 32;

/// The most `prefixItems` positions progeny generates a tuple for.
///
/// serde and the lenient decoder implement tuples up to 16 elements, and a longer prefix is
/// arbitrary JSON rather than a type that does not compile.
const MAX_TUPLE: usize = 16;

/// The set of schemas a shape is the classification of.
///
/// Sorted and deduplicated, so that two documents writing the same `allOf` in different orders
/// produce one key and therefore one type.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct ShapeKey {
    parts: Vec<Part>,
    /// Whether the key stands for only the `oneOf`/`anyOf` its schemas declare, without the
    /// members they declare beside it.
    ///
    /// No schema in the document states that union on its own, but a struct holding those members
    /// flattens it as a type of its own, which has to be named and settled like any other.
    branches: bool,
    /// Whether `null` is a value of the schemas, which their type spells as an `Option`.
    null: Null,
}

/// One schema of a key, and how much of it applies to the value.
///
/// Ordered by schema first, so a key's parts stay in document order whatever each one's reading,
/// and its anchor and the annotations its view reads first do not depend on the readings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Part {
    id: SchemaId,
    reading: Reading,
}

/// How much of a part's schema applies to the value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Reading {
    /// Every keyword the schema writes.
    Full,
    /// The schema as the base a subtype extends through `allOf`, which [`inheritance`] recognizes.
    ///
    /// Its own members and constraints apply, and the `oneOf`/`anyOf` and `discriminator` that
    /// dispatch to its subtypes do not, because the value is one of those subtypes already.
    InheritedBase,
    /// The schema as one that says "this other schema, or `null`" in its `oneOf`/`anyOf`.
    ///
    /// The other schema's parts are in the key themselves and `null` is a part of the key of its
    /// own, so the union has nothing left to say, and every other keyword applies.
    BesideNull,
}

impl Part {
    /// Every keyword of the schema at `id`.
    fn full(id: SchemaId) -> Self {
        Self {
            id,
            reading: Reading::Full,
        }
    }

    /// The schema at `id` as an inheritance base folded into its subtype.
    fn inherited_base(id: SchemaId) -> Self {
        Self {
            id,
            reading: Reading::InheritedBase,
        }
    }

    /// The schema at `id` without the union that says what it is beside `null`.
    fn beside_null(id: SchemaId) -> Self {
        Self {
            id,
            reading: Reading::BesideNull,
        }
    }

    /// The schema this part reads.
    pub(crate) fn id(self) -> SchemaId {
        self.id
    }

    /// Whether the schema's `oneOf` and `anyOf` apply to the value.
    ///
    /// They do except for an inheritance base, whose union names the subtype that folded it in, and
    /// for a schema whose one branch beside `null` is in the key itself.
    pub(crate) fn dispatches(self) -> bool {
        match self.reading {
            Reading::Full => true,
            Reading::InheritedBase | Reading::BesideNull => false,
        }
    }
}

impl ShapeKey {
    /// The key of these parts, sorted and deduplicated.
    ///
    /// A schema read in full and as an inheritance base is read in full, which says everything the
    /// projection does and more.
    fn new(mut parts: Vec<Part>, null: Null) -> Self {
        parts.sort_unstable();
        parts.dedup();
        let full: BTreeSet<SchemaId> = parts
            .iter()
            .filter(|part| part.reading == Reading::Full)
            .map(|part| part.id)
            .collect();
        parts.retain(|part| part.reading == Reading::Full || !full.contains(&part.id));
        Self {
            parts,
            branches: false,
            null,
        }
    }

    /// The schema that gives this shape its address: the first part, in id order.
    ///
    /// Ids are assigned in document order, so this is the earliest-written schema of the set — a
    /// deterministic choice that does not depend on which position reached the key first.
    pub(crate) fn anchor(&self) -> Option<SchemaId> {
        self.parts.first().map(|part| part.id)
    }

    pub(crate) fn parts(&self) -> &[Part] {
        &self.parts
    }

    /// The key of everything these schemas declare, where this one stands for their union alone.
    pub(crate) fn whole(&self) -> Self {
        Self {
            branches: false,
            ..self.clone()
        }
    }

    /// The key of the `oneOf`/`anyOf` these schemas declare, apart from their own members.
    pub(crate) fn branches(&self) -> Self {
        Self {
            branches: true,
            ..self.clone()
        }
    }

    /// The key of what these schemas admit apart from `null`, if they admit anything else.
    fn apart(&self) -> Option<Self> {
        (self.null != Null::Only).then(|| self.with(Null::Never))
    }

    /// The key of the same schemas with another answer to whether `null` is a value.
    fn with(&self, null: Null) -> Self {
        Self {
            null,
            ..self.clone()
        }
    }

    /// Whether `null` is a value of these schemas.
    fn admits_null(&self) -> bool {
        self.null != Null::Never
    }

    /// Whether this key stands for a union apart from the members declared beside it.
    pub(crate) fn is_branches(&self) -> bool {
        self.branches
    }
}

/// The strings a string enum names, and whether the document admits any other string too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StringEnum {
    pub(crate) values: Vec<String>,
    /// The document admits any other string beside the values it names, as
    /// `anyOf: [{enum: [small, large]}, {type: string}]` does, so an unlisted value is one it
    /// allows rather than drift.
    pub(crate) any_other: bool,
}

impl StringEnum {
    /// The values a document lists and nothing else.
    pub(crate) fn listed(values: Vec<String>) -> Self {
        Self {
            values,
            any_other: false,
        }
    }
}

/// What one schema is, as far as the type layer is concerned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Shape {
    /// `type: "null"`, which is a type with one value.
    Null,
    Scalar(Scalar),
    /// A string whose `format` progeny gives a type of its own.
    Format(Format),
    /// An `enum` or `const` of strings: a fieldless enum, and the serde path with no buffering.
    StringEnum(StringEnum),
    Struct(Struct),
    /// An object with no declared property names.
    Map {
        value: Option<ShapeKey>,
    },
    Array {
        item: Option<ShapeKey>,
    },
    /// `prefixItems`: fixed positions, each with its own type.
    ///
    /// Always fixed-arity: a prefix followed by an `items` that admits values is degraded by the
    /// classifier, because instances could then be longer than the prefix and no fixed-arity Rust
    /// tuple accepts that. A `rest` field once carried that tail here, and nothing ever lowered
    /// it — the arity claim lives in the classifier now, not in a field renderers must remember
    /// to read.
    Tuple {
        items: Vec<ShapeKey>,
    },
    /// `minItems == maxItems` over a uniform element type.
    FixedArray {
        item: ShapeKey,
        len: u32,
    },
    Union(Union),
    /// serde's externally tagged enum: a listed string, or an object whose one member's key
    /// names the variant and whose value is its payload.
    Keyed(Keyed),
    /// A shape that also admits `null`.
    Optional(ShapeKey),
    /// A shape that is exactly another one.
    ///
    /// Produced by a union with a single branch, and by the nullable-emulation pattern once the
    /// `null` branch has been peeled off. A named position holding one of these renders as a type
    /// alias, which is why it is a shape rather than something the lowering has to invent.
    Alias(ShapeKey),
    /// The degradation target: `serde_json::Value`, which holds anything a document can say.
    Any,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scalar {
    Bool,
    /// Signedness comes from the bounds, and width only from a `format` the configuration asks
    /// to follow.
    ///
    /// 21% of the corpus's integers carry a bound, which looks like an argument for narrowing —
    /// but a width chosen from `maximum` is a forward-compatibility hazard, not an optimization:
    /// it costs nothing to store an `i64`, and a vendor raising a documented ceiling would turn
    /// previously-valid responses into deserialization failures. `minimum >= 0` is different in
    /// kind: it says the value has no sign, which a vendor cannot widen without a breaking change.
    /// A `format` is different again: it names the width, and the configuration decides whether
    /// the generated type follows it.
    Integer(IntType),
    Number,
    String,
}

/// A Rust integer type, by width and sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum IntType {
    I8,
    I16,
    I32,
    I64,
    U8,
    U16,
    U32,
    U64,
}

impl IntType {
    /// The type an integer has when no `format` sizes it: its sign from the bounds, at 64 bits.
    pub(crate) fn wide(signed: bool) -> Self {
        if signed { Self::I64 } else { Self::U64 }
    }

    /// The Rust spelling.
    pub(crate) fn rust(self) -> &'static str {
        match self {
            Self::I8 => "i8",
            Self::I16 => "i16",
            Self::I32 => "i32",
            Self::I64 => "i64",
            Self::U8 => "u8",
            Self::U16 => "u16",
            Self::U32 => "u32",
            Self::U64 => "u64",
        }
    }

    /// The OpenAPI `format` that names this width.
    pub(crate) fn format(self) -> &'static str {
        match self {
            Self::I8 => "int8",
            Self::I16 => "int16",
            Self::I32 => "int32",
            Self::I64 => "int64",
            Self::U8 => "uint8",
            Self::U16 => "uint16",
            Self::U32 => "uint32",
            Self::U64 => "uint64",
        }
    }

    /// The smallest and largest values the type holds.
    pub(crate) fn range(self) -> (i128, i128) {
        match self {
            Self::I8 => (i8::MIN.into(), i8::MAX.into()),
            Self::I16 => (i16::MIN.into(), i16::MAX.into()),
            Self::I32 => (i32::MIN.into(), i32::MAX.into()),
            Self::I64 => (i64::MIN.into(), i64::MAX.into()),
            Self::U8 => (0, u8::MAX.into()),
            Self::U16 => (0, u16::MAX.into()),
            Self::U32 => (0, u32::MAX.into()),
            Self::U64 => (0, u64::MAX.into()),
        }
    }

    /// The type an integer `format` names, where it names one: `int8` to `int64`, `uint8` to
    /// `uint64`, and `uint`, which is `uint64`.
    pub(crate) fn of_format(format: &str) -> Option<Self> {
        Some(match format {
            "int8" => Self::I8,
            "int16" => Self::I16,
            "int32" => Self::I32,
            "int64" => Self::I64,
            "uint8" => Self::U8,
            "uint16" => Self::U16,
            "uint32" => Self::U32,
            "uint64" | "uint" => Self::U64,
            _ => return None,
        })
    }
}

/// The string formats progeny gives a type other than `String`.
///
/// Closed and short on purpose. Every other `format` — `uri`, `email`, `hostname` — maps to
/// `String` in v1, so recognizing it would add a variant that changes nothing. `format` is an
/// annotation rather than an assertion, and the model keeps the spelling either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Format {
    DateTime,
    Date,
    Time,
    Uuid,
    Ip,
    Ipv4,
    Ipv6,
    /// `contentEncoding: base64`, or 3.0's `format: byte`.
    Base64,
    /// `contentMediaType: application/octet-stream`, or 3.0's `format: binary`.
    Binary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Struct {
    pub(crate) fields: Vec<Field>,
    /// What a property the document did not name may be.
    pub(crate) extra: Extra,
    /// The union declared beside the fields, which holds every member they do not name.
    ///
    /// `{properties: P, anyOf: [A, B]}` is `P` and one of `A` or `B`, so the fields read `P`'s
    /// members and the union reads the rest.
    /// Set only where no branch names a member of `P`, so each member has exactly one reader, and
    /// [`Struct::extra`] is then [`Extra::Open`].
    pub(crate) flattened: Option<ShapeKey>,
}

/// The policy for properties the schema does not name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Extra {
    /// `additionalProperties` absent: anything may appear, and the document does not say what.
    Open,
    /// `additionalProperties: false`.
    Denied,
    /// `additionalProperties: <schema>`, or a uniform `patternProperties`.
    Typed(ShapeKey),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Field {
    /// The property name, exactly as it appears on the wire.
    pub(crate) wire: String,
    /// The schemas that declare the property, one for each merged schema that lists it.
    pub(crate) declared: Vec<SchemaId>,
    pub(crate) shape: ShapeKey,
    pub(crate) required: Required,
    pub(crate) docs: Docs,
    pub(crate) read_only: bool,
    pub(crate) write_only: bool,
}

/// Which payloads have to carry a member that a schema declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Required {
    Never,
    /// Those that travel one way, which is what OpenAPI makes of `required` for a `readOnly` or a
    /// `writeOnly` member.
    In(Direction),
    Always,
}

/// One branch of a union, with the name the document suggests for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Variant {
    pub(crate) shape: ShapeKey,
    /// The value this variant's tag property takes, for a union that carries its tag internally.
    ///
    /// Set exactly when the enclosing [`Union::tag`] is set. It comes from the discriminator's
    /// explicit mapping where there is one and from the variant's component name otherwise, which
    /// is the resolution order OpenAPI defines.
    pub(crate) tag: Option<String>,
    /// Other values of the tag property that name this variant too, which the union reads and
    /// never writes in place of [`Variant::tag`].
    ///
    /// Set where one branch lists several spellings of its own name, as `tool_search_tool_bm25`
    /// beside `tool_search_tool_bm25_20251119`, and where a discriminator's mapping names one
    /// branch under several values, as `ACTIVE` and `PENDING`.
    pub(crate) aliases: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Union {
    pub(crate) variants: Vec<Variant>,
    /// The property that says which variant a payload is, for a union progeny dispatches by tag.
    ///
    /// `None` is the common case and means the variants are told apart by their shape. A union is
    /// only tagged when structural matching would be *unsound* — see [`super::discriminate`] —
    /// because a tag has a cost either way: consuming it costs the variant types the property
    /// itself, and carrying it costs every variant a member the builder of a value must fill in.
    /// Paying either when the shapes already distinguish the variants would be a loss for nothing.
    pub(crate) tag: Option<Tag>,
}

impl Union {
    /// The position of the variant a tagged payload is, from its tag member: `None` for the member
    /// being absent, and otherwise its value.
    ///
    /// A missing or `null` member is the variant [`Tag::absent`] or [`Tag::null`] names, a string
    /// is the first variant whose tag or alias it is, and any other value names no variant.
    pub(crate) fn tagged_position(&self, member: Option<&Value>) -> Option<usize> {
        let tag = self.tag.as_ref()?;
        match member {
            None => tag.absent,
            Some(Value::Null) => tag.null,
            Some(Value::String(named)) => self
                .variants
                .iter()
                .position(|variant| variant.spells(named)),
            Some(_) => None,
        }
    }

    /// Every variant a tagged payload may be, in the order they are tried.
    ///
    /// The one [`Union::tagged_position`] finds, and, where the tag is [`Tag::shared`], each
    /// later variant that lists the same spelling.
    pub(crate) fn tagged_positions(&self, member: Option<&Value>) -> Vec<usize> {
        let Some(first) = self.tagged_position(member) else {
            return Vec::new();
        };
        match member {
            Some(Value::String(named)) if self.tag.as_ref().is_some_and(|tag| tag.shared) => self
                .variants
                .iter()
                .enumerate()
                .skip(first)
                .filter(|(_, variant)| variant.spells(named))
                .map(|(position, _)| position)
                .collect(),
            _ => vec![first],
        }
    }
}

impl Variant {
    /// Whether a tag spelled `named` names this variant, as its tag or one of its aliases.
    fn spells(&self, named: &str) -> bool {
        self.tag.as_deref() == Some(named) || self.aliases.iter().any(|alias| alias == named)
    }
}

/// A union whose branches are listed strings and single-member objects, each named on the wire.
///
/// serde writes a Rust enum this way by default, and `schemars` exports it as such a union.
/// The string or the one key is the variant's name, so the variants need no shape to tell them
/// apart and no wrapper type to hold them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Keyed {
    pub(crate) variants: Vec<KeyedVariant>,
    /// Whether a last branch accepts any other string and any other object, which the open arm
    /// holds.
    pub(crate) open: bool,
}

/// One variant of a [`Keyed`] union, named by the string or key the wire carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KeyedVariant {
    /// The string, or the object's one key.
    pub(crate) name: String,
    /// The value under the key, or `None` for a variant written as its bare string.
    ///
    /// `{"custom": null}` has a payload of `null` and is not the string `"custom"`.
    pub(crate) payload: Option<ShapeKey>,
}

/// The tag of a union whose variants shape alone cannot tell apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Tag {
    /// The property the payload names its own variant in.
    pub(crate) property: String,
    pub(crate) style: TagStyle,
    /// The position of the one variant a payload without the tag property is.
    ///
    /// Set where exactly one branch leaves the property optional and every other branch requires
    /// it, so a payload that omits it can only be that branch.
    pub(crate) absent: Option<usize>,
    /// The position of the one variant a payload whose tag property is `null` is.
    ///
    /// Set where exactly one branch admits `null` there, for the same reason.
    pub(crate) null: Option<usize>,
    /// Whether several variants may list one value of the property.
    ///
    /// A payload is then the first of the variants listing its value whose type reads it, and the
    /// fallback where none does, which is sound only where [`classify`] has shown that no earlier
    /// such variant reads a later one's payloads.
    pub(crate) shared: bool,
    /// The branches no tag names, which a payload without the tag member is before any tag is
    /// read: those that are not objects, and closed objects that never carry the tag.
    ///
    /// Empty for a union whose objects all name themselves.
    /// A payload without the tag member is the first of these whose type reads it, and one with it
    /// is the variant its tag names.
    /// [`classify`] keeps these only where the generated type of each reads one kind of value no
    /// tagged object does, no earlier one takes the payloads of a later one of its kind, and no two
    /// of the objects read one payload, and [`admit`] types such a union only with a carried tag,
    /// scalar data in these and intact structs among them.
    pub(crate) kinds: Vec<ShapeKey>,
}

impl Tag {
    /// A tag every payload carries as one of the variants' listed values.
    pub(crate) fn consumed(property: impl Into<String>) -> Self {
        Self {
            property: property.into(),
            style: TagStyle::Consumed,
            absent: None,
            null: None,
            shared: false,
            kinds: Vec::new(),
        }
    }

    /// Whether some payload names its variant other than by the one value the union writes.
    ///
    /// Such a union has to leave the tag on its variants, because a union that consumes the tag
    /// writes it back as that one value, which would change an alias and fill in an absent tag.
    pub(crate) fn reads_more_than_it_writes(&self, union: &Union) -> bool {
        self.absent.is_some()
            || self.null.is_some()
            || union
                .variants
                .iter()
                .any(|variant| !variant.aliases.is_empty())
    }
}

/// Which side of a tagged union owns the tag property.
///
/// [`super::classify`] always proposes `Consumed`; [`super::discriminate`] settles the style,
/// because the choice turns on how the variant types are used elsewhere — a fact no single schema
/// knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TagStyle {
    /// The union owns the property: taken out of the payload before the variant type reads it,
    /// written by the union when serializing. The variant types do not declare it.
    Consumed,
    /// Every variant type declares the property and keeps it: the union reads it to pick a
    /// variant, then replays the whole payload — tag included — into that variant's type, and
    /// serializing writes the variant with the tag that names it.
    /// Settled when consuming would take the property off a type that carries it somewhere else
    /// on the wire, and when the union reads a tag it would not write back — an alias, or a
    /// missing or `null` tag — because only the variant can remember which of those it had.
    Carried,
}

/// What a schema says about itself, for the doc comments a renderer writes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Docs {
    pub(crate) title: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) deprecated: bool,
}

impl Docs {
    pub(crate) fn is_empty(&self) -> bool {
        self.title.is_none() && self.description.is_none() && !self.deprecated
    }
}

/// Every shape a document produces, and the positions that need names.
#[derive(Debug, Default)]
pub(crate) struct Shapes {
    by_key: BTreeMap<ShapeKey, Shape>,
    roots: Vec<Root>,
    /// Where each key's shape was written, for naming and diagnostics.
    addresses: BTreeMap<ShapeKey, JsonPointer>,
    /// [`merge::composed`]
    composed: BTreeMap<ShapeKey, SchemaId>,
    /// [`merge::beside_null`]
    beside_null: BTreeMap<SchemaId, SchemaId>,
}

impl Shapes {
    pub(crate) fn get(&self, key: &ShapeKey) -> Option<&Shape> {
        self.by_key.get(key)
    }

    pub(crate) fn roots(&self) -> &[Root] {
        &self.roots
    }

    /// The key of what a shape is apart from `null`: the one its `Option` holds, or `key` itself.
    pub(crate) fn payload<'a>(&'a self, key: &'a ShapeKey) -> &'a ShapeKey {
        match self.get(key) {
            Some(Shape::Optional(payload)) => payload,
            _ => key,
        }
    }

    pub(crate) fn address(&self, key: &ShapeKey) -> Option<&JsonPointer> {
        self.addresses.get(key)
    }

    /// Every key, in a deterministic order.
    pub(crate) fn keys(&self) -> impl Iterator<Item = &ShapeKey> {
        self.by_key.keys()
    }

    /// Every key and its shape, in a deterministic order.
    pub(crate) fn entries(&self) -> impl Iterator<Item = (&ShapeKey, &Shape)> {
        self.by_key.iter()
    }

    /// Add what a key classified as, with where its schema is written.
    fn insert(&mut self, resolved: &ResolvedDocument, key: ShapeKey, shape: Shape) {
        if let Some(id) = self.declared(&key) {
            self.addresses
                .insert(key.clone(), resolved.schemas().address(id).clone());
        }
        self.by_key.insert(key, shape);
    }

    /// The schema that declares a shape.
    fn declared(&self, key: &ShapeKey) -> Option<SchemaId> {
        let composed = self.composed.get(&key.with(Null::Never)).copied();
        composed.or_else(|| key.anchor())
    }

    /// What a shape's own schemas say about themselves, and those that only make it nullable, for
    /// the doc comments a renderer writes.
    pub(crate) fn docs(&self, resolved: &ResolvedDocument, key: &ShapeKey) -> Docs {
        let mut docs = merge::view(resolved, key).docs;
        let mut inner = self.declared(key);
        while let Some(&outer) = inner.and_then(|id| self.beside_null.get(&id)) {
            if let Schema::Object(object) = resolved.schema(outer) {
                docs.title = docs.title.or_else(|| object.title.clone());
                docs.description = docs.description.or_else(|| object.description.clone());
                docs.deprecated |= object.deprecated == Some(true);
            }
            inner = Some(outer);
        }
        docs
    }

    /// The schemas written as the branch beside `null`.
    pub(crate) fn beside_null(&self) -> impl Iterator<Item = SchemaId> {
        self.beside_null.keys().copied()
    }

    /// Replace what a key classified as.
    ///
    /// The one mutation classification allows after the fact, and it exists for the decisions
    /// only every shape together settles: [`discriminate`] can only tell whether a proposed tag is
    /// affordable once every shape is known, so the union it demotes was necessarily classified
    /// before the answer existed, and [`admit`] types a union only once that is settled.
    pub(crate) fn replace(&mut self, key: &ShapeKey, shape: Shape) {
        let slot = self.by_key.get_mut(key);
        // Not a tolerable miss: `replace` is how an unsound union is demoted, and a demotion
        // that silently missed leaves an untagged enum matching by declaration order — the
        // WildUnion failure. Every caller today iterates `entries()`, so the key exists; this
        // holds that reasoning against a future caller that derives the key instead.
        debug_assert!(
            slot.is_some(),
            "replacing a shape that was never classified"
        );
        if let Some(slot) = slot {
            *slot = shape;
        }
    }

    /// Drop a property from a struct, because the union above it now carries that property itself.
    ///
    /// A no-op on anything that is not a struct with that member, so a caller that has already
    /// stripped the property — a variant shared by two unions with the same tag — stays correct.
    pub(crate) fn strip_property(&mut self, key: &ShapeKey, wire: &str) {
        if let Some(Shape::Struct(structure)) = self.by_key.get_mut(key) {
            structure.fields.retain(|field| field.wire != wire);
        }
    }
}

/// Classify every shape the document's API surface reaches.
///
/// A union read by the kind of each payload and the tag its objects name themselves with is found
/// while the document is classified as if it were arbitrary JSON, so every other shape and tag is
/// settled without it.
/// The ones [`admit`] finds reading so changes nothing else are then typed in the settled graph,
/// with the scalar data they hold.
pub(crate) fn classify(
    resolved: &ResolvedDocument,
    integers: crate::config::IntegerWidth,
    ctx: &mut Ctx,
) -> Shapes {
    let mut discovered = discover(resolved, integers);
    // Every shape exists now, which is the earliest moment a proposed discriminator tag can be
    // priced: what it costs is a property off each variant type, and whether that is affordable
    // depends on where else those types are used.
    let settlement = discriminate::settle(&discovered.shapes);
    let admission = admit::admit(resolved, &discovered, &settlement, integers);
    discovered.install(resolved, admission);
    let Discovered {
        mut shapes,
        reports,
        ..
    } = discovered;
    for diagnostic in reports {
        ctx.report(diagnostic);
    }
    inheritance::report(resolved, shapes.by_key.keys(), ctx);
    discriminate::apply(resolved, &mut shapes, settlement, ctx);
    shapes
}

/// What classifying the document's API surface found, before any tag is settled.
struct Discovered {
    shapes: Shapes,
    /// Every position that could name a shape, of which [`Shapes::roots`] holds those reached.
    named: Vec<Root>,
    component_names: classify::ComponentNames,
    /// The unions found readable by kind and then by tag, each classified as arbitrary JSON.
    found: BTreeMap<ShapeKey, classify::Found>,
    /// What classifying the shapes reported, in the order the work list classified them, kept
    /// until admission decides which unions are not arbitrary JSON after all.
    reports: Vec<Diagnostic>,
}

/// Classify every shape the document's API surface reaches.
///
/// Iterative rather than recursive: a document can nest schemas 128 deep and reference in cycles,
/// and the work list makes both ordinary rather than a stack-depth question.
fn discover(resolved: &ResolvedDocument, integers: crate::config::IntegerWidth) -> Discovered {
    let roots = roots::discover(resolved);

    // A bundle's roots are its wire: only what they reach is classified, and each is a position a
    // payload really sits at.
    let selected: Vec<Root> = resolved
        .bundle_roots()
        .iter()
        .map(|root| Root {
            key: merge::key_of(resolved, root.id),
            hint: vec![root.name.clone()],
            kind: RootKind::Position,
            site: resolved.schemas().address(root.id).clone(),
        })
        .collect();
    let mut queue: Vec<ShapeKey> = selected.iter().map(|root| root.key.clone()).collect();
    let mut starts: Vec<SchemaId> = resolved.bundle_roots().iter().map(|root| root.id).collect();
    let mut named = Vec::new();
    let mut component_names: classify::ComponentNames = BTreeMap::new();
    for site in roots {
        let key = merge::key_of(resolved, site.id);
        if site.kind == RootKind::Component
            && let Some(name) = site.hint.first()
        {
            component_names.insert(site.id, name.clone());
        }
        if selected.is_empty() {
            queue.push(key.clone());
            starts.push(site.id);
        }
        named.push(Root {
            key,
            hint: site.hint,
            kind: site.kind,
            site: resolved.schemas().address(site.id).clone(),
        });
    }
    named.extend(selected);

    let mut shapes = Shapes {
        composed: merge::composed(resolved, starts),
        beside_null: merge::beside_null(resolved),
        ..Shapes::default()
    };
    let mut reports = Vec::new();
    let mut known = classify::Known {
        component_names: &component_names,
        found: BTreeMap::new(),
    };
    while let Some(key) = queue.pop() {
        if shapes.by_key.contains_key(&key) {
            continue;
        }
        let shape = classify::key(resolved, &key, &mut known, integers, &mut reports);
        children(&shape, &mut queue);
        shapes.insert(resolved, key, shape);
    }
    let found = known.found;
    shapes.roots = reached(&named, &shapes);
    Discovered {
        shapes,
        named,
        component_names,
        found,
        reports,
    }
}

impl Discovered {
    /// Type the admitted unions and add the scalar data they reach, leaving every other shape as
    /// it is.
    ///
    /// The diagnostics keep the order they were reported in, without each admitted union's
    /// saying it is arbitrary JSON, and then what classifying the added scalar data reported.
    fn install(&mut self, resolved: &ResolvedDocument, admission: admit::Admission) {
        let mut typed = BTreeSet::new();
        for (key, shape) in admission.unions {
            if let Some(found) = self.found.get(&key) {
                typed.insert(found.fallback);
            }
            self.shapes.replace(&key, shape);
        }
        let reports = std::mem::take(&mut self.reports);
        self.reports = reports
            .into_iter()
            .enumerate()
            .filter(|(index, _)| !typed.contains(index))
            .map(|(_, diagnostic)| diagnostic)
            .collect();
        for (key, data) in admission.data {
            self.reports.extend(data.reports);
            self.shapes.insert(resolved, key, data.shape);
        }
        // A name the bundle gives scalar data only an admitted union reaches names it now.
        self.shapes.roots = reached(&self.named, &self.shapes);
    }
}

/// The positions in `named` that name a shape classification reached, in order.
///
/// A name the bundle gives a type its roots never reach names nothing generated.
/// One it gives a nullable type names what they reach of it apart from `null`.
fn reached(named: &[Root], shapes: &Shapes) -> Vec<Root> {
    let reached = named.iter().filter_map(|root| {
        if shapes.by_key.contains_key(&root.key) {
            return Some(root.clone());
        }
        let key = root.key.apart()?;
        shapes.by_key.contains_key(&key).then(|| Root {
            key,
            ..root.clone()
        })
    });
    reached.collect()
}

/// The key a schema classifies under.
///
/// The API model's way in: an operation holds a `SchemaId` and needs the shape — and therefore the
/// type — that id became. Going through the same function classification used is what keeps the two
/// from disagreeing about which schemas are one shape.
pub(crate) fn key_of(resolved: &ResolvedDocument, id: SchemaId) -> ShapeKey {
    merge::key_of(resolved, id)
}

/// Every key a shape refers to.
pub(crate) fn child_keys(shape: &Shape) -> Vec<ShapeKey> {
    let mut out = Vec::new();
    children(shape, &mut out);
    out
}

/// Every key a shape refers to, so the work list can reach it.
fn children(shape: &Shape, out: &mut Vec<ShapeKey>) {
    let mut push = |key: &ShapeKey| out.push(key.clone());
    match shape {
        Shape::Null | Shape::Scalar(_) | Shape::Format(_) | Shape::StringEnum(_) | Shape::Any => {}
        Shape::Struct(structure) => {
            for field in &structure.fields {
                push(&field.shape);
            }
            if let Extra::Typed(extra) = &structure.extra {
                push(extra);
            }
            if let Some(flattened) = &structure.flattened {
                push(flattened);
            }
        }
        Shape::Map { value } | Shape::Array { item: value } => {
            if let Some(value) = value {
                push(value);
            }
        }
        Shape::Tuple { items } => {
            for item in items {
                push(item);
            }
        }
        Shape::FixedArray { item: inner, .. } | Shape::Alias(inner) | Shape::Optional(inner) => {
            push(inner);
        }
        Shape::Union(union) => {
            for variant in &union.variants {
                push(&variant.shape);
            }
            for kind in union.tag.iter().flat_map(|tag| &tag.kinds) {
                push(kind);
            }
        }
        Shape::Keyed(keyed) => {
            for payload in keyed
                .variants
                .iter()
                .filter_map(|variant| variant.payload.as_ref())
            {
                push(payload);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use color_eyre::eyre::{self, OptionExt as _};
    use serde_json::{Value, json};

    use std::collections::BTreeSet;

    use super::{
        Extra, IntType, Scalar, Shape, ShapeKey, Shapes, StringEnum, Tag, TagStyle, Union, classify,
    };
    use crate::config::IntegerWidth;
    use crate::diag::{Action, BreakageClass, Ctx, Diagnostic};
    use crate::doc::parse as doc_parse;
    use crate::resolve::ResolvedDocument;
    use crate::{normalize, resolve};

    /// Classify a document, keeping the diagnostics.
    pub(super) fn shapes_of(document: Value) -> eyre::Result<(Shapes, Vec<Diagnostic>)> {
        shapes_sized(document, crate::config::IntegerWidth::Wide)
    }

    /// [`shapes_of`], with integers sized as `integers` says.
    pub(super) fn shapes_sized(
        document: Value,
        integers: crate::config::IntegerWidth,
    ) -> eyre::Result<(Shapes, Vec<Diagnostic>)> {
        let mut ctx = Ctx::new();
        let normalized = normalize::normalize(document, &mut ctx)?;
        let parsed = doc_parse::document(normalized, &mut ctx);
        let resolved = resolve::resolve(parsed, &mut ctx);
        let shapes = classify(&resolved, integers, &mut ctx);
        Ok((shapes, ctx.into_diagnostics()))
    }

    /// A document whose `components.schemas` are exactly these.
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

    /// The shape of the component named `name`.
    pub(super) fn shape_of<'a>(shapes: &'a Shapes, name: &str) -> eyre::Result<&'a Shape> {
        let root = shapes
            .roots()
            .iter()
            .find(|root| root.hint.iter().any(|segment| segment == name))
            .ok_or_else(|| eyre::eyre!("no root named {name}"))?;
        shapes
            .get(&root.key)
            .ok_or_else(|| eyre::eyre!("no shape for root named {name}"))
    }

    /// The shape a component is apart from `null`, where it is nullable.
    pub(super) fn payload_of<'a>(shapes: &'a Shapes, name: &str) -> eyre::Result<&'a Shape> {
        let Shape::Optional(payload) = shape_of(shapes, name)? else {
            eyre::bail!("`{name}` is not nullable: {:?}", shape_of(shapes, name)?);
        };
        shapes.get(payload).ok_or_eyre("a payload is classified")
    }

    /// The shape a component is apart from `null`, whether it is nullable or not.
    fn apart_from_null<'a>(shapes: &'a Shapes, name: &str) -> eyre::Result<&'a Shape> {
        match shape_of(shapes, name)? {
            Shape::Optional(_) => payload_of(shapes, name),
            shape => Ok(shape),
        }
    }

    /// A marker stands for the property wherever on its schema the document writes it.
    #[test_util::test]
    fn an_access_marker_is_read_through_a_reference() {
        let document = with_schemas(json!({
            "Id": {"type": "integer", "readOnly": true},
            "Nothing": {"type": "null"},
            "Secret": {"allOf": [{"type": "string"}, {"writeOnly": true}]},
            "User": {"type": "object", "required": ["both", "id", "name", "pin", "secret"], "properties": {
                "both": {"type": "string", "readOnly": true, "writeOnly": true},
                "id": {"$ref": "#/components/schemas/Id"},
                "name": {"type": "string"},
                "pin": {"maxLength": 4, "anyOf": [
                    {"$ref": "#/components/schemas/Nothing"}, {"$ref": "#/components/schemas/Secret"},
                ]},
                "secret": {"allOf": [{"$ref": "#/components/schemas/Secret"}]},
            }},
        }));
        let (shapes, _) = shapes_of(document)?;
        let Shape::Struct(user) = shape_of(&shapes, "User")? else {
            eyre::bail!("`User` is a struct");
        };
        let required: Vec<super::Required> = user.fields.iter().map(|it| it.required).collect();
        assert_eq!(
            required,
            [
                super::Required::Always,
                super::Required::In(crate::Direction::Received),
                super::Required::Always,
                super::Required::In(crate::Direction::Sent),
                super::Required::In(crate::Direction::Sent),
            ]
        );
    }

    /// A member that one direction demands does not make its branch refuse a value without it, so
    /// a payload the other branch alone describes would lose what it holds.
    #[test_util::test]
    fn a_member_required_in_one_direction_does_not_separate_an_open_branch() {
        let document = with_schemas(json!({
            "Either": {"anyOf": [
                {"type": "object", "required": ["secret"], "properties": {
                    "secret": {"type": "string", "writeOnly": true},
                }},
                {},
            ]},
        }));
        let (shapes, _) = shapes_of(document)?;
        assert_eq!(shape_of(&shapes, "Either")?, &Shape::Any);
    }

    /// A tag property declared as a union that names only itself, through another, says nothing
    /// about its value, so the walk asking whether it is a string ends there and lets the
    /// discriminator stand, as it would for a property declared as arbitrary JSON.
    #[test_util::test]
    fn a_tag_declared_as_a_self_naming_union_still_tags_the_union() {
        let variant = |own: &str| {
            json!({
                "type": "object",
                "required": ["kind"],
                "properties": {
                    "kind": {"$ref": "#/components/schemas/K"},
                    own: {"type": "string"},
                },
            })
        };
        let (shapes, _) = shapes_of(with_schemas(json!({
            "Pet": {
                "oneOf": [
                    {"$ref": "#/components/schemas/Cat"},
                    {"$ref": "#/components/schemas/Dog"},
                ],
                "discriminator": {"propertyName": "kind"},
            },
            "Cat": variant("lives"),
            "Dog": variant("pack"),
            "K": {"oneOf": [{"$ref": "#/components/schemas/K2"}]},
            "K2": {"oneOf": [{"$ref": "#/components/schemas/K"}]},
        })))?;
        let Shape::Union(union) = shape_of(&shapes, "Pet")? else {
            eyre::bail!("`Pet` is a union");
        };
        let tag = union.tag.as_ref().map(|tag| tag.property.as_str());
        assert_eq!(tag, Some("kind"));
    }

    /// The polymorphism spelling from OpenAPI's own guide, and the two things it needs: the base
    /// becomes the union its `mapping` names, and a `oneOf` over the same family inherits the
    /// discriminator the family's base declares rather than degrading for want of one.
    #[test_util::test]
    fn the_inheritance_spelling_of_a_union_is_read_as_one() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Pet": {
                "type": "object",
                "properties": {"petType": {"type": "string"}},
                "required": ["petType"],
                "discriminator": {
                    "propertyName": "petType",
                    "mapping": {
                        "cat": "#/components/schemas/Cat",
                        "dog": "#/components/schemas/Dog",
                    },
                },
            },
            "Cat": {"allOf": [
                {"$ref": "#/components/schemas/Pet"},
                {"type": "object", "properties": {"lives": {"type": "integer"}}},
            ]},
            "Dog": {"allOf": [
                {"$ref": "#/components/schemas/Pet"},
                {"type": "object", "properties": {"pack": {"type": "boolean"}}},
            ]},
            "Sighting": {
                "type": "object",
                "properties": {
                    "seen": {"oneOf": [
                        {"$ref": "#/components/schemas/Cat"},
                        {"$ref": "#/components/schemas/Dog"},
                    ]},
                },
            },
        })))?;
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.class() == BreakageClass::InheritanceDiscriminator),
            "{diagnostics:?}"
        );
        // Nothing degrades: the `oneOf` under `Sighting` would be a wild union without the tag it
        // inherits, and the base would be a struct holding `petType` and nothing else.
        assert!(
            !diagnostics
                .iter()
                .any(|diagnostic| diagnostic.class() == BreakageClass::WildUnion),
            "{diagnostics:?}"
        );

        let tags = |shape: &Shape| match shape {
            Shape::Union(union) => (
                union.tag.clone(),
                union
                    .variants
                    .iter()
                    .map(|variant| variant.tag.clone())
                    .collect::<Vec<_>>(),
            ),
            other => panic!("expected a union, found {other:?}"),
        };
        let want = (
            Some(Tag {
                property: "petType".to_owned(),
                style: TagStyle::Consumed,
                absent: None,
                null: None,
                shared: false,
                kinds: Vec::new(),
            }),
            vec![Some("cat".to_owned()), Some("dog".to_owned())],
        );
        assert_eq!(tags(shape_of(&shapes, "Pet")?), want);

        let seen = match shape_of(&shapes, "Sighting")? {
            Shape::Struct(structure) => structure
                .fields
                .iter()
                .find(|field| field.wire == "seen")
                .map(|field| field.shape.clone())
                .ok_or_eyre("the fixture declares this member")?,
            other => panic!("expected a struct, found {other:?}"),
        };
        let seen = shapes.get(&seen).ok_or_eyre("the shape was classified")?;
        assert_eq!(tags(seen), want);

        // The tag lives on the union, so it comes off the variants: a variant that still declared
        // `petType` could not deserialize as one.
        match shape_of(&shapes, "Cat")? {
            Shape::Struct(structure) => assert_eq!(
                structure
                    .fields
                    .iter()
                    .map(|field| field.wire.as_str())
                    .collect::<Vec<_>>(),
                ["lives"]
            ),
            other => panic!("expected a struct, found {other:?}"),
        }
    }

    #[test_util::test]
    fn a_reference_is_transparent_so_both_positions_share_one_type() {
        let (shapes, _) = shapes_of(with_schemas(json!({
            "Pet": {"type": "object", "properties": {"name": {"type": "string"}}},
            "Alias": {"$ref": "#/components/schemas/Pet"},
        })))?;
        let pet = shapes
            .roots()
            .iter()
            .find(|root| root.hint == ["Pet"])
            .ok_or_eyre("test fixture should contain this value")?;
        let alias = shapes
            .roots()
            .iter()
            .find(|root| root.hint == ["Alias"])
            .ok_or_eyre("test fixture should contain this value")?;
        // Not two structurally equal types that dedup has to notice afterwards: one key.
        assert_eq!(pet.key, alias.key);
    }

    #[test_util::test]
    fn a_reference_with_a_description_beside_it_is_still_a_reference() {
        let (shapes, _) = shapes_of(with_schemas(json!({
            "Pet": {"type": "object", "properties": {"name": {"type": "string"}}},
            "Holder": {
                "type": "object",
                "properties": {
                    "pet": {"$ref": "#/components/schemas/Pet", "description": "the pet"},
                },
            },
        })))?;
        let pet = shapes
            .roots()
            .iter()
            .find(|root| root.hint == ["Pet"])
            .ok_or_eyre("test fixture should contain this value")?;
        let Shape::Struct(holder) = shape_of(&shapes, "Holder")? else {
            panic!("expected a struct");
        };
        assert_eq!(holder.fields[0].shape, pet.key.clone());
        // The description travels with the field rather than making a new type.
        assert_eq!(
            holder.fields[0].docs.description.as_deref(),
            Some("the pet")
        );
    }

    #[test_util::test]
    fn a_recursive_schema_is_classified_once_and_terminates() {
        let (shapes, _) = shapes_of(with_schemas(json!({
            "Node": {
                "type": "object",
                "properties": {"children": {"type": "array", "items": {"$ref": "#/components/schemas/Node"}}},
            },
        })))?;
        let Shape::Struct(node) = shape_of(&shapes, "Node")? else {
            panic!("expected a struct");
        };
        let children = &node.fields[0].shape;
        let Some(Shape::Array { item: Some(item) }) = shapes.get(children) else {
            panic!("expected an array");
        };
        // The element's key is the struct's own: the cycle is two entries in a map, not a loop.
        assert_eq!(item, &component_key(&shapes, "Node")?);
    }

    #[test_util::test]
    fn an_open_object_with_no_properties_is_a_map() {
        let (shapes, _) = shapes_of(with_schemas(json!({
            "Bag": {"type": "object"},
            "Typed": {"type": "object", "additionalProperties": {"type": "integer"}},
        })))?;
        assert!(matches!(
            shape_of(&shapes, "Bag")?,
            Shape::Map { value: None }
        ));
        assert!(matches!(
            shape_of(&shapes, "Typed")?,
            Shape::Map { value: Some(_) }
        ));
    }

    #[test_util::test]
    fn additional_properties_false_is_recorded_rather_than_ignored() {
        let (shapes, _) = shapes_of(with_schemas(json!({
            "Closed": {
                "type": "object",
                "properties": {"a": {"type": "string"}},
                "additionalProperties": false,
            },
        })))?;
        let Shape::Struct(closed) = shape_of(&shapes, "Closed")? else {
            panic!("expected a struct");
        };
        assert_eq!(closed.extra, Extra::Denied);
    }

    #[test_util::test]
    fn all_of_unions_the_properties_and_the_required_names() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Base": {
                "type": "object",
                "required": ["id"],
                "properties": {"id": {"type": "string"}},
            },
            "Child": {
                "allOf": [
                    {"$ref": "#/components/schemas/Base"},
                    {"type": "object", "required": ["extra"], "properties": {"extra": {"type": "integer"}}},
                ],
            },
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let Shape::Struct(child) = shape_of(&shapes, "Child")? else {
            panic!("expected a struct");
        };
        let names: Vec<&str> = child
            .fields
            .iter()
            .map(|field| field.wire.as_str())
            .collect();
        assert_eq!(names, ["extra", "id"]);
        assert!(
            child
                .fields
                .iter()
                .all(|field| field.required == super::Required::Always)
        );
    }

    /// A schema's own `type` says whether it admits `null`, and a schema it composes does not take
    /// the `null` away again.
    #[test_util::test]
    fn a_schema_that_lists_null_keeps_it_beside_an_all_of() {
        let user = json!({"$ref": "#/components/schemas/User"});
        let nullable = json!({"type": ["object", "null"], "allOf": [user]});
        let (shapes, _) = shapes_of(with_schemas(json!({
            "User": {"type": "object", "properties": {"name": {"type": "string"}}},
            "Level": {"type": "string", "enum": ["low", "high"]},
            "Reference": nullable,
            "Enumerated": {
                "type": ["string", "null"],
                "allOf": [{"$ref": "#/components/schemas/Level"}],
            },
            "Extended": {
                "type": ["object", "null"],
                "allOf": [user, {"type": "object", "properties": {"id": {"type": "string"}}}],
            },
            // A schema that says nothing about the type refuses no `null`.
            "Described": {"allOf": [{"$ref": "#/components/schemas/Reference"}, {"minProperties": 1}]},
            // What composes a nullable schema and says `object` itself admits none.
            "Subtype": {"type": "object", "allOf": [{"$ref": "#/components/schemas/Reference"}]},
        })))?;
        for name in ["Reference", "Enumerated", "Extended", "Described"] {
            let shape = shape_of(&shapes, name)?;
            assert!(matches!(shape, Shape::Optional(_)), "{name}: {shape:?}");
        }
        let subtype = shape_of(&shapes, "Subtype")?;
        assert!(matches!(subtype, Shape::Struct(_)), "{subtype:?}");
    }

    /// A schema that says "this other schema, or `null`", as 3.0's `nullable: true` beside an
    /// `allOf` becomes.
    fn or_null(other: &Value) -> Value {
        json!({"anyOf": [other, {"type": "null"}]})
    }

    /// What is said beside a nullable schema, by a subtype or by the schema itself, constrains what
    /// that schema is apart from `null`, and the `null` stays unless a `type` refuses it.
    #[test_util::test]
    fn what_is_said_beside_a_nullable_schema_lands_in_it() {
        let base = json!({"$ref": "#/components/schemas/Base"});
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Base": or_null(&json!({
                "type": "object",
                "properties": {"id": {"type": "string"}},
            })),
            "Child": {"type": "object", "required": ["id"], "allOf": [base]},
            "Loose": {"required": ["id"], "allOf": [base]},
            "Through": {"required": ["id"], "allOf": [or_null(&base)]},
            "Listing": {"required": ["id"], "anyOf": [
                {"type": "object", "properties": {"id": {"type": "string"}}},
                {"enum": [null]},
            ]},
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(fields_of(shape_of(&shapes, "Child")?)?, [("id", true)]);
        for name in ["Loose", "Through", "Listing"] {
            assert_eq!(
                fields_of(payload_of(&shapes, name)?)?,
                [("id", true)],
                "{name}"
            );
        }
    }

    /// What a schema says of its undeclared members covers those that a sibling declares as well, which
    /// a merge would lose, so members beside a nullable schema stay beside a union.
    #[test_util::test]
    fn members_beside_a_nullable_map_are_not_merged_into_it() {
        let object =
            |member: &str| json!({"type": "object", "properties": {member: {"type": "string"}}});
        let entries = json!({"$ref": "#/components/schemas/Entries"});
        for branch in [entries.clone(), or_null(&entries)] {
            let mut beside = or_null(&branch);
            beside["properties"] = json!({"home": object("label")});
            for keyword in ["additionalProperties", "patternProperties"] {
                let entry = match keyword {
                    "patternProperties" => json!({"^h": object("id")}),
                    _ => object("id"),
                };
                let schemas = json!({
                    "Entries": {"type": "object", keyword: entry},
                    "Beside": beside,
                });
                assert!(
                    degrades_for_members_beside(schemas, "Beside", "`home`")?,
                    "{keyword} {branch}"
                );
            }
        }
    }

    /// A nullable schema is an `Option` of one other however often it is said to be nullable, and
    /// however many parts say so of the same one.
    #[test_util::test]
    fn a_schema_nullable_twice_is_one_option_of_the_other_schema() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let owner = |schema: Value| json!({"type": "object", "properties": {"owner": schema}});
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "User": {"type": ["object", "null"], "properties": {"name": {"type": "string"}}},
            "Maybe": or_null(&reference("User")),
            "Again": or_null(&reference("Maybe")),
            "Parent": owner(or_null(&reference("User"))),
            "Kid": {"allOf": [reference("Parent"), owner(or_null(&reference("User")))]},
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let user = component_key(&shapes, "User")?;
        for name in ["Maybe", "Again"] {
            assert_eq!(component_key(&shapes, name)?, user, "{name}");
        }
        let Shape::Struct(kid) = shape_of(&shapes, "Kid")? else {
            eyre::bail!("`Kid` is a struct");
        };
        assert_eq!(kid.fields[0].shape, user);
    }

    /// Whether `null` is a value composes along the schemas as they are written: what one schema
    /// says decides over what it is composed of, siblings have to agree, and a union admits what
    /// one of its branches does.
    #[test_util::test]
    fn whether_null_is_a_value_composes() {
        let string = json!({"type": "string"});
        let nothing = json!({"type": "null"});
        let nullable = json!({"type": ["string", "null"]});
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let (never, too, only) = ("never", "too", "only");
        for (schema, expected) in [
            // Siblings
            (json!({"allOf": [nullable, string]}), never),
            (json!({"allOf": [nullable, {"minLength": 1}]}), too),
            (json!({"allOf": [nullable, {"enum": ["a"]}]}), never),
            (
                json!({"allOf": [nullable, {"anyOf": [string, {"type": "integer"}]}]}),
                never,
            ),
            (json!({"allOf": [nothing, or_null(&string)]}), only),
            // Nothing else is left, so the type is an `Option` of `()`.
            (
                json!({"allOf": [nullable, {"type": ["integer", "null"]}]}),
                too,
            ),
            // A schema over what it is composed of
            (json!({"type": ["string", "null"], "allOf": [string]}), too),
            (
                json!({"type": "string", "allOf": [or_null(&string)]}),
                never,
            ),
            (
                json!({"type": "string", "allOf": [reference("Several")]}),
                never,
            ),
            (
                json!({"enum": ["low"], "allOf": [reference("MaybeLevel")]}),
                never,
            ),
            (
                json!({"maxLength": 3, "allOf": [reference("MaybeLevel")]}),
                too,
            ),
            // Unions
            (json!({"type": "string", "anyOf": [string, nothing]}), too),
            (
                json!({"enum": ["a", null], "anyOf": [{"const": "a"}, {"type": "integer"}]}),
                never,
            ),
            (json!({"enum": ["a"], "anyOf": [string, nothing]}), never),
            (
                json!({"enum": ["a", null], "anyOf": [{"type": "integer"}, nothing]}),
                too,
            ),
            (json!({"anyOf": [string, reference("Null")]}), too),
            (json!({"anyOf": [string, reference("Nothing")]}), too),
            (json!({"anyOf": [false, {"const": null}]}), only),
            (json!({"const": null}), only),
        ] {
            let (shapes, _) = shapes_of(with_schemas(json!({
                "Schema": schema,
                "Level": {"type": "string", "enum": ["low", "high"]},
                "MaybeLevel": or_null(&reference("Level")),
                "Several": {"anyOf": [string, {"type": "integer"}, nothing]},
                "Null": nothing,
                "Nothing": {"oneOf": [nothing]},
            })))?;
            let shape = shape_of(&shapes, "Schema")?;
            let found = match shape {
                Shape::Null => only,
                Shape::Optional(_) => too,
                _ => never,
            };
            assert_eq!(found, expected, "{schema}: {shape:?}");
            assert_ne!(apart_from_null(&shapes, "Schema")?, &Shape::Any, "{schema}");
        }
    }

    /// Schemas that lead back to one another have one answer, whichever is asked first.
    #[test_util::test]
    fn a_ring_of_schemas_is_nullable_from_either_end() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let (shapes, _) = shapes_of(with_schemas(json!({
            "Ring": {"anyOf": [reference("Back"), {"type": "string"}]},
            "Back": or_null(&reference("Ring")),
            "Both": {"allOf": [reference("Ring"), reference("Back")]},
            "Swapped": {"allOf": [reference("Back"), reference("Ring")]},
        })))?;
        for name in ["Ring", "Back", "Both", "Swapped"] {
            let shape = shape_of(&shapes, name)?;
            assert!(matches!(shape, Shape::Optional(_)), "{name}: {shape:?}");
        }
    }

    /// A schema is one type however it was reached, so what a nullable reference refers to is the
    /// schema itself, and a sibling that says nothing changes nothing.
    #[test_util::test]
    fn a_schema_apart_from_null_is_one_type() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let holding = |row: &Value| json!({"type": "object", "properties": {"row": row}});
        let mut described = or_null(&reference("Row"));
        described["description"] = json!("The row, or `null` where there is none.");
        described["example"] = json!({"id": "1"});
        let (shapes, _) = shapes_of(with_schemas(json!({
            "Row": {"type": "object", "properties": {"id": {"type": "string"}}},
            "MaybeRow": or_null(&reference("Row")),
            "ByReference": {"anyOf": [reference("Row"), reference("Null")]},
            "Listed": {"type": ["object", "null"], "allOf": [reference("Row")]},
            "Strict": {"allOf": [reference("Listed"), reference("Row")]},
            "Null": {"type": "null"},
            "Holder": {"allOf": [holding(&described), holding(&json!(true))]},
        })))?;
        let row = component_key(&shapes, "Row")?;
        let maybe_row = component_key(&shapes, "MaybeRow")?;
        assert_eq!(shapes.payload(&maybe_row), &row);
        assert_eq!(component_key(&shapes, "ByReference")?, maybe_row);
        let Shape::Struct(holder) = shape_of(&shapes, "Holder")? else {
            eyre::bail!("`Holder` is a struct");
        };
        assert_eq!(holder.fields[0].shape, maybe_row);

        // Refused by a sibling, the `null` leaves the type the nullable schema has without it.
        let strict = component_key(&shapes, "Strict")?;
        assert_eq!(shapes.payload(&component_key(&shapes, "Listed")?), &strict);
    }

    /// A schema written inside one that only makes it nullable is read as it is on its own, and has
    /// the docs of the outer one.
    #[test_util::test]
    fn a_schema_written_in_its_nullable_wrapper_is_read_on_its_own() {
        let part = |member: &str| {
            json!({
                "allOf": [{"$ref": "#/components/schemas/Shape/anyOf/0"}],
                "properties": {member: {"type": "string"}},
            })
        };
        let mut shape = or_null(&json!({
            "type": "object",
            "required": ["kind"],
            "properties": {"kind": {"type": "string"}},
            "discriminator": {"propertyName": "kind", "mapping": {
                "round": "#/components/schemas/Round",
                "square": "#/components/schemas/Square",
            }},
        }));
        shape["description"] = json!("What it looks like.");
        let document = with_schemas(json!({
            "Shape": shape,
            "Round": part("radius"),
            "Square": part("side"),
            "Level": or_null(&json!({"oneOf": [{"const": 1}, {"const": 2}]})),
        }));
        let mut ctx = Ctx::new();
        let parsed = doc_parse::document(normalize::normalize(document, &mut ctx)?, &mut ctx);
        let resolved = resolve::resolve(parsed, &mut ctx);
        let shapes = classify(&resolved, IntegerWidth::Wide, &mut ctx);
        assert!(matches!(payload_of(&shapes, "Shape")?, Shape::Union(_)));
        assert!(matches!(payload_of(&shapes, "Level")?, Shape::Scalar(_)));

        let shape = component_key(&shapes, "Shape")?;
        let docs = shapes.docs(&resolved, shapes.payload(&shape));
        assert_eq!(docs.description.as_deref(), Some("What it looks like."));
    }

    /// The name a branch is written with is its implicit tag, although the variant is what the
    /// branch is apart from `null`.
    #[test_util::test]
    fn a_nullable_branch_is_tagged_by_its_own_name() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let animal = |member: &str| {
            json!({
                "type": "object",
                "required": ["kind"],
                "properties": {"kind": {"type": "string"}, member: {"type": "string"}},
            })
        };
        let (shapes, _) = shapes_of(with_schemas(json!({
            "Cat": animal("lives"),
            // The same schema under another name
            "ACat": or_null(&reference("Cat")),
            "MaybeCat": or_null(&reference("Cat")),
            "Dog": animal("pack"),
            "Pet": {
                "oneOf": [reference("MaybeCat"), reference("Dog"), reference("Cat")],
                "discriminator": {"propertyName": "kind"},
            },
        })))?;
        let Shape::Union(pet) = payload_of(&shapes, "Pet")? else {
            eyre::bail!("`Pet` is a union");
        };
        let tags: Vec<_> = pet
            .variants
            .iter()
            .map(|variant| (variant.tag.as_deref(), variant.aliases.as_slice()))
            .collect();
        let cat = "Cat".to_owned();
        assert_eq!(
            tags,
            [
                (Some("MaybeCat"), std::slice::from_ref(&cat)),
                (Some("Dog"), &[]),
            ]
        );
    }

    /// The `null` of a union's variant is the union's own, so the variants are what their schemas
    /// are apart from it, and a tag, or their members, tell them apart.
    #[test_util::test]
    fn a_nullable_variant_leaves_its_null_to_the_union() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let tagged = |types: Value, member: &str| {
            json!({
                "type": types,
                "required": ["kind"],
                "properties": {"kind": {"type": "string"}, member: {"type": "string"}},
            })
        };
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Card": tagged(json!(["object", "null"]), "digits"),
            "Bank": or_null(&tagged(json!("object"), "iban")),
            "Method": {
                "oneOf": [reference("Card"), reference("Bank")],
                "discriminator": {"propertyName": "kind", "mapping": {
                    "card": "#/components/schemas/Card",
                }},
            },
            "Either": {"anyOf": [
                {"type": ["boolean", "null"]},
                {"type": ["integer", "null"]},
            ]},
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let Shape::Union(method) = payload_of(&shapes, "Method")? else {
            eyre::bail!("`Method` is a union");
        };
        let tags: Vec<Option<&str>> = method.variants.iter().map(|v| v.tag.as_deref()).collect();
        assert_eq!(tags, [Some("card"), Some("Bank")]);
        for (variant, member) in method.variants.iter().zip(["digits", "iban"]) {
            let shape = shapes
                .get(&variant.shape)
                .ok_or_eyre("a variant is classified")?;
            // The union writes the tag, so the variant gave it up.
            assert_eq!(fields_of(shape)?, [(member, false)]);
        }
        let Shape::Union(either) = payload_of(&shapes, "Either")? else {
            eyre::bail!("`Either` is a union");
        };
        for variant in &either.variants {
            let shape = shapes.get(&variant.shape);
            assert!(matches!(shape, Some(Shape::Scalar(_))), "{shape:?}");
        }
    }

    /// A union that cannot be tagged after all is arbitrary JSON once, for the schema that makes it
    /// nullable too.
    #[test_util::test]
    fn a_nullable_union_shares_what_its_union_is_demoted_to() {
        let object = |member: &str| json!({"properties": {member: {"type": "string"}}});
        let (shapes, _) = shapes_of(with_schemas(json!({
            "Choice": {
                "oneOf": [object("x"), object("y")],
                "discriminator": {"propertyName": "kind"},
            },
            "MaybeChoice": or_null(&json!({"$ref": "#/components/schemas/Choice"})),
        })))?;
        let choice = component_key(&shapes, "Choice")?;
        assert_eq!(shapes.get(&choice), Some(&Shape::Any));
        assert_eq!(shape_of(&shapes, "MaybeChoice")?, &Shape::Optional(choice));
    }

    /// A nullable base that its own mapping names is no variant of itself.
    #[test_util::test]
    fn a_nullable_base_is_not_among_the_variants_its_mapping_names() {
        let part = |member: &str| {
            json!({
                "type": "object",
                "allOf": [{"$ref": "#/components/schemas/Base"}],
                "properties": {member: {"type": "string"}},
            })
        };
        let (shapes, _) = shapes_of(with_schemas(json!({
            "Base": {
                "type": ["object", "null"],
                "required": ["kind"],
                "properties": {"kind": {"type": "string"}},
                "discriminator": {"propertyName": "kind", "mapping": {
                    "base": "Base", "x": "X", "y": "Y",
                }},
            },
            "X": part("x"),
            "Y": part("y"),
        })))?;
        let Shape::Union(base) = payload_of(&shapes, "Base")? else {
            eyre::bail!("`Base` is a union");
        };
        let tags: Vec<Option<&str>> = base.variants.iter().map(|v| v.tag.as_deref()).collect();
        assert_eq!(tags, [Some("x"), Some("y")]);
    }

    /// A nullable variant that is on the wire outside its union keeps its tag, as any variant does.
    #[test_util::test]
    fn a_nullable_variant_used_elsewhere_keeps_its_tag() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let mut card = named_object("kind", &["card"]);
        card["type"] = json!(["object", "null"]);
        let (shapes, _) = shapes_of(with_schemas(json!({
            "Card": card,
            "Bank": named_object("kind", &["bank"]),
            "Method": {"oneOf": [reference("Card"), reference("Bank")]},
            "Wallet": {"type": "object", "properties": {"card": reference("Card")}},
        })))?;
        let Shape::Union(method) = payload_of(&shapes, "Method")? else {
            eyre::bail!("`Method` is a union");
        };
        let style = method.tag.as_ref().map(|tag| tag.style);
        assert_eq!(style, Some(TagStyle::Carried));
        let card = payload_of(&shapes, "Card")?;
        assert_eq!(fields_of(card)?.first(), Some(&("kind", true)));
    }

    #[test_util::test]
    fn a_property_two_branches_disagree_about_is_merged_one_level_down() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Merged": {
                "allOf": [
                    {"properties": {"a": {"type": "object", "properties": {"x": {"type": "string"}}}}},
                    {"properties": {"a": {"type": "object", "properties": {"y": {"type": "string"}}}}},
                ],
            },
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let Shape::Struct(merged) = shape_of(&shapes, "Merged")? else {
            panic!("expected a struct");
        };
        let key = &merged.fields[0].shape;
        // Both statements about `a` hold, so its type has both properties.
        let Some(Shape::Struct(inner)) = shapes.get(key) else {
            panic!("expected a struct");
        };
        let names: Vec<&str> = inner
            .fields
            .iter()
            .map(|field| field.wire.as_str())
            .collect();
        assert_eq!(names, ["x", "y"]);
    }

    #[test_util::test]
    fn an_integer_that_must_also_be_a_number_is_an_integer() {
        // `integer` is a subset of `number`, which the type names hide. `github` writes exactly this
        // and it is not a contradiction.
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Id": {"allOf": [{"type": "number"}, {"type": "integer"}]},
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(
            shape_of(&shapes, "Id")?,
            &Shape::Scalar(Scalar::Integer(IntType::I64))
        );
    }

    #[test_util::test]
    fn an_all_of_that_cannot_hold_degrades_and_names_the_conflict() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Impossible": {"allOf": [{"type": "string"}, {"type": "integer"}]},
        })))?;
        assert_eq!(shape_of(&shapes, "Impossible")?, &Shape::Any);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(
            diagnostics[0].class(),
            crate::BreakageClass::IrreconcilableAllOf
        );
        assert!(diagnostics[0].detail().contains("no value satisfies both"));
    }

    #[test_util::test]
    fn the_nullable_emulation_pattern_is_an_option_and_not_a_union() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Pet": {"type": "object", "properties": {"name": {"type": "string"}}},
            "MaybePet": {"anyOf": [{"$ref": "#/components/schemas/Pet"}, {"type": "null"}]},
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        // 83% of every `anyOf` in the corpus is this, and it has an exact translation.
        let pet = component_key(&shapes, "Pet")?;
        assert_eq!(shape_of(&shapes, "MaybePet")?, &Shape::Optional(pet));
    }

    #[test_util::test]
    fn a_union_of_constants_is_a_fieldless_enum() {
        let (shapes, _) = shapes_of(with_schemas(json!({
            "Colour": {"anyOf": [{"const": "red"}, {"const": "green"}]},
            "Direction": {"enum": ["up", "down"]},
        })))?;
        assert_eq!(
            shape_of(&shapes, "Colour")?,
            &Shape::StringEnum(StringEnum::listed(vec![
                "red".to_owned(),
                "green".to_owned()
            ]))
        );
        assert_eq!(
            shape_of(&shapes, "Direction")?,
            &Shape::StringEnum(StringEnum::listed(vec!["up".to_owned(), "down".to_owned()]))
        );
    }

    /// String enums in a union, one of which lists `null` too, are one optional enum of every
    /// value, as the 3.0 `nullable` spelling of each branch says.
    #[test_util::test]
    fn a_union_of_string_enums_that_lists_null_is_an_optional_enum() {
        for six in [
            json!({"oneOf": [{"enum": ["a", null]}, {"enum": ["b"]}]}),
            json!({"oneOf": [
                {"type": ["string", "null"], "enum": ["a", null]},
                {"type": "string", "enum": ["b"]},
            ]}),
            // Tools widen the list alone, which says as clearly that `null` is a value.
            json!({"oneOf": [
                {"type": "string", "enum": ["a", null]},
                {"type": "string", "enum": ["b"]},
            ]}),
        ] {
            let (shapes, diagnostics) = shapes_of(with_schemas(json!({"Six": six})))?;
            assert!(diagnostics.is_empty(), "{diagnostics:?}");
            assert_eq!(
                payload_of(&shapes, "Six")?,
                &Shape::StringEnum(StringEnum::listed(vec!["a".to_owned(), "b".to_owned()]))
            );
        }
    }

    #[test_util::test]
    fn a_nullable_enum_is_an_optional_fieldless_enum() {
        // How 3.0's `nullable: true` beside an `enum` arrives after normalization.
        let (shapes, _) = shapes_of(with_schemas(json!({
            "Colour": {"type": ["string", "null"], "enum": ["red", null]},
        })))?;
        assert_eq!(
            payload_of(&shapes, "Colour")?,
            &Shape::StringEnum(StringEnum::listed(vec!["red".to_owned()]))
        );
    }

    #[test_util::test]
    fn an_undiscriminated_one_of_is_matched_structurally() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            // A second member keeps each branch from being read by its one key.
            "Cat": {"type": "object", "required": ["meow"], "properties": {
                "meow": {"type": "string"}, "name": {"type": "string"},
            }},
            "Dog": {"type": "object", "required": ["woof"], "properties": {
                "woof": {"type": "string"}, "name": {"type": "string"},
            }},
            "Animal": {"oneOf": [
                {"$ref": "#/components/schemas/Cat"},
                {"$ref": "#/components/schemas/Dog"},
            ]},
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let Shape::Union(animal) = shape_of(&shapes, "Animal")? else {
            panic!("expected a union");
        };
        assert_eq!(animal.variants.len(), 2);
    }

    #[test_util::test]
    fn a_discriminated_union_whose_variants_look_alike_consumes_its_tag() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "A": {"type": "object", "properties": {"kind": {"type": "string"}, "shared": {"type": "string"}}},
            "B": {"type": "object", "properties": {"kind": {"type": "string"}, "shared": {"type": "string"}}},
            "Either": {
                "oneOf": [
                    {"$ref": "#/components/schemas/A"},
                    {"$ref": "#/components/schemas/B"},
                ],
                "discriminator": {"propertyName": "kind"},
            },
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let Shape::Union(either) = shape_of(&shapes, "Either")? else {
            panic!("expected a union");
        };
        // Matching these structurally would pick whichever deserialized first, so the tag is what
        // decides, and the mapping is implicit: a variant is known by its component name.
        assert_eq!(
            either.tag,
            Some(Tag {
                property: "kind".to_owned(),
                style: TagStyle::Consumed,
                absent: None,
                null: None,
                shared: false,
                kinds: Vec::new(),
            })
        );
        let tags: Vec<Option<&str>> = either
            .variants
            .iter()
            .map(|variant| variant.tag.as_deref())
            .collect();
        assert_eq!(tags, [Some("A"), Some("B")]);
        // And the property the tag rides in comes off the variants, because serde consumes it
        // before the variant ever sees the payload.
        let Shape::Struct(a) = shape_of(&shapes, "A")? else {
            panic!("expected a struct");
        };
        let names: Vec<&str> = a.fields.iter().map(|field| field.wire.as_str()).collect();
        assert_eq!(names, ["shared"]);
    }

    /// Branches that each bind one property to a string constant of their own name themselves,
    /// and the union reads that property as its tag — with or without a `discriminator`. It
    /// cannot read them by shape: a generated string enum is open, so under it every branch
    /// would fit every payload and the first would win.
    #[test_util::test]
    fn a_constant_shared_by_every_branch_is_the_tag_whether_or_not_it_is_declared() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Cat": {
                "type": "object",
                "required": ["kind"],
                "properties": {"kind": {"const": "cat"}, "shared": {"type": "string"}},
            },
            "Dog": {
                "type": "object",
                "required": ["kind"],
                "properties": {"kind": {"enum": ["dog"]}, "shared": {"type": "string"}},
            },
            "Animal": {
                "oneOf": [
                    {"$ref": "#/components/schemas/Cat"},
                    {"$ref": "#/components/schemas/Dog"},
                ],
                "discriminator": {"propertyName": "kind"},
            },
            "Fish": {
                "type": "object",
                "properties": {"kind": {"const": "fish"}, "fins": {"type": "integer"}},
            },
            "Bird": {
                "type": "object",
                "properties": {"kind": {"const": "bird"}, "fins": {"type": "integer"}},
            },
            "Undeclared": {
                "oneOf": [
                    {"$ref": "#/components/schemas/Fish"},
                    {"$ref": "#/components/schemas/Bird"},
                ],
            },
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        for (name, expected) in [
            ("Animal", [Some("cat"), Some("dog")]),
            ("Undeclared", [Some("fish"), Some("bird")]),
        ] {
            let Shape::Union(union) = shape_of(&shapes, name)? else {
                panic!("expected a union");
            };
            assert_eq!(
                union.tag.as_ref().map(|tag| tag.property.as_str()),
                Some("kind"),
                "{name}"
            );
            let tags: Vec<Option<&str>> = union
                .variants
                .iter()
                .map(|variant| variant.tag.as_deref())
                .collect();
            // The tag values are the constants the document wrote, not the component names.
            assert_eq!(tags, expected, "{name}");
        }
        // A variant used nowhere else gives the property up to the union that writes it.
        let Shape::Struct(cat) = shape_of(&shapes, "Cat")? else {
            panic!("expected a struct");
        };
        let names: Vec<&str> = cat.fields.iter().map(|field| field.wire.as_str()).collect();
        assert_eq!(names, ["shared"]);
    }

    /// anthropic's tool list in miniature: a custom tool whose `type` may be left out or be
    /// `null`, a built-in tool named by one constant, and one that lists a dated name and an
    /// alias.
    /// Each payload still names one branch, so the union is read by its tag, and because the
    /// union could not write an alias or an absent tag back, the variants keep the property.
    #[test_util::test]
    fn a_branch_may_leave_its_tag_out_or_spell_it_more_than_one_way() {
        let tool = |kind: Value, required: Value| {
            json!({
                "type": "object",
                "required": required,
                "properties": {"type": kind, "name": {"type": "string"}},
                "additionalProperties": false,
            })
        };
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Custom": tool(
                json!({"anyOf": [{"type": "null"}, {"const": "custom", "type": "string"}]}),
                json!(["name"]),
            ),
            "Bash": tool(json!({"const": "bash", "type": "string"}), json!(["name", "type"])),
            "Search": tool(
                json!({"enum": ["search_20251119", "search"], "type": "string"}),
                json!(["name", "type"]),
            ),
            "Tool": {"oneOf": [
                {"$ref": "#/components/schemas/Custom"},
                {"$ref": "#/components/schemas/Bash"},
                {"$ref": "#/components/schemas/Search"},
            ]},
        })))?;
        assert!(
            !diagnostics
                .iter()
                .any(|found| found.class() == BreakageClass::WildUnion),
            "{diagnostics:?}"
        );
        let Shape::Union(union) = shape_of(&shapes, "Tool")? else {
            panic!("expected a union");
        };

        // The custom tool is what a payload without a tag, or with a `null` one, is.
        assert_eq!(
            union.tag,
            Some(Tag {
                property: "type".to_owned(),
                style: TagStyle::Carried,
                absent: Some(0),
                null: Some(0),
                shared: false,
                kinds: Vec::new(),
            })
        );
        // Each branch writes its first spelling and reads the rest.
        let spellings: Vec<(Option<&str>, &[String])> = union
            .variants
            .iter()
            .map(|variant| (variant.tag.as_deref(), variant.aliases.as_slice()))
            .collect();
        assert_eq!(
            spellings,
            [
                (Some("custom"), &[][..]),
                (Some("bash"), &[][..]),
                (Some("search_20251119"), &["search".to_owned()][..]),
            ]
        );
        // The variants keep the property, which holds the spelling or the absence.
        for name in ["Custom", "Bash", "Search"] {
            let Shape::Struct(tool) = shape_of(&shapes, name)? else {
                panic!("expected a struct");
            };
            assert!(
                tool.fields.iter().any(|field| field.wire == "type"),
                "{name}"
            );
        }

        // The one lookup reads a payload's tag member the way the generated decoder does.
        let named = |member: Option<Value>| {
            union
                .tagged_position(member.as_ref())
                .and_then(|position| union.variants.get(position))
                .and_then(|variant| variant.tag.clone())
        };
        assert_eq!(named(None), Some("custom".to_owned()));
        assert_eq!(named(Some(Value::Null)), Some("custom".to_owned()));
        assert_eq!(
            named(Some(json!("search"))),
            Some("search_20251119".to_owned())
        );
        assert_eq!(named(Some(json!("bash"))), Some("bash".to_owned()));
        assert_eq!(named(Some(json!(7))), None);
        assert_eq!(named(Some(json!("other"))), None);
    }

    /// A `null` tag names the branch whose tag may be `null`, by its `type`, its list or a union beside
    /// them, unless that union and the list agree on no `null`.
    #[test_util::test]
    fn a_null_tag_names_the_branch_whose_tag_may_be_null() {
        let tool = |kind: Value| {
            json!({
                "type": "object",
                "required": ["type"],
                "properties": {"type": kind, "size": {"type": "integer"}},
            })
        };
        for (kind, null) in [
            (json!({"type": ["string", "null"], "enum": ["a"]}), Some(0)),
            (json!({"type": "string", "enum": ["a", null]}), Some(0)),
            (
                json!({"type": ["string", "null"], "enum": ["a", null]}),
                Some(0),
            ),
            (json!({"enum": ["a", null]}), Some(0)),
            (
                json!({"type": "string", "anyOf": [{"const": "a"}, {"type": "null"}]}),
                Some(0),
            ),
            (
                json!({"enum": ["a", null], "anyOf": [{"const": "a"}, {"const": "z"}]}),
                None,
            ),
            (
                json!({"anyOf": [{"const": "a"}, {"type": "null"}]}),
                Some(0),
            ),
        ] {
            let (shapes, _) = shapes_of(with_schemas(json!({
                "A": tool(kind.clone()),
                "B": tool(json!({"const": "b"})),
                "Union": {"oneOf": [
                    {"$ref": "#/components/schemas/A"},
                    {"$ref": "#/components/schemas/B"},
                ]},
            })))?;
            let Shape::Union(union) = shape_of(&shapes, "Union")? else {
                panic!("expected a union");
            };
            let tag = union.tag.as_ref().ok_or_eyre("the constants are the tag")?;
            assert_eq!(tag.null, null, "{kind}");
        }
    }

    /// A union that has to carry its tag shares a variant with one that could consume it.
    /// Consuming would take the tag off the shared variant, where the first union still reads it,
    /// so both carry it, whichever of the two is settled first.
    #[test_util::test]
    fn a_union_forced_to_carry_its_tag_keeps_it_on_a_variant_another_union_shares() {
        let named = |constant: Value| {
            json!({
                "type": "object",
                "required": ["kind"],
                "properties": {"kind": constant, "size": {"type": "integer"}},
            })
        };
        let refs = |names: [&str; 2]| json!({"oneOf": names.map(|name| json!({"$ref": format!("#/components/schemas/{name}")}))});
        // The forced union first in proposal order, then second.
        for (forced, consuming) in [("AForced", "BConsuming"), ("BForced", "AConsuming")] {
            let mut schemas = serde_json::Map::new();
            schemas.insert("Shared".to_owned(), named(json!({"const": "shared"})));
            schemas.insert(
                "Aliased".to_owned(),
                named(json!({"enum": ["aliased", "alias"]})),
            );
            schemas.insert("Plain".to_owned(), named(json!({"const": "plain"})));
            schemas.insert(forced.to_owned(), refs(["Shared", "Aliased"]));
            schemas.insert(consuming.to_owned(), refs(["Shared", "Plain"]));
            let (shapes, _) = shapes_of(with_schemas(Value::Object(schemas)))?;
            for name in [forced, consuming] {
                let Shape::Union(union) = shape_of(&shapes, name)? else {
                    panic!("{name}: expected a union");
                };
                assert_eq!(
                    union.tag.as_ref().map(|tag| tag.style),
                    Some(TagStyle::Carried),
                    "{name}"
                );
            }
            // The shared variant keeps the property both unions read.
            let Shape::Struct(shared) = shape_of(&shapes, "Shared")? else {
                panic!("expected a struct");
            };
            assert!(
                shared.fields.iter().any(|field| field.wire == "kind"),
                "{forced} first"
            );
        }
    }

    /// A tag that does not decide every payload is not read as one where it would guess.
    #[test_util::test]
    fn a_missing_tag_two_branches_could_take_or_an_open_tag_names_no_branch() {
        let tool = |kind: Value, required: Value| {
            json!({
                "type": "object",
                "required": required,
                "properties": {"type": kind, "size": {"type": "integer"}},
            })
        };
        let (shapes, _) = shapes_of(with_schemas(json!({
            "A": tool(json!({"enum": ["a", null]}), json!([])),
            "B": tool(json!({"enum": ["b", null]}), json!([])),
            "TwoOptional": {"oneOf": [
                {"$ref": "#/components/schemas/A"},
                {"$ref": "#/components/schemas/B"},
            ]},
            "Open": tool(json!({"anyOf": [{"const": "open"}, {"type": "string"}]}), json!(["type"])),
            "Closed": tool(json!({"const": "closed"}), json!(["type"])),
            "OpenTag": {"oneOf": [
                {"$ref": "#/components/schemas/Open"},
                {"$ref": "#/components/schemas/Closed"},
            ]},
            "Shared": tool(json!({"enum": ["c", "d"]}), json!(["type"])),
            "Clash": tool(json!({"const": "d"}), json!(["type"])),
            "SharedTag": {"oneOf": [
                {"$ref": "#/components/schemas/Shared"},
                {"$ref": "#/components/schemas/Clash"},
            ]},
        })))?;

        // Both branches may leave the tag out or set it to `null`, so neither names the branch.
        let Shape::Union(two) = shape_of(&shapes, "TwoOptional")? else {
            panic!("expected a union");
        };
        let tag = two
            .tag
            .as_ref()
            .ok_or_eyre("the constants are still the tag")?;
        assert_eq!((tag.absent, tag.null), (None, None));
        assert!(two.tagged_position(None).is_none());

        // A branch whose tag takes any string does not name itself, so nothing is a tag.
        // A spelling two branches share does not either.
        for name in ["OpenTag", "SharedTag"] {
            assert!(
                !matches!(
                    shape_of(&shapes, name)?,
                    Shape::Union(Union { tag: Some(_), .. })
                ),
                "{name}"
            );
        }
    }

    #[test_util::test]
    fn a_variant_used_outside_its_union_keeps_its_tag_property_and_the_union_carries_the_tag() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "A": {"type": "object", "properties": {"kind": {"type": "string"}, "shared": {"type": "string"}}},
            "B": {"type": "object", "properties": {"kind": {"type": "string"}, "shared": {"type": "string"}}},
            "Either": {
                "oneOf": [
                    {"$ref": "#/components/schemas/A"},
                    {"$ref": "#/components/schemas/B"},
                ],
                "discriminator": {"propertyName": "kind"},
            },
            // The use that makes consuming a loss: here `kind` really is on the wire.
            "Holder": {"type": "object", "properties": {"a": {"$ref": "#/components/schemas/A"}}},
        })))?;
        // Consuming would strip `kind` off `A` and lose it at `Holder.a`, so the tag stays on the
        // variants and the union dispatches without taking it. Nothing is lost anywhere, which is
        // why this settles silently.
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let Shape::Union(either) = shape_of(&shapes, "Either")? else {
            panic!("expected a union");
        };
        assert_eq!(
            either.tag,
            Some(Tag {
                property: "kind".to_owned(),
                style: TagStyle::Carried,
                absent: None,
                null: None,
                shared: false,
                kinds: Vec::new(),
            })
        );
        let Shape::Struct(a) = shape_of(&shapes, "A")? else {
            panic!("expected a struct");
        };
        assert_eq!(a.fields.len(), 2);
    }

    #[test_util::test]
    fn a_union_whose_variant_lacks_the_tag_property_cannot_carry_it_and_degrades() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "A": {"type": "object", "properties": {"kind": {"type": "string"}, "shared": {"type": "string"}}},
            // No `kind` here: replaying a payload into `B` would drop the tag on the way through,
            // and serializing the value again would lose it.
            "B": {"type": "object", "properties": {"shared": {"type": "string"}}},
            "Either": {
                "oneOf": [
                    {"$ref": "#/components/schemas/A"},
                    {"$ref": "#/components/schemas/B"},
                ],
                "discriminator": {"propertyName": "kind"},
            },
            "Holder": {"type": "object", "properties": {"a": {"$ref": "#/components/schemas/A"}}},
        })))?;
        assert_eq!(shape_of(&shapes, "Either")?, &Shape::Any);
        let reported = diagnostics
            .iter()
            .find(|d| d.class() == crate::BreakageClass::DiscriminatorEdgeCase)
            .ok_or_eyre("test fixture should contain this value")?;
        assert!(
            reported.detail().contains("outside this union"),
            "{reported}"
        );
        assert!(
            reported
                .detail()
                .contains("cannot carry the tag themselves"),
            "{reported}"
        );
    }

    #[test_util::test]
    fn a_borrowed_variant_without_the_tag_property_does_not_stop_consumption() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "A": {"type": "object", "properties": {"shared": {"type": "string"}}},
            "B": {"type": "object", "properties": {"shared": {"type": "string"}}},
            "Either": {
                "oneOf": [
                    {"$ref": "#/components/schemas/A"},
                    {"$ref": "#/components/schemas/B"},
                ],
                "discriminator": {"propertyName": "kind"},
            },
            // Borrowed — but `A` never declared `kind`, so there is nothing to take off it and
            // nothing this position could lose. The union writes the tag itself either way.
            "Holder": {"type": "object", "properties": {"a": {"$ref": "#/components/schemas/A"}}},
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let Shape::Union(either) = shape_of(&shapes, "Either")? else {
            panic!("expected a union");
        };
        assert_eq!(
            either.tag,
            Some(Tag {
                property: "kind".to_owned(),
                style: TagStyle::Consumed,
                absent: None,
                null: None,
                shared: false,
                kinds: Vec::new(),
            })
        );
    }

    #[test_util::test]
    fn unions_sharing_a_variant_settle_on_carrying_the_tag_together() {
        // `Second` cannot consume, because `C` is used at `Holder.c` — so it carries. That makes
        // `A`'s payloads at `Second`'s positions carry `kind` on the wire, so `First` cannot strip
        // it either, and the settlement takes a second round to notice: `First` is asked again
        // once `Second`'s variant edges count as borrowed.
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "A": {"type": "object", "properties": {"kind": {"type": "string"}, "shared": {"type": "string"}}},
            "B": {"type": "object", "properties": {"kind": {"type": "string"}, "shared": {"type": "string"}}},
            "C": {"type": "object", "properties": {"kind": {"type": "string"}, "shared": {"type": "string"}}},
            "First": {
                "oneOf": [{"$ref": "#/components/schemas/A"}, {"$ref": "#/components/schemas/B"}],
                "discriminator": {"propertyName": "kind"},
            },
            "Second": {
                "oneOf": [{"$ref": "#/components/schemas/A"}, {"$ref": "#/components/schemas/C"}],
                "discriminator": {"propertyName": "kind"},
            },
            "Holder": {"type": "object", "properties": {"c": {"$ref": "#/components/schemas/C"}}},
        })))?;
        // Both carried: every variant keeps `kind`, each value carries its own tag, and no union
        // takes anything off a type — so there is no multi-parent finding to report either.
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        for union_name in ["First", "Second"] {
            let Shape::Union(union) = shape_of(&shapes, union_name)? else {
                panic!("expected a union");
            };
            assert_eq!(
                union.tag,
                Some(Tag {
                    property: "kind".to_owned(),
                    style: TagStyle::Carried,
                    absent: None,
                    null: None,
                    shared: false,
                    kinds: Vec::new(),
                }),
                "{union_name}"
            );
        }
        for variant_name in ["A", "B", "C"] {
            let Shape::Struct(variant) = shape_of(&shapes, variant_name)? else {
                panic!("expected a struct");
            };
            assert!(
                variant.fields.iter().any(|field| field.wire == "kind"),
                "{variant_name} lost `kind`: {variant:?}"
            );
        }
    }

    #[test_util::test]
    fn a_union_nothing_tells_apart_is_not_matched_against_whichever_branch_parses_first() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "A": {"type": "object", "properties": {"shared": {"type": "string"}}},
            "B": {"type": "object", "properties": {"shared": {"type": "string"}, "extra": {"type": "string"}}},
            // No discriminator, no required property either declares alone, no constants: an
            // untagged enum would read every `B` payload as an `A` and drop `extra`.
            "Either": {"oneOf": [
                {"$ref": "#/components/schemas/A"},
                {"$ref": "#/components/schemas/B"},
            ]},
        })))?;
        assert_eq!(shape_of(&shapes, "Either")?, &Shape::Any);
        let reported = diagnostics
            .iter()
            .find(|d| d.class() == crate::BreakageClass::WildUnion)
            .ok_or_eyre("test fixture should contain this value")?;
        assert!(reported.detail().contains("no discriminator"), "{reported}");
    }

    #[test_util::test]
    fn a_branch_that_accepts_a_later_ones_payloads_is_not_told_apart_by_it() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Base": {"type": "object", "properties": {"name": {"type": "string"}}},
            "Extended": {
                "type": "object",
                "properties": {"name": {"type": "string"}, "id": {"type": "string"}},
                "required": ["id"],
            },
            // `Extended` requires something `Base` does not declare, which tells `Base`'s payloads
            // apart from `Extended` — the direction that does not matter, because `Base` is tried
            // first and is open, so it accepts `{"name": …, "id": …}` and drops the `id`.
            "Envelope": {"anyOf": [
                {"$ref": "#/components/schemas/Base"},
                {"$ref": "#/components/schemas/Extended"},
            ]},
        })))?;
        assert_eq!(shape_of(&shapes, "Envelope")?, &Shape::Any);
        assert!(
            diagnostics
                .iter()
                .any(|d| d.class() == crate::BreakageClass::WildUnion),
            "{diagnostics:?}"
        );
    }

    #[test_util::test]
    fn the_same_two_branches_in_the_other_order_need_no_tag() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Base": {"type": "object", "properties": {"name": {"type": "string"}}},
            "Extended": {
                "type": "object",
                "properties": {"name": {"type": "string"}, "id": {"type": "string"}},
                "required": ["id"],
            },
            "Envelope": {"anyOf": [
                {"$ref": "#/components/schemas/Extended"},
                {"$ref": "#/components/schemas/Base"},
            ]},
        })))?;
        // The pair is the same and the reading is sound: an `Extended` payload matches `Extended`,
        // and a `Base` payload has no `id` for `Extended` to find, so it falls through. Paired with
        // `a_branch_that_accepts_a_later_ones_payloads_is_not_told_apart_by_it`, this is why the
        // question has to be asked in declaration order — one pair of branches, two orders, and
        // only one of them sound, so a symmetric test cannot be right about both.
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let Shape::Union(envelope) = shape_of(&shapes, "Envelope")? else {
            panic!("expected a union");
        };
        assert_eq!(envelope.tag, None);
        assert_eq!(envelope.variants.len(), 2);
    }

    #[test_util::test]
    fn one_property_holding_two_kinds_tells_the_branches_apart() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            // `workos` returns exactly this from one status. The branches share every property
            // name, which is what makes them look alike — but `message` is a string in one and a
            // list in the other, and deserializing a list into a `String` is an error, which is a
            // fall-through to the next variant rather than a wrong match.
            "Error": {"oneOf": [
                {
                    "type": "object", "required": ["message"],
                    "properties": {"message": {"type": "string"}},
                },
                {
                    "type": "object", "required": ["message", "error"],
                    "properties": {
                        "message": {"type": "array", "items": {"type": "string"}},
                        "error": {"type": "string"},
                    },
                },
            ]},
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let Shape::Union(error) = shape_of(&shapes, "Error")? else {
            panic!("expected a union");
        };
        assert_eq!(error.tag, None);
        assert_eq!(error.variants.len(), 2);
    }

    #[test_util::test]
    fn a_closed_branch_is_told_apart_by_what_a_later_one_requires() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Base": {
                "type": "object",
                "properties": {"name": {"type": "string"}},
                "additionalProperties": false,
            },
            "Extended": {
                "type": "object",
                "properties": {"name": {"type": "string"}, "id": {"type": "string"}},
                "required": ["id"],
            },
            "Envelope": {"anyOf": [
                {"$ref": "#/components/schemas/Base"},
                {"$ref": "#/components/schemas/Extended"},
            ]},
        })))?;
        // Closing `Base` is what makes the first order sound too: it is the one shape that turns a
        // payload down for carrying something extra, and every `Extended` payload carries `id`.
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let Shape::Union(envelope) = shape_of(&shapes, "Envelope")? else {
            panic!("expected a union");
        };
        assert_eq!(envelope.tag, None);
    }

    #[test_util::test]
    fn a_branch_that_becomes_arbitrary_json_tells_nothing_apart() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            // A bare enumeration of objects narrows nothing progeny can type, so the branch is
            // `serde_json::Value` — which accepts every payload and would swallow `Payload`.
            "Loose": {"enum": [{"a": 1}, {"b": 2}]},
            "Payload": {
                "type": "object",
                "properties": {"k": {"type": "string"}},
                "required": ["k"],
            },
            "Either": {"anyOf": [
                {"$ref": "#/components/schemas/Loose"},
                {"$ref": "#/components/schemas/Payload"},
            ]},
        })))?;
        assert_eq!(shape_of(&shapes, "Either")?, &Shape::Any);
        assert!(
            diagnostics
                .iter()
                .any(|d| d.class() == crate::BreakageClass::WildUnion),
            "{diagnostics:?}"
        );
    }

    /// Whether classifying `schemas` reported a wild union, and typed `name` as arbitrary JSON.
    fn degrades_as_wild_union(schemas: Value, name: &str) -> eyre::Result<bool> {
        let (shapes, diagnostics) = shapes_of(with_schemas(schemas))?;
        let reported = diagnostics
            .iter()
            .any(|d| d.class() == crate::BreakageClass::WildUnion);
        Ok(reported && apart_from_null(&shapes, name)? == &Shape::Any)
    }

    /// Whether a schema degrades to arbitrary JSON because a branch would drop members declared
    /// beside its union, and the diagnostic names `members`.
    fn degrades_for_members_beside(
        schemas: Value,
        name: &str,
        members: &str,
    ) -> eyre::Result<bool> {
        let (shapes, diagnostics) = shapes_of(with_schemas(schemas))?;
        let reported = diagnostics.iter().any(|d| {
            d.class() == crate::BreakageClass::UnsupportedConstruct
                && d.detail().contains(&format!("declares {members} beside"))
        });
        Ok(reported && apart_from_null(&shapes, name)? == &Shape::Any)
    }

    /// The `ImageUserInput` of issue #26, with its union under `keyword` and `branch` as the
    /// second branch.
    fn image(keyword: &str, branch: &Value) -> Value {
        json!({
            "type": "object",
            "required": ["type"],
            "properties": {
                "type": {"type": "string", "enum": ["image"]},
                "detail": {"type": "string"},
            },
            keyword: [
                {"type": "object", "required": ["url"],
                 "properties": {"url": {"type": "string"}}},
                branch,
            ],
        })
    }

    /// A struct with a `#[serde(flatten)]` enum member, as `schemars` exports it, is that
    /// struct again: the members beside the union are its fields, and the union, a type of its
    /// own, reads the rest.
    #[test_util::test]
    fn members_beside_a_union_no_branch_names_are_a_struct_with_the_union_flattened() {
        let file_id = json!({"type": "object", "required": ["fileId"],
                             "properties": {"fileId": {"type": "string"}}});
        for keyword in ["anyOf", "oneOf"] {
            let (shapes, diagnostics) = shapes_of(with_schemas(
                json!({ "ImageUserInput": image(keyword, &file_id) }),
            ))?;
            let Shape::Struct(structure) = shape_of(&shapes, "ImageUserInput")? else {
                eyre::bail!("{keyword}: not a struct");
            };
            let wires: Vec<&str> = structure
                .fields
                .iter()
                .map(|field| field.wire.as_str())
                .collect();
            assert_eq!(wires, ["detail", "type"], "{keyword}");
            assert_eq!(structure.extra, Extra::Open, "{keyword}");
            // The union is keyed apart from the struct, and holds both branches.
            let Some(branches) = &structure.flattened else {
                eyre::bail!("{keyword}: no flattened union");
            };
            assert!(branches.is_branches(), "{keyword}");
            let variants = match shapes.get(branches) {
                Some(Shape::Union(union)) => union.variants.len(),
                Some(Shape::Keyed(keyed)) => keyed.variants.len(),
                other => eyre::bail!("{keyword}: the flattened key is {other:?}"),
            };
            assert_eq!(variants, 2, "{keyword}");
            // Nothing is lost, so nothing is reported.
            assert!(
                !diagnostics
                    .iter()
                    .any(|d| d.class() == BreakageClass::UnsupportedConstruct),
                "{keyword}: {diagnostics:?}"
            );
        }
    }

    /// The field beside a flattened union takes its member before the union sees it, so the schema is
    /// arbitrary JSON where a branch says more of the member than the field would keep.
    #[test_util::test]
    fn a_member_beside_a_union_keeps_what_a_branch_says_of_undeclared_ones() {
        let object =
            |member: &str| json!({"type": "object", "properties": {member: {"type": "string"}}});
        let tagged = |kind: &str| {
            json!({
                "type": "object",
                "required": ["kind"],
                "properties": {"kind": {"type": "string", "enum": [kind]}},
            })
        };
        let text = json!({"type": "string"});
        let maybe_text = json!({"anyOf": [text, {"type": "null"}]});
        let itself = json!({"$ref": "#/components/schemas/Directory"});
        let list = |item: Value| json!({"type": "array", "items": item});
        let (home, homes) = (object("label"), list(object("label")));
        let patterns = json!({"^h": object("id"), "^x-": text});
        for (home, keyword, others, kept) in [
            (&home, "additionalProperties", object("id"), false),
            (&home, "patternProperties", patterns.clone(), false),
            (
                &home,
                "additionalProperties",
                json!({"patternProperties": patterns}),
                false,
            ),
            (&homes, "additionalProperties", list(object("id")), false),
            (&home, "additionalProperties", object("label"), true),
            (&home, "additionalProperties", json!({}), true),
            // A scalar has nothing in it to lose, and no value is of two kinds.
            (&text, "additionalProperties", maybe_text, true),
            (&homes, "additionalProperties", object("id"), true),
            (&itself, "additionalProperties", json!({}), true),
        ] {
            let mut local = tagged("local");
            local[keyword] = others.clone();
            let mut path = json!({"type": "object", "required": ["path"],
                                  "properties": {"path": {"type": "string"}}});
            path[keyword] = others.clone();
            let mut nested = tagged("local");
            nested["anyOf"] = json!([
                path,
                {"type": "object", "required": ["url"], "properties": {"url": {"type": "string"}}},
            ]);
            for branch in [local, nested] {
                let (shapes, diagnostics) = shapes_of(with_schemas(json!({
                    "Directory": {
                        "type": "object",
                        "properties": {"home": home},
                        "oneOf": [branch, tagged("remote")],
                    },
                    "Either": {"anyOf": [object("kind"), itself]},
                    "Or": {"anyOf": [itself, text]},
                })))?;
                let directory = shape_of(&shapes, "Directory")?;
                let flattened = matches!(directory, Shape::Struct(it) if it.flattened.is_some());
                assert_eq!(flattened, kept, "{home}, {others}: {directory:?}");
                assert_eq!(*directory == Shape::Any, !kept, "{home}, {others}");
                // An object tried before it would drop `home`, and it would take every string.
                if !kept {
                    assert_eq!(
                        shape_of(&shapes, "Either")?,
                        &Shape::Any,
                        "{home}, {others}"
                    );
                    assert_eq!(shape_of(&shapes, "Or")?, &Shape::Any, "{home}, {others}");
                }
                let mut found = diagnostics.iter();
                let reported = found.any(|it| it.detail().contains("`home` beside"));
                assert_eq!(reported, !kept, "{home}, {others}: {diagnostics:?}");
            }
        }
    }

    /// A branch that is itself members beside a union flattens too, so the outer struct keeps
    /// its own members, as `schemars` exports a flattened enum one of whose variants flattens
    /// another (#167).
    #[test_util::test]
    fn a_branch_that_flattens_its_own_union_keeps_the_outer_union_flattened() {
        let item = json!({
            "type": "object",
            "properties": {"startedAtMs": {"type": ["integer", "null"], "format": "int64"}},
            "oneOf": [
                {"title": "TextItem", "type": "object", "required": ["type", "text"],
                 "properties": {"type": {"type": "string", "enum": ["text"]},
                                "text": {"type": "string"}}},
                {"title": "ImageItem", "type": "object", "required": ["type"],
                 "properties": {"type": {"type": "string", "enum": ["image"]}},
                 "anyOf": [
                     {"title": "FileId", "type": "object", "required": ["fileId"],
                      "properties": {"fileId": {"type": "string"}}},
                     {"title": "Inline", "type": "object", "required": ["result"],
                      "properties": {"result": {"type": "string"}}},
                 ]},
            ],
        });
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({ "Item": item })))?;
        let Shape::Struct(structure) = shape_of(&shapes, "Item")? else {
            eyre::bail!("`Item` is not a struct: {diagnostics:?}");
        };
        let wires: Vec<&str> = structure
            .fields
            .iter()
            .map(|field| field.wire.as_str())
            .collect();
        assert_eq!(wires, ["startedAtMs"]);
        let Some(branches) = &structure.flattened else {
            eyre::bail!("no flattened union");
        };
        // The image branch is a struct with its own union flattened beside its members.
        let Some(Shape::Union(union)) = shapes.get(branches) else {
            eyre::bail!("the flattened key is {:?}", shapes.get(branches));
        };
        let variants: Vec<&ShapeKey> = union
            .variants
            .iter()
            .map(|variant| &variant.shape)
            .collect();
        let nested = variants.iter().any(|key| {
            matches!(shapes.get(key), Some(Shape::Struct(inner)) if inner.flattened.is_some())
        });
        assert!(nested, "{variants:?}");
        assert!(
            !diagnostics
                .iter()
                .any(|d| d.class() == BreakageClass::UnsupportedConstruct),
            "{diagnostics:?}"
        );
    }

    /// `Item` of issue #167 with `image` as its second branch, whose own union holds `inner`.
    fn nested_item(image: &Value) -> Value {
        json!({
            "type": "object",
            "properties": {"startedAtMs": {"type": ["integer", "null"], "format": "int64"}},
            "oneOf": [
                {"type": "object", "required": ["type", "text"],
                 "properties": {"type": {"type": "string", "enum": ["text"]},
                                "text": {"type": "string"}}},
                image,
            ],
        })
    }

    /// A nested branch that claims a member of the outer struct keeps the outer schema degraded,
    /// and a cycle through nested unions ends and degrades both schemas.
    #[test_util::test]
    fn a_nested_union_that_cannot_keep_the_outer_members_still_degrades() {
        let image = |inner: Value| {
            json!({"type": "object", "required": ["type"],
                   "properties": {"type": {"type": "string", "enum": ["image"]}},
                   "anyOf": [inner, {"type": "object", "required": ["result"],
                                     "properties": {"result": {"type": "string"}}}]})
        };
        let collides = image(
            json!({"type": "object", "required": ["fileId"], "properties": {
                "fileId": {"type": "string"}, "startedAtMs": {"type": "integer"},
            }}),
        );
        assert!(degrades_for_members_beside(
            json!({"Item": nested_item(&collides)}),
            "Item",
            "`startedAtMs`"
        )?);

        // Two schemas whose unions name each other.
        let schemas = json!({
            "A": {"type": "object", "properties": {"a": {"type": "string"}},
                  "oneOf": [{"$ref": "#/components/schemas/B"},
                            {"type": "object", "required": ["c"], "properties": {"c": {"type": "string"}}}]},
            "B": {"type": "object", "properties": {"b": {"type": "string"}},
                  "anyOf": [{"$ref": "#/components/schemas/A"},
                            {"type": "object", "required": ["d"], "properties": {"d": {"type": "string"}}}]},
        });
        let (shapes, _) = shapes_of(with_schemas(schemas))?;
        assert_eq!(shape_of(&shapes, "A")?, &Shape::Any);
        assert_eq!(shape_of(&shapes, "B")?, &Shape::Any);
    }

    /// `Text` and `Image` of issue #167 as components, where `Image` declares no `type` of its own
    /// and its own union's `FileId` branch reads it, and `Item` with both beside `startedAtMs`.
    fn tag_read_inside(base: &Value) -> Value {
        json!({
            "Base": base,
            "Text": {"allOf": [{"$ref": "#/components/schemas/Base"},
                {"type": "object", "required": ["type", "text"], "properties": {
                    "type": {"type": "string", "enum": ["text"]}, "text": {"type": "string"}}}]},
            "Image": {"allOf": [{"$ref": "#/components/schemas/Base"},
                {"type": "object", "properties": {"size": {"type": "integer"}},
                 "anyOf": [
                     {"type": "object", "required": ["type", "fileId"], "properties": {
                         "type": {"type": "string", "enum": ["image"]},
                         "fileId": {"type": "string"}}},
                     {"type": "object", "required": ["result"],
                      "properties": {"result": {"type": "string"}}},
                 ]}]},
            "Item": {"type": "object",
                     "properties": {"startedAtMs": {"type": "integer"}},
                     "oneOf": [{"$ref": "#/components/schemas/Text"},
                               {"$ref": "#/components/schemas/Image"}]},
        })
    }

    /// A union that dispatches on a tag only a union flattened into one of its variants reads
    /// would take the tag first, so that union is arbitrary JSON, and the members beside it stay a
    /// struct.
    #[test_util::test]
    fn a_tag_only_a_flattened_union_reads_degrades_the_union_around_it() {
        let mapping = json!({"propertyName": "type", "mapping": {
            "text": "#/components/schemas/Text", "image": "#/components/schemas/Image"}});
        let family = json!([{"$ref": "#/components/schemas/Text"},
                            {"$ref": "#/components/schemas/Image"}]);
        let bases = [
            (
                "a base",
                json!({"type": "object", "discriminator": mapping}),
            ),
            (
                "a base naming its subtypes",
                json!({"type": "object", "discriminator": mapping, "oneOf": family}),
            ),
        ];
        for (case, base) in bases {
            let (shapes, diagnostics) = shapes_of(with_schemas(tag_read_inside(&base)))?;
            let Shape::Struct(structure) = shape_of(&shapes, "Item")? else {
                eyre::bail!("{case}: `Item` is not a struct: {diagnostics:?}");
            };
            let Some(union) = &structure.flattened else {
                eyre::bail!("{case}: no flattened union");
            };
            assert_eq!(shapes.get(union), Some(&Shape::Any), "{case}");
            assert!(
                diagnostics
                    .iter()
                    .any(|d| d.class() == BreakageClass::DiscriminatorEdgeCase
                        && d.detail().contains("flattened into it")),
                "{case}: {diagnostics:?}"
            );
        }
    }

    /// A family whose base maps `format` to `Wide` and `Tall`, `Item` declaring `format` beside a
    /// union of them, and `Image` flattening them inside `Nested`'s union. When `overlapping`,
    /// `Tall`'s payloads fit `Wide`, so only the mapping tells the two apart.
    fn format_family(overlapping: bool) -> Value {
        let (tall, tall_members) = if overlapping {
            (
                json!(["width", "height"]),
                json!({"width": {"type": "integer"}, "height": {"type": "integer"}}),
            )
        } else {
            (json!(["height"]), json!({"height": {"type": "integer"}}))
        };
        let family = json!([{"$ref": "#/components/schemas/Wide"},
                            {"$ref": "#/components/schemas/Tall"}]);
        json!({
            "Shape": {"type": "object",
                      "discriminator": {"propertyName": "format", "mapping": {
                          "wide": "#/components/schemas/Wide", "tall": "#/components/schemas/Tall"}},
                      "oneOf": family},
            "Wide": {"allOf": [{"$ref": "#/components/schemas/Shape"},
                {"type": "object", "required": ["width"], "properties": {"width": {"type": "integer"}}}]},
            "Tall": {"allOf": [{"$ref": "#/components/schemas/Shape"},
                {"type": "object", "required": tall, "properties": tall_members}]},
            "Item": {"type": "object", "properties": {"format": {"type": "string"}}, "oneOf": family},
            "Nullable": {"type": ["object", "null"], "properties": {"format": {"type": "string"}},
                         "oneOf": family},
            "Image": {"type": "object", "required": ["type"],
                      "properties": {"type": {"type": "string", "enum": ["image"]}},
                      "anyOf": family},
            "Nested": {"type": "object", "properties": {"format": {"type": "string"}}, "oneOf": [
                {"type": "object", "required": ["type", "text"], "properties": {
                    "type": {"type": "string", "enum": ["text"]}, "text": {"type": "string"}}},
                {"$ref": "#/components/schemas/Image"},
            ]},
        })
    }

    /// The shape of the union flattened into the struct `name`, nullable or not.
    fn flattened_of<'a>(shapes: &'a Shapes, name: &str) -> eyre::Result<&'a Shape> {
        let structure = match apart_from_null(shapes, name)? {
            Shape::Struct(structure) => structure,
            other => eyre::bail!("`{name}` is not a struct: {other:?}"),
        };
        let Some(union) = &structure.flattened else {
            eyre::bail!("`{name}` flattens no union");
        };
        shapes
            .get(union)
            .ok_or_eyre("the flattened union has no shape")
    }

    /// A member beside a union takes a tag the union inherits only where the union dispatches on
    /// it: the union is then arbitrary JSON beside the member, directly or one union down, and
    /// stays typed where its branches tell themselves apart without it.
    #[test_util::test]
    fn a_member_beside_a_union_takes_an_inherited_tag_only_where_it_is_read() {
        let (shapes, diagnostics) = shapes_of(with_schemas(format_family(false)))?;
        for name in ["Item", "Nullable", "Image"] {
            assert_ne!(
                flattened_of(&shapes, name)?,
                &Shape::Any,
                "{name}: {diagnostics:?}"
            );
        }
        assert!(matches!(flattened_of(&shapes, "Nested")?, Shape::Union(_)));

        let (shapes, diagnostics) = shapes_of(with_schemas(format_family(true)))?;
        for name in ["Item", "Nullable", "Image"] {
            assert_eq!(
                flattened_of(&shapes, name)?,
                &Shape::Any,
                "{name}: {diagnostics:?}"
            );
        }
        assert!(matches!(flattened_of(&shapes, "Nested")?, Shape::Union(_)));
        assert!(
            diagnostics
                .iter()
                .any(|d| d.class() == BreakageClass::DiscriminatorEdgeCase
                    && d.detail()
                        .contains("a struct it is flattened into reads `format`")),
            "{diagnostics:?}"
        );
    }

    /// Each level of a nested flatten may dispatch on a tag of its own: the outer union reads
    /// `type`, which the image declares itself, and the image's union reads `format`.
    #[test_util::test]
    fn each_level_of_a_nested_flatten_keeps_its_own_tag() {
        let image = json!({
            "type": "object", "required": ["type"],
            "properties": {"type": {"type": "string", "enum": ["image"]}},
            "discriminator": {"propertyName": "format"},
            "anyOf": [
                {"title": "FileId", "type": "object", "required": ["format", "fileId"],
                 "properties": {"format": {"type": "string", "enum": ["file"]},
                                "fileId": {"type": "string"}}},
                {"title": "Inline", "type": "object", "required": ["format", "result"],
                 "properties": {"format": {"type": "string", "enum": ["inline"]},
                                "result": {"type": "string"}}},
            ],
        });
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({"Item": nested_item(&image)})))?;
        let Shape::Struct(structure) = shape_of(&shapes, "Item")? else {
            eyre::bail!("`Item` is not a struct: {diagnostics:?}");
        };
        let Some(union) = &structure.flattened else {
            eyre::bail!("no flattened union");
        };
        let tag_of = |key: &super::ShapeKey| match shapes.get(key) {
            Some(Shape::Union(union)) => union.tag.as_ref().map(|tag| tag.property.clone()),
            _ => None,
        };
        assert_eq!(tag_of(union).as_deref(), Some("type"), "{diagnostics:?}");
        let Some(Shape::Union(outer)) = shapes.get(union) else {
            eyre::bail!("the outer union is not a union");
        };
        let inner = outer
            .variants
            .iter()
            .find_map(|variant| match shapes.get(&variant.shape) {
                Some(Shape::Struct(image)) => image.flattened.as_ref(),
                _ => None,
            });
        let inner = inner.ok_or_eyre("the image flattens no union")?;
        assert_eq!(tag_of(inner).as_deref(), Some("format"), "{diagnostics:?}");
    }

    /// A member both the struct and a branch could read, or one a closed struct would refuse,
    /// keeps the union degraded, because the flattened struct would give it to one reader.
    #[test_util::test]
    fn members_beside_a_union_a_branch_also_names_still_degrade_the_union() {
        // A branch that redeclares `detail` would never see it: the struct's field takes it first.
        let redeclares = json!({"type": "object", "required": ["fileId"], "properties": {
            "fileId": {"type": "string"}, "detail": {"type": "string"},
        }});
        // A branch that only requires `type` names it too.
        let requires = json!({"type": "object", "required": ["fileId", "type"],
                              "properties": {"fileId": {"type": "string"}}});
        for branch in [redeclares, requires] {
            assert!(
                degrades_for_members_beside(
                    json!({ "ImageUserInput": image("anyOf", &branch) }),
                    "ImageUserInput",
                    "`detail`, `type`",
                )?,
                "{branch}"
            );
        }
        // A closed struct says nothing of the branches' members, so they are its undeclared ones.
        let mut closed = image(
            "anyOf",
            &json!({"type": "object", "required": ["fileId"],
                    "properties": {"fileId": {"type": "string"}}}),
        );
        if let Some(object) = closed.as_object_mut() {
            object.insert("additionalProperties".to_owned(), json!(false));
        }
        assert!(degrades_for_members_beside(
            json!({ "ImageUserInput": closed }),
            "ImageUserInput",
            "`detail`, `type`",
        )?);
        // Patterns describe other members too, even ones that do not agree on a single type.
        let mut patterned = image(
            "anyOf",
            &json!({"type": "object", "required": ["fileId"],
                    "properties": {"fileId": {"type": "string"}}}),
        );
        if let Some(object) = patterned.as_object_mut() {
            object.insert(
                "patternProperties".to_owned(),
                json!({"^x-": {"type": "string"}, "^n-": {"type": "integer"}}),
            );
        }
        assert!(degrades_for_members_beside(
            json!({ "ImageUserInput": patterned }),
            "ImageUserInput",
            "`detail`, `type`, the members its `patternProperties` describes",
        )?);
        // A branch that is not an object has no members to sit beside the struct's.
        let branch = json!({"type": "string"});
        assert!(degrades_for_members_beside(
            json!({ "ImageUserInput": image("anyOf", &branch) }),
            "ImageUserInput",
            "`detail`, `type`",
        )?);
        // One branch is an alias rather than a union, and stays a reported degradation, however
        // many times it is listed.
        let url = json!({"type": "object", "required": ["url"],
                         "properties": {"url": {"type": "string"}}});
        let mut single = image("anyOf", &url);
        if let Some(branches) = single.get_mut("anyOf").and_then(Value::as_array_mut) {
            branches.truncate(1);
        }
        let mut repeated = image("anyOf", &json!({"$ref": "#/components/schemas/Url"}));
        if let Some(first) = repeated.pointer_mut("/anyOf/0") {
            *first = json!({"$ref": "#/components/schemas/Url"});
        }
        for schema in [single, repeated] {
            assert!(
                degrades_for_members_beside(
                    json!({ "ImageUserInput": schema.clone(), "Url": url.clone() }),
                    "ImageUserInput",
                    "`detail`, `type`",
                )?,
                "{schema}"
            );
        }
    }

    /// A branch whose members sit beside a union of its own is a struct, so it names itself by a
    /// constant among its members like any other, and the union around it reads that as its tag.
    #[test_util::test]
    fn a_branch_with_a_flattened_union_names_itself_by_its_own_constant() {
        let constant = |value: &str| json!({"type": "string", "enum": [value]});
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "UserInput": {"oneOf": [
                {"$ref": "#/components/schemas/TextUserInput"},
                {"$ref": "#/components/schemas/ImageUserInput"},
                {"$ref": "#/components/schemas/LocalAudioUserInput"},
            ]},
            "TextUserInput": {"type": "object", "required": ["text", "type"], "properties": {
                "text": {"type": "string"}, "type": constant("text"),
            }},
            "ImageUserInput": {
                "type": "object",
                "required": ["type"],
                "properties": {"detail": {"type": "string"}, "type": constant("image")},
                "anyOf": [
                    {"type": "object", "required": ["url"],
                     "properties": {"url": {"type": "string"}}},
                    {"type": "object", "required": ["fileId"],
                     "properties": {"fileId": {"type": "string"}}},
                ],
            },
            "LocalAudioUserInput": {"type": "object", "required": ["path", "type"], "properties": {
                "path": {"type": "string"}, "type": constant("localAudio"),
            }},
        })))?;
        assert!(
            !diagnostics
                .iter()
                .any(|d| d.class() == BreakageClass::WildUnion),
            "{diagnostics:?}"
        );
        let Shape::Union(input) = shape_of(&shapes, "UserInput")? else {
            eyre::bail!("not a union: {:?}", shape_of(&shapes, "UserInput")?);
        };
        assert_eq!(
            input.tag.as_ref().map(|tag| tag.property.as_str()),
            Some("type")
        );
        let tags: Vec<Option<&str>> = input
            .variants
            .iter()
            .map(|variant| variant.tag.as_deref())
            .collect();
        assert_eq!(tags, [Some("text"), Some("image"), Some("localAudio")]);
        // The image branch keeps its union flattened beside what is left of its own members.
        let Shape::Struct(image) = shape_of(&shapes, "ImageUserInput")? else {
            eyre::bail!("not a struct");
        };
        assert!(image.flattened.is_some());
    }

    /// A struct with a union flattened beside its members reads a payload as the open struct of
    /// those members, so a union matched by shape tells it from a sibling it cannot hold and
    /// refuses one it would swallow.
    #[test_util::test]
    fn a_branch_with_a_flattened_union_is_matched_by_its_own_members() {
        let flattening = |member: Value, required: &[&str]| {
            json!({
                "type": "object",
                "required": required,
                "properties": member,
                "anyOf": [
                    {"type": "object", "required": ["url"],
                     "properties": {"url": {"type": "string"}}},
                    {"type": "object", "required": ["fileId"],
                     "properties": {"fileId": {"type": "string"}}},
                ],
            })
        };
        let counted = json!({"type": "object", "required": ["count"],
                             "properties": {"count": {"type": "integer"}}});
        let either = json!({"oneOf": [
            {"$ref": "#/components/schemas/Image"},
            {"$ref": "#/components/schemas/Counted"},
        ]});
        // A required member the sibling never carries tells the two apart.
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Image": flattening(json!({"name": {"type": "string"}}), &["name"]),
            "Counted": counted.clone(),
            "Either": either.clone(),
        })))?;
        assert!(
            matches!(shape_of(&shapes, "Either")?, Shape::Union(union) if union.tag.is_none()),
            "{diagnostics:?}"
        );
        // Optional members alone admit the sibling's payload, which the earlier branch would
        // swallow.
        assert!(degrades_as_wild_union(
            json!({
                "Image": flattening(json!({"note": {"type": "string"}}), &[]),
                "Counted": counted,
                "Either": either,
            }),
            "Either",
        )?);
        // As the later branch its union may carry what the earlier one requires, here `x`, so
        // `{"x": …, "y": …}` would be read by the earlier one and lose `y`.
        assert!(degrades_as_wild_union(
            json!({
                "A": {"type": "object", "required": ["x"],
                      "properties": {"x": {"type": "string"}}},
                "B": {
                    "type": "object",
                    "required": ["y"],
                    "properties": {"y": {"type": "string"}},
                    "anyOf": [
                        {"type": "object", "required": ["x"],
                         "properties": {"x": {"type": "string"}}},
                        {"type": "object", "required": ["z"],
                         "properties": {"z": {"type": "string"}}},
                    ],
                },
                "Outer": {"anyOf": [
                    {"$ref": "#/components/schemas/A"},
                    {"$ref": "#/components/schemas/B"},
                ]},
            }),
            "Outer",
        )?);
    }

    /// A schema that degrades to arbitrary JSON before its union is read flattens nothing, so a
    /// member typed by it accepts a sibling's string and cannot tell the branches apart.
    #[test_util::test]
    fn a_degraded_schema_beside_a_union_is_no_object_to_match_by() {
        let union = json!({"anyOf": [
            {"type": "object", "required": ["url"], "properties": {"url": {"type": "string"}}},
            {"type": "object", "required": ["fileId"],
             "properties": {"fileId": {"type": "string"}}},
        ]});
        assert!(degrades_as_wild_union(
            json!({
                // Two parts each declaring a union collide, so this is arbitrary JSON.
                "Bad": {
                    "type": "object",
                    "properties": {"detail": {"type": "string"}},
                    "allOf": [union.clone(), union],
                },
                "A": {"type": "object", "properties": {"x": {"$ref": "#/components/schemas/Bad"}}},
                "B": {"type": "object", "required": ["x", "b"], "properties": {
                    "x": {"type": "string"}, "b": {"type": "string"},
                }},
                "Either": {"oneOf": [
                    {"$ref": "#/components/schemas/A"},
                    {"$ref": "#/components/schemas/B"},
                ]},
            }),
            "Either",
        )?);
    }

    /// Two open branches whose shared member is an object of each side's own, closed and
    /// requiring a member the other lacks, are told apart one level down, as issue #16's
    /// `MultiSelect` is.
    #[test_util::test]
    fn branches_told_apart_by_a_shared_members_own_members_are_matched_by_shape() {
        let strings = json!({"type": "array", "items": {"type": "string"}});
        let closed = |required: &str, member: Value| {
            json!({"type": "object", "additionalProperties": false, "required": [required],
                   "properties": {required: member}})
        };
        // Open at the top, so only the members one level down can tell the branches apart.
        let open = |items: &str| {
            json!({"type": "object", "required": ["items"], "properties": {
                "items": {"$ref": format!("#/components/schemas/{items}")},
            }})
        };
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "MultiSelect": {"anyOf": [
                {"$ref": "#/components/schemas/Untitled"},
                {"$ref": "#/components/schemas/Titled"},
            ]},
            "Untitled": open("UntitledItems"),
            "Titled": open("TitledItems"),
            "UntitledItems": closed("enum", strings.clone()),
            "TitledItems": closed("anyOf", strings),
        })))?;
        assert!(
            matches!(shape_of(&shapes, "MultiSelect")?, Shape::Union(union) if union.variants.len() == 2),
            "{diagnostics:?}"
        );
        // Members alike one level down tell nothing apart.
        assert!(degrades_as_wild_union(
            json!({
                "Either": {"anyOf": [
                    {"$ref": "#/components/schemas/First"},
                    {"$ref": "#/components/schemas/Second"},
                ]},
                "First": open("Items"),
                "Second": open("Items"),
                "Items": {"type": "object", "properties": {"x": {"type": "string"}}},
            }),
            "Either",
        )?);
    }

    /// A map may hold any member, so a member an earlier branch requires tells it from no map,
    /// one level down or at the top.
    #[test_util::test]
    fn a_map_is_not_shown_to_lack_a_member_it_does_not_declare() {
        let required_x = json!({"type": "object", "required": ["x"],
                                "properties": {"x": {"type": "string"}}});
        let map = json!({"type": "object", "additionalProperties": {"type": "string"}});
        let holder = |member: &Value| json!({"type": "object", "required": ["payload"], "properties": {"payload": member}});
        for (earlier, later) in [
            (holder(&required_x), holder(&map)),
            (required_x.clone(), map.clone()),
        ] {
            assert!(
                degrades_as_wild_union(
                    json!({
                        "A": earlier,
                        "B": later.clone(),
                        "Either": {"anyOf": [
                            {"$ref": "#/components/schemas/A"},
                            {"$ref": "#/components/schemas/B"},
                        ]},
                    }),
                    "Either",
                )?,
                "{later}"
            );
        }
        // A map whose every member is a number cannot hold the string an earlier branch insists
        // on, so the two are told apart.
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "A": required_x,
            "B": {"type": "object", "additionalProperties": {"type": "number"}},
            "Either": {"anyOf": [
                {"$ref": "#/components/schemas/A"},
                {"$ref": "#/components/schemas/B"},
            ]},
        })))?;
        assert!(
            matches!(shape_of(&shapes, "Either")?, Shape::Union(_)),
            "{diagnostics:?}"
        );
    }

    /// A member typed by a discriminator's base is the union its mapping names, which holds more
    /// than the base declares, so it tells no branch apart, one level down or by its kind.
    #[test_util::test]
    fn a_shared_member_that_names_its_subtypes_tells_nothing_apart() {
        let subtype = |own: &str| {
            json!({"allOf": [{"$ref": "#/components/schemas/Base"}, {
                "type": "object", "properties": {own: {"type": "string"}},
            }]})
        };
        let schemas = json!({
                "Base": {
                    "type": "object",
                    "required": ["kind"],
                    "properties": {"kind": {"type": "string"}},
                    "discriminator": {"propertyName": "kind", "mapping": {
                        "c": "#/components/schemas/C", "d": "#/components/schemas/D",
                    }},
                },
                "C": subtype("c"),
                "D": subtype("d"),
                "A": {"type": "object", "required": ["body"], "properties": {
                    "body": {"$ref": "#/components/schemas/Base"},
                }},
                "B": {"type": "object", "required": ["body", "extra"], "properties": {
                    "body": {"type": "object", "required": ["y"],
                             "properties": {"y": {"type": "string"}}},
                    "extra": {"type": "string"},
                }},
                // The base's union also holds a number, so neither a number nor a map of them is
                // told apart from it.
                "Numbered": {"type": "object", "required": ["body", "extra"], "properties": {
                    "body": {"type": "integer"}, "extra": {"type": "string"},
                }},
                "Counts": {"type": "object", "additionalProperties": {"type": "integer"}},
                "Either": {"anyOf": [
                    {"$ref": "#/components/schemas/A"},
                    {"$ref": "#/components/schemas/B"},
                ]},
                "ByKind": {"anyOf": [
                    {"$ref": "#/components/schemas/A"},
                    {"$ref": "#/components/schemas/Numbered"},
                ]},
                "ByCatchAll": {"anyOf": [
                    {"$ref": "#/components/schemas/A"},
                    {"$ref": "#/components/schemas/Counts"},
                ]},
        });
        for name in ["Either", "ByKind", "ByCatchAll"] {
            assert!(degrades_as_wild_union(schemas.clone(), name)?, "{name}");
        }
    }

    /// A closed earlier branch that keeps every part of what it reads loses nothing by reading a
    /// payload a later branch could also read, as issue #16's `EnumSchema` is; one that could lose
    /// a member, or a `null`, still degrades.
    #[test_util::test]
    fn a_closed_earlier_branch_that_reads_payloads_whole_may_come_first() {
        let strings = json!({"type": "array", "items": {"type": "string"}});
        let either = json!({"anyOf": [
            {"$ref": "#/components/schemas/Untitled"},
            {"$ref": "#/components/schemas/Legacy"},
        ]});
        let legacy = json!({"type": "object", "additionalProperties": false, "required": ["enum"],
            "properties": {"enum": strings.clone(), "enumNames": strings.clone()}});
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "EnumSchema": either.clone(),
            "Untitled": {"type": "object", "additionalProperties": false, "required": ["enum"],
                         "properties": {"enum": strings.clone()}},
            "Legacy": legacy.clone(),
        })))?;
        assert!(
            matches!(shape_of(&shapes, "EnumSchema")?, Shape::Union(union) if union.variants.len() == 2),
            "{diagnostics:?}"
        );
        for (case, untitled) in [
            // Open, so it reads past `enumNames`.
            (
                "open",
                json!({"type": "object", "required": ["enum"], "properties": {
                    "enum": strings.clone(),
                }}),
            ),
            // Closed, but an open object inside it reads past what it does not declare.
            (
                "open inside",
                json!({"type": "object", "additionalProperties": false, "properties": {
                    "enum": {"type": "array", "items": {
                        "type": "object", "properties": {"a": {"type": "string"}},
                    }},
                }}),
            ),
            // Closed, but an optional member reads `null` as absent, whether or not it admits it.
            (
                "nullable",
                json!({"type": "object", "additionalProperties": false, "properties": {
                    "enum": {"type": ["array", "null"], "items": {"type": "string"}},
                }}),
            ),
            (
                "optional",
                json!({"type": "object", "additionalProperties": false, "properties": {
                    "enum": strings.clone(),
                }}),
            ),
            // Closed, but a required `null` member writes an absent one back as `null`.
            (
                "required nullable",
                json!({"type": "object", "additionalProperties": false, "required": ["enum"],
                       "properties": {"enum": {"type": ["array", "null"],
                                               "items": {"type": "string"}}}}),
            ),
            // Closed, but a `number` rounds an integer too large for an `f64`.
            (
                "float",
                json!({"type": "object", "additionalProperties": false, "required": ["enum"],
                       "properties": {"enum": {"type": "array", "items": {"type": "number"}}}}),
            ),
        ] {
            assert!(
                degrades_as_wild_union(
                    json!({"EnumSchema": either.clone(), "Untitled": untitled, "Legacy": legacy.clone()}),
                    "EnumSchema",
                )?,
                "{case}"
            );
        }
    }

    /// A base its discriminator's mapping makes a union is a union as a branch of another, so it
    /// swallows what a later branch is meant to read.
    #[test_util::test]
    fn a_base_that_names_its_subtypes_is_a_union_as_a_branch() {
        let subtype = |own: &str| {
            json!({"allOf": [{"$ref": "#/components/schemas/Base"}, {
                "properties": {own: {"type": "string"}},
            }]})
        };
        assert!(degrades_as_wild_union(
            json!({
                "Base": {
                    "type": "object",
                    "required": ["kind"],
                    "properties": {"kind": {"type": "string"}},
                    "discriminator": {"propertyName": "kind", "mapping": {
                        "c": "#/components/schemas/C", "e": "#/components/schemas/E",
                    }},
                },
                "C": subtype("c"),
                "E": subtype("e"),
                "D": {"type": "object", "required": ["d"], "properties": {"d": {"type": "string"}}},
                "Either": {"oneOf": [
                    {"$ref": "#/components/schemas/Base"},
                    {"$ref": "#/components/schemas/D"},
                ]},
            }),
            "Either",
        )?);
    }

    /// A discriminator the branches inherit names its member as surely as a property, so a
    /// struct declaring that member beside them does not flatten them.
    #[test_util::test]
    fn an_inherited_discriminator_naming_a_member_beside_the_union_keeps_it_unflattened() {
        let branch = |own: &str| {
            json!({"allOf": [
                {"$ref": "#/components/schemas/Base"},
                {"type": "object", "required": ["x"], "properties": {
                    "x": {"type": "string"}, own: {"type": "string"},
                }},
            ]})
        };
        let (shapes, _) = shapes_of(with_schemas(json!({
            "Base": {"discriminator": {"propertyName": "kind"}},
            "Holder": {
                "type": "object",
                "properties": {"kind": {"type": "string"}, "detail": {"type": "string"}},
                "oneOf": [branch("a"), branch("b")],
            },
        })))?;
        assert!(
            !matches!(
                shape_of(&shapes, "Holder")?,
                Shape::Struct(structure) if structure.flattened.is_some()
            ),
            "{:?}",
            shape_of(&shapes, "Holder")?
        );
    }

    /// A union a mapping names beside its schema's members is reported once, by the schema,
    /// though the struct flattens it as a type of its own.
    #[test_util::test]
    fn an_inheritance_union_flattened_beside_members_is_reported_once() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Base": {
                "type": "object",
                "properties": {"detail": {"type": "string"}},
                "discriminator": {"propertyName": "kind", "mapping": {
                    "a": "#/components/schemas/A", "b": "#/components/schemas/B",
                }},
            },
            "A": {"type": "object", "required": ["kind", "a"], "properties": {
                "kind": {"type": "string"}, "a": {"type": "string"},
            }},
            "B": {"type": "object", "required": ["kind", "b"], "properties": {
                "kind": {"type": "string"}, "b": {"type": "string"},
            }},
        })))?;
        let repairs: Vec<&Diagnostic> = diagnostics
            .iter()
            .filter(|d| d.class() == BreakageClass::InheritanceDiscriminator)
            .collect();
        assert_eq!(repairs.len(), 1, "{diagnostics:?}");
        assert!(
            repairs.iter().all(|d| d.related().is_empty()),
            "{repairs:?}"
        );
        assert!(
            matches!(
                shape_of(&shapes, "Base")?,
                Shape::Struct(structure) if structure.flattened.is_some()
            ),
            "{:?}",
            shape_of(&shapes, "Base")?
        );
    }

    /// A mapping its declaring schema does not read as a union is reported once, at that schema:
    /// a base that also composes others through `allOf`, a mapping naming one variant, and one
    /// naming only the schema itself. The variants, which carry their base's discriminator in their
    /// own keys, say nothing.
    #[test_util::test]
    fn a_mapping_not_read_as_a_union_is_reported_at_its_schema() {
        let variant = |base: &str, member: &str| {
            json!({"allOf": [
                {"$ref": format!("#/components/schemas/{base}")},
                {"type": "object", "properties": {member: {"type": "string"}}},
            ]})
        };
        let mapping = |entries: &[(&str, &str)]| {
            entries
                .iter()
                .map(|(tag, target)| {
                    (
                        (*tag).to_owned(),
                        json!(format!("#/components/schemas/{target}")),
                    )
                })
                .collect::<serde_json::Map<_, _>>()
        };
        let (_, diagnostics) = shapes_of(with_schemas(json!({
            "Common": {"type": "object", "properties": {"id": {"type": "string"}}},
            "Pet": {
                "allOf": [
                    {"$ref": "#/components/schemas/Common"},
                    {"type": "object", "required": ["kind"], "properties": {"kind": {"type": "string"}}},
                ],
                "discriminator": {"propertyName": "kind", "mapping": mapping(&[("cat", "Cat"), ("dog", "Dog")])},
            },
            "Cat": variant("Pet", "lives"),
            "Dog": variant("Pet", "barks"),
            "Shape": {
                "type": "object",
                "required": ["kind"],
                "properties": {"kind": {"type": "string"}},
                "discriminator": {"propertyName": "kind", "mapping": mapping(&[("circle", "Circle")])},
            },
            "Circle": variant("Shape", "radius"),
            "Alone": {
                "type": "object",
                "required": ["kind"],
                "properties": {"kind": {"type": "string"}},
                "discriminator": {"propertyName": "kind", "mapping": mapping(&[("alone", "Alone")])},
            },
        })))?;
        let declined: Vec<(String, Action, &str)> = diagnostics
            .iter()
            .filter(|d| d.class() == BreakageClass::DiscriminatorEdgeCase)
            .map(|d| {
                let reason = [
                    "merges constraints",
                    "one distinct schema",
                    "no target it resolves",
                ]
                .into_iter()
                .find(|reason| d.detail().contains(reason))
                .unwrap_or(d.detail());
                (d.location().to_string(), d.action(), reason)
            })
            .collect();
        let expected: Vec<(String, Action, &str)> = [
            ("Shape", "one distinct schema"),
            ("Pet", "merges constraints"),
            ("Alone", "no target it resolves"),
        ]
        .into_iter()
        .map(|(name, reason)| {
            (
                format!("/components/schemas/{name}"),
                Action::Degrade,
                reason,
            )
        })
        .collect();
        let mut sorted = declined.clone();
        sorted.sort();
        let mut wanted = expected;
        wanted.sort();
        assert_eq!(sorted, wanted, "{diagnostics:?}");
    }

    /// A mapping that names one branch under two values reads both as that branch, writes back
    /// the one it read, and so leaves the tag on the variant.
    #[test_util::test]
    fn every_mapping_value_naming_a_branch_reads_as_it() {
        let (shapes, _) = shapes_of(with_schemas(json!({
            "Status": {
                "oneOf": [
                    {"$ref": "#/components/schemas/Active"},
                    {"$ref": "#/components/schemas/Closed"},
                ],
                "discriminator": {"propertyName": "status", "mapping": {
                    "ACTIVE": "#/components/schemas/Active",
                    "PENDING": "#/components/schemas/Active",
                    "CLOSED": "#/components/schemas/Closed",
                }},
            },
            // Open objects with nothing required beyond the tag, which shape cannot tell apart.
            "Active": {"type": "object", "required": ["status"], "properties": {
                "status": {"type": "string"}, "since": {"type": "string"},
            }},
            "Closed": {"type": "object", "required": ["status"], "properties": {
                "status": {"type": "string"}, "until": {"type": "string"},
            }},
        })))?;
        let Shape::Union(union) = shape_of(&shapes, "Status")? else {
            eyre::bail!("expected a union, found {:?}", shape_of(&shapes, "Status")?);
        };
        let spellings: Vec<(Option<&str>, &[String])> = union
            .variants
            .iter()
            .map(|variant| (variant.tag.as_deref(), variant.aliases.as_slice()))
            .collect();

        // `Active` writes the first value in key order and reads the other one too.
        assert_eq!(
            spellings,
            [
                (Some("ACTIVE"), ["PENDING".to_owned()].as_slice()),
                (Some("CLOSED"), [].as_slice()),
            ]
        );
        // A consumed tag would write `PENDING` back as `ACTIVE`, so the variant keeps it.
        assert_eq!(
            union.tag.as_ref().map(|tag| tag.style),
            Some(TagStyle::Carried)
        );
    }

    /// A component name the mapping sends to another branch does not also name its own branch.
    #[test_util::test]
    fn a_mapping_value_spelled_like_another_branch_is_not_that_branch() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Pet": {
                "oneOf": [
                    {"$ref": "#/components/schemas/Cat"},
                    {"$ref": "#/components/schemas/Dog"},
                ],
                // `Cat` is the tag `Cat` writes, and `Dog` one more value it reads.
                "discriminator": {"propertyName": "kind", "mapping": {
                    "Cat": "#/components/schemas/Cat",
                    "Dog": "#/components/schemas/Cat",
                }},
            },
            "Cat": {"type": "object", "required": ["kind"], "properties": {
                "kind": {"type": "string"}, "lives": {"type": "integer"},
            }},
            "Dog": {"type": "object", "required": ["kind"], "properties": {
                "kind": {"type": "string"}, "pack": {"type": "integer"},
            }},
        })))?;

        // `Dog` reads as `Cat`, which leaves the `Dog` branch no tag of its own, and a union with
        // an unnamed variant cannot be read by its tag, so it degrades rather than reading `Dog`
        // as both.
        assert!(
            matches!(shape_of(&shapes, "Pet")?, Shape::Any),
            "{:?}",
            shape_of(&shapes, "Pet")?
        );
        assert!(
            diagnostics
                .iter()
                .any(|found| found.class() == BreakageClass::DiscriminatorEdgeCase),
            "{diagnostics:?}"
        );
    }

    #[test_util::test]
    fn a_required_name_beside_a_union_is_a_member_a_branch_can_drop() {
        // A required name is a member too, even where no property declares it.
        assert!(degrades_for_members_beside(
            json!({
                "Named": {
                    "required": ["id"],
                    "anyOf": [
                        {"$ref": "#/components/schemas/A"},
                        {"type": "object", "properties": {"id": {"type": "string"}}},
                    ],
                },
                "A": {
                    "type": "object",
                    "required": ["a"],
                    "properties": {"a": {"type": "string"}},
                },
            }),
            "Named",
            "`id`",
        )?);
    }

    #[test_util::test]
    fn typed_extra_members_beside_a_union_need_a_branch_that_captures_them() {
        // Extra members the schema types beside the union are dropped by a struct that has no
        // capture for them.
        assert!(degrades_for_members_beside(
            json!({
                "Tagged": {
                    "additionalProperties": {"type": "string"},
                    "anyOf": [
                        {"$ref": "#/components/schemas/A"},
                        {"type": "object", "required": ["b"], "properties": {"b": {"type": "string"}}},
                    ],
                },
                "A": {
                    "type": "object",
                    "required": ["a"],
                    "properties": {"a": {"type": "string"}},
                },
            }),
            "Tagged",
            "the members its `additionalProperties` describes",
        )?);

        // An extra member can also land in a field the branch names and the schema does not.
        assert!(degrades_for_members_beside(
            json!({
                "Spread": {
                    "additionalProperties": {"type": "object", "properties": {
                        "x": {"type": "string"},
                    }},
                    "anyOf": [
                        {
                            "type": "object",
                            "properties": {"payload": {
                                "type": "object", "properties": {"y": {"type": "string"}},
                            }},
                            "additionalProperties": {},
                        },
                        {"type": "null"},
                    ],
                },
            }),
            "Spread",
            "the members its `additionalProperties` describes",
        )?);

        // A pattern covers a name `properties` lists too, so its members may land in that field.
        assert!(degrades_for_members_beside(
            json!({
                "Patterned": {
                    "properties": {"payload": {}},
                    "patternProperties": {"^payload$": {"type": "object", "properties": {
                        "x": {"type": "string"},
                    }}},
                    "anyOf": [
                        {
                            "type": "object",
                            "properties": {"payload": {
                                "type": "object", "properties": {"y": {"type": "string"}},
                            }},
                            "additionalProperties": {},
                        },
                        {"type": "null"},
                    ],
                },
            }),
            "Patterned",
            "the members its `patternProperties` describes",
        )?);
    }

    #[test_util::test]
    fn a_member_with_nested_members_survives_only_a_destination_that_keeps_them() {
        // A branch that redeclares an object member reads past the nested members only the schema
        // beside the union declares.
        assert!(degrades_for_members_beside(
            json!({
                "Nested": {
                    "properties": {"payload": {"type": "object", "properties": {
                        "id": {"type": "string"}, "note": {"type": "string"},
                    }}},
                    "anyOf": [{"$ref": "#/components/schemas/A"}, {"type": "string"}],
                },
                "A": {"type": "object", "properties": {"payload": {
                    "type": "object", "properties": {"id": {"type": "string"}},
                }}},
            }),
            "Nested",
            "`payload`",
        )?);

        // A member with nested members of its own survives neither a typed capture that may read
        // past them nor a subtyped base that only looks like a map.
        let payload = json!({"type": "object", "required": ["x"], "properties": {
            "x": {"type": "string"},
        }});
        for branch in [
            json!({"type": "object", "additionalProperties": {
                "type": "object", "properties": {"y": {"type": "string"}},
            }}),
            json!({"type": "object", "properties": {"payload": {
                "type": "object", "properties": {"y": {"type": "string"}},
            }}}),
            json!({"$ref": "#/components/schemas/Base"}),
            json!({"$ref": "#/components/schemas/Untyped"}),
        ] {
            assert!(
                degrades_for_members_beside(
                    json!({
                        "Holder": {
                            "properties": {"payload": payload.clone()},
                            "anyOf": [{"type": "string"}, branch.clone()],
                        },
                        "Base": {
                            "type": "object",
                            "discriminator": {"propertyName": "kind", "mapping": {
                                "c": "#/components/schemas/C", "d": "#/components/schemas/D",
                            }},
                        },
                        // A base becomes the union of its subtypes whether or not it says
                        // `type: object`.
                        "Untyped": {
                            "discriminator": {"propertyName": "kind", "mapping": {
                                "c": "#/components/schemas/C", "d": "#/components/schemas/D",
                            }},
                        },
                        "C": {"allOf": [{"$ref": "#/components/schemas/Base"}, {
                            "properties": {"c": {"type": "string"}},
                        }]},
                        "D": {"allOf": [{"$ref": "#/components/schemas/Base"}, {
                            "properties": {"d": {"type": "string"}},
                        }]},
                    }),
                    "Holder",
                    "`payload`",
                )?,
                "{branch}"
            );
        }

        // A member that may be an object or a string still declares the members an object has.
        assert!(degrades_for_members_beside(
            json!({
                "Either": {
                    "properties": {"payload": {"type": ["object", "string"], "properties": {
                        "x": {"type": "string"},
                    }}},
                    "anyOf": [
                        {"type": "object", "properties": {"payload": {
                            "type": "object", "properties": {"y": {"type": "string"}},
                        }}},
                        {"type": "integer"},
                    ],
                },
            }),
            "Either",
            "`payload`",
        )?);
    }

    #[test_util::test]
    fn members_beside_a_union_that_every_branch_declares_keep_the_union() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            // Each branch redeclares the member, which is how a union with a shared field is
            // usually written.
            "Shared": {
                "type": "object",
                "required": ["id"],
                "properties": {"id": {"type": "string"}},
                "oneOf": [
                    {"$ref": "#/components/schemas/A"},
                    {"$ref": "#/components/schemas/B"},
                ],
            },
            "A": {"type": "object", "required": ["id", "a"], "properties": {
                "id": {"type": "string"}, "a": {"type": "integer"},
            }},
            "B": {"type": "object", "required": ["id", "b"], "properties": {
                "id": {"type": "string"}, "b": {"type": "boolean"},
            }},
            // A string carries no members, so it drops none.
            "Labelled": {
                "properties": {"note": {"type": "string"}},
                "anyOf": [{"enum": ["a"]}, {"enum": ["b"]}],
            },
            // The tag is read by the enum and written back by it.
            "Tagged": {
                "type": "object",
                "required": ["kind"],
                "properties": {"kind": {"type": "string"}},
                "discriminator": {"propertyName": "kind"},
                "oneOf": [
                    {"$ref": "#/components/schemas/C"},
                    {"$ref": "#/components/schemas/D"},
                ],
            },
            "C": {"type": "object", "properties": {"c": {"type": "string"}}},
            "D": {"type": "object", "properties": {"d": {"type": "string"}}},
            // A map keeps every member, declared or not.
            "Open": {
                "properties": {"note": {"type": "string"}},
                "anyOf": [{"type": "object"}, {"type": "null"}],
            },
            // A member redeclared in the same shape is kept, though it is written out again.
            "Mapped": {
                "type": "object",
                "properties": {"metadata": {"type": "object", "additionalProperties": {
                    "type": "string",
                }}},
                "anyOf": [
                    {"type": "object", "required": ["e"], "properties": {
                        "e": {"type": "string"},
                        "metadata": {"type": "object", "additionalProperties": {"type": "string"}},
                    }},
                    {"type": "null"},
                ],
            },
            // A base that maps one subtype is not a union, so it stays the map it reads as.
            "Single": {
                "properties": {"note": {"type": "string"}},
                "anyOf": [{"$ref": "#/components/schemas/Lone"}, {"type": "null"}],
            },
            "Lone": {
                "type": "object",
                "discriminator": {"propertyName": "kind", "mapping": {
                    "c": "#/components/schemas/C",
                }},
            },
            // A member declared as arbitrary JSON keeps whatever it holds.
            "Loose": {
                "properties": {"payload": {"type": "object", "properties": {
                    "x": {"type": "string"},
                }}},
                "anyOf": [
                    {"type": "object", "properties": {"payload": {}}},
                    {"type": "null"},
                ],
            },
        })))?;
        assert!(matches!(shape_of(&shapes, "Shared")?, Shape::Union(_)));
        assert!(matches!(
            shape_of(&shapes, "Labelled")?,
            Shape::StringEnum(_)
        ));
        assert!(matches!(shape_of(&shapes, "Tagged")?, Shape::Union(_)));
        assert!(matches!(shape_of(&shapes, "Open")?, Shape::Optional(_)));
        assert!(matches!(shape_of(&shapes, "Loose")?, Shape::Optional(_)));
        assert!(matches!(shape_of(&shapes, "Mapped")?, Shape::Optional(_)));
        assert!(matches!(shape_of(&shapes, "Single")?, Shape::Optional(_)));
        assert!(
            !diagnostics
                .iter()
                .any(|d| d.detail().contains("beside its `oneOf`/`anyOf`")),
            "{diagnostics:#?}"
        );
    }

    /// The variants of a keyed union as `(name, has payload)`, and whether it is open.
    fn keyed_of(shapes: &Shapes, name: &str) -> eyre::Result<(Vec<(String, bool)>, bool)> {
        let Shape::Keyed(keyed) = shape_of(shapes, name)? else {
            eyre::bail!(
                "{name} should be a keyed union, is {:?}",
                shape_of(shapes, name)?
            );
        };
        let variants = keyed
            .variants
            .iter()
            .map(|variant| (variant.name.clone(), variant.payload.is_some()))
            .collect();
        Ok((variants, keyed.open))
    }

    /// serde's externally tagged enum, as `schemars` exports it, read by its strings and keys.
    #[test_util::test]
    fn strings_and_single_member_objects_are_one_keyed_union() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "ReviewDecision": {"oneOf": [
                {"type": "string", "enum": ["approved"]},
                {"type": "object", "additionalProperties": false, "required": ["denied"],
                 "properties": {"denied": {"type": "object", "properties": {
                     "rejection": {"type": "string"},
                 }}}},
                {"type": "string", "enum": ["approved_for_session", "abort"]},
            ]},
            // A last branch that takes any other string or object is the open arm.
            "CodexErrorInfo": {"anyOf": [
                {"type": "string", "enum": ["overloaded"]},
                {"type": "object", "required": ["http"],
                 "properties": {"http": {"type": "integer"}}},
                {"type": ["string", "object"]},
            ]},
            // A nullable union is an `Option` of the keyed one.
            "Maybe": {"anyOf": [
                {"type": "object", "required": ["a"], "properties": {"a": {"type": "string"}}},
                {"type": "object", "required": ["b"], "properties": {"b": {"type": "null"}}},
                {"type": "null"},
            ]},
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:#?}");

        let (variants, open) = keyed_of(&shapes, "ReviewDecision")?;
        assert_eq!(
            variants,
            [
                ("approved".to_owned(), false),
                ("denied".to_owned(), true),
                ("approved_for_session".to_owned(), false),
                ("abort".to_owned(), false),
            ]
        );
        assert!(!open);

        let (variants, open) = keyed_of(&shapes, "CodexErrorInfo")?;
        assert_eq!(variants.len(), 2);
        assert!(open);

        assert!(matches!(shape_of(&shapes, "Maybe")?, Shape::Optional(_)));
    }

    /// A union is read by its keys only where nothing about a branch would be lost by it.
    #[test_util::test]
    fn a_union_is_not_keyed_where_a_key_does_not_say_everything() {
        let member = |name: &str| json!({"type": "object", "required": [name], "properties": {name: {"type": "string"}}});
        let refused = [
            // A branch with a second member, even an optional one.
            json!({"oneOf": [
                {"type": "string", "enum": ["a"]},
                {"type": "object", "required": ["b"],
                 "properties": {"b": {"type": "string"}, "c": {"type": "string"}}},
            ]}),
            // Two branches under one key.
            json!({"oneOf": [member("b"), member("b"), {"type": "string", "enum": ["a"]}]}),
            // A string that is also a key.
            json!({"oneOf": [{"type": "string", "enum": ["b"]}, member("b")]}),
            // A key that is present but not required.
            json!({"oneOf": [
                {"type": "string", "enum": ["a"]},
                {"type": "object", "properties": {"b": {"const": "x"}}},
            ]}),
            // A catch-all that is not last.
            json!({"oneOf": [{"type": ["string", "object"]}, member("b")]}),
            // A last branch that accepts more than strings and objects.
            json!({"oneOf": [member("b"), {}]}),
            // Members declared beside the union.
            json!({"properties": {"c": {"type": "string"}}, "oneOf": [member("a"), member("b")]}),
            // A branch with something to report.
            json!({"oneOf": [member("a"), {"type": "string", "enum": ["b"], "maxLength": 3}]}),
            // A branch that also admits `null`.
            json!({"oneOf": [
                member("a"),
                {"type": ["object", "null"], "required": ["b"], "properties": {"b": {"type": "string"}}},
            ]}),
            // A member marked for one direction.
            json!({"oneOf": [
                member("a"),
                {"type": "object", "required": ["b"],
                 "properties": {"b": {"type": "string", "readOnly": true}}},
            ]}),
            // A catch-all for strings alone.
            json!({"oneOf": [member("a"), {"type": "string"}]}),
        ];
        for schema in refused {
            let (shapes, _) = shapes_of(with_schemas(json!({ "Either": schema.clone() })))?;
            assert!(
                !matches!(shape_of(&shapes, "Either")?, Shape::Keyed(_)),
                "{schema} should not be keyed"
            );
        }
    }

    /// serde's externally tagged enum, as `schemars` exports it.
    #[test_util::test]
    fn a_string_branch_beside_others_does_not_swallow_a_later_string() {
        // The first branch becomes an open enum that reads `"abort"` as its own unlisted value, so
        // the third branch would never be reached.
        // `Denied` has a member beside its key, so the union is not read by that key.
        assert!(degrades_as_wild_union(
            json!({
                "Denied": {
                    "type": "object", "required": ["denied"],
                    "properties": {"denied": {"type": "string"}, "note": {"type": "string"}},
                },
                "ReviewDecision": {"oneOf": [
                    {"type": "string", "enum": ["approved"]},
                    {"$ref": "#/components/schemas/Denied"},
                    {"type": "string", "enum": ["abort"]},
                ]},
            }),
            "ReviewDecision",
        )?);
    }

    #[test_util::test]
    fn a_constant_does_not_tell_two_objects_apart() {
        // `Plain` lacks `type`, so nothing reads it as a tag, and the open enum generated for
        // `LocalImage`'s `type` reads `localAudio` too.
        assert!(degrades_as_wild_union(
            json!({
                "LocalImage": {
                    "type": "object", "required": ["path", "type"],
                    "properties": {
                        "path": {"type": "string"},
                        "type": {"type": "string", "enum": ["localImage"]},
                    },
                },
                "LocalAudio": {
                    "type": "object", "required": ["path", "type"],
                    "properties": {
                        "path": {"type": "string"},
                        "type": {"type": "string", "enum": ["localAudio"]},
                    },
                },
                "Plain": {
                    "type": "object", "required": ["x"],
                    "properties": {"x": {"type": "string"}},
                },
                "Input": {"oneOf": [
                    {"$ref": "#/components/schemas/LocalImage"},
                    {"$ref": "#/components/schemas/LocalAudio"},
                    {"$ref": "#/components/schemas/Plain"},
                ]},
            }),
            "Input",
        )?);
    }

    #[test_util::test]
    fn a_nested_union_swallows_the_branches_after_it_but_not_the_ones_before() {
        let object = |name: &str| {
            json!({
                "type": "object", "required": [name],
                "properties": {name: {"type": "string"}},
            })
        };
        let inner = |first: &str, second: &str| {
            json!({"oneOf": [
                {"$ref": format!("#/components/schemas/{first}")},
                {"$ref": format!("#/components/schemas/{second}")},
            ]})
        };
        // A `type` beside its branches keeps `Inner` the type generated for it, so it is not read
        // as its branches.
        let mut typed = inner("B", "C");
        typed["type"] = json!("object");

        // `Inner`'s own fallback reads `{"d": …}`, so `D` after it is never reached.
        assert!(degrades_as_wild_union(
            json!({
                "B": object("b"), "C": object("c"), "D": object("d"),
                "Inner": typed,
                "Outer": inner("Inner", "D"),
            }),
            "Outer",
        )?);

        // Last, the same fallback only runs once `D` has turned the payload down.
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "B": object("b"), "C": object("c"), "D": object("d"),
            "Inner": typed,
            "Outer": inner("D", "Inner"),
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let Shape::Union(outer) = shape_of(&shapes, "Outer")? else {
            panic!("expected a union");
        };
        assert_eq!(outer.variants.len(), 2);
    }

    /// The closed objects a nested union is read as the branches of, each telling itself apart by
    /// a member only it requires.
    fn closed(name: &str) -> Value {
        json!({
            "type": "object", "additionalProperties": false, "required": [name],
            "properties": {name: {"type": "string"}, "note": {"type": "string"}},
        })
    }

    /// The keys of a union's variants, in the order they are tried.
    fn variant_keys(shape: &Shape) -> Vec<ShapeKey> {
        match shape {
            Shape::Union(union) => union
                .variants
                .iter()
                .map(|variant| variant.shape.clone())
                .collect(),
            _ => Vec::new(),
        }
    }

    #[test_util::test]
    fn a_nested_union_before_another_branch_is_read_as_its_branches() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "A": closed("a"), "B": closed("b"), "C": closed("c"),
            // `Inner` is referenced on its own as well, and written inline in `Written`.
            "Inner": {"anyOf": [reference("A"), reference("B")]},
            "Holder": {"type": "object", "properties": {"inner": reference("Inner")}},
            "Outer": {"anyOf": [reference("Inner"), reference("C")]},
            "Written": {"anyOf": [{"anyOf": [reference("A"), reference("B")]}, reference("C")]},
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        // Each union tries `A`, `B` and then `C`, which reads a `C` payload as a `C`.
        let leaves = ["A", "B", "C"]
            .map(|name| component_key(&shapes, name))
            .into_iter()
            .collect::<eyre::Result<Vec<_>>>()?;
        for name in ["Outer", "Written"] {
            let shape = shape_of(&shapes, name)?;
            assert!(
                matches!(shape, Shape::Union(Union { tag: None, .. })),
                "{shape:?}"
            );
            assert_eq!(variant_keys(shape), leaves, "{name}");
        }

        // `Inner` on its own is the union of its own two branches.
        assert_eq!(variant_keys(shape_of(&shapes, "Inner")?), leaves[..2]);
    }

    #[test_util::test]
    fn a_nested_union_read_as_its_branches_still_has_to_tell_them_apart() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        // `Open` declares no member `C` requires and keeps the ones it does not declare, so it
        // reads a `C` payload whether or not `Inner` is read as its branches.
        let open = json!({"type": "object", "properties": {"note": {"type": "string"}}});
        assert!(degrades_as_wild_union(
            json!({
                "Open": open, "B": closed("b"), "C": closed("c"),
                "Inner": {"anyOf": [reference("Open"), reference("B")]},
                "Outer": {"anyOf": [reference("Inner"), reference("C")]},
            }),
            "Outer",
        )?);
    }

    #[test_util::test]
    fn a_nested_union_is_not_read_as_its_branches_where_that_reads_a_payload_wrongly() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});

        // An integer both of `Number`'s branches admit is no `Number`, so it is the constant's,
        // which `Number`'s first branch would take as a float.
        assert!(degrades_as_wild_union(
            json!({
                "Number": {"oneOf": [{"type": "number"}, {"type": "integer"}]},
                "Outer": {"anyOf": [reference("Number"), {"const": 9_007_199_254_740_993_u64}]},
            }),
            "Outer",
        )?);

        // `V` reads as an optional union once its nested `null` is a branch of its own, so `A`'s
        // required `x` reads a missing member as `None` and `A` would take `B`'s payloads.
        assert!(degrades_as_wild_union(
            json!({
                "V": {"anyOf": [
                    {"anyOf": [{"type": "integer"}, {"type": "boolean"}, {"type": "null"}]},
                    {"type": "string"},
                ]},
                "A": {
                    "type": "object", "required": ["x"],
                    "properties": {"x": reference("V"), "note": {"type": "string"}},
                },
                "B": {
                    "type": "object", "additionalProperties": false, "required": ["y"],
                    "properties": {"y": {"type": "string"}},
                },
                "Root": {"anyOf": [
                    {"anyOf": [reference("A"), reference("B")]},
                    {"type": "boolean"},
                ]},
            }),
            "Root",
        )?);
    }

    /// A union whose tagged branches a `null` makes optional settles its tag like one without it:
    /// consumed off variants used nowhere else, carried where a variant is used elsewhere, and
    /// read as written where the document declares the discriminator.
    #[test_util::test]
    fn a_tagged_union_a_null_makes_optional_settles_its_tag() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let tagged = |tag: &str| {
            json!({
                "type": "object", "additionalProperties": false, "required": ["kind", "value"],
                "properties": {"kind": {"const": tag}, "value": {"type": "string"}},
            })
        };
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "A": tagged("a"), "B": tagged("b"), "C": tagged("c"), "D": tagged("d"),
            "E": tagged("e"), "F": tagged("f"), "G": tagged("g"), "H": tagged("h"),
            "I": tagged("i"), "J": tagged("j"), "K": tagged("k"), "L": tagged("l"),
            "Consumed": {"anyOf": [reference("A"), reference("B"), {"type": "null"}]},
            // `C` is also a member of `Holder`, where `kind` is on the wire.
            "Carried": {"anyOf": [reference("C"), reference("D"), {"type": "null"}]},
            "Holder": {"type": "object", "properties": {"c": reference("C")}},
            "Declared": {
                "oneOf": [reference("E"), reference("F"), {"type": "null"}],
                "discriminator": {"propertyName": "kind"},
            },
            // A `null` the outer union reads out of a nested one makes it optional too.
            "Spread": {"anyOf": [{"anyOf": [reference("G"), {"type": "null"}]}, reference("H")]},
            // A `type` that lists `null` beside the branches says it once more.
            "Typed": {
                "type": ["object", "null"],
                "anyOf": [reference("I"), reference("J"), {"type": "null"}],
            },
            "TypedSpread": {
                "type": ["object", "null"],
                "anyOf": [{"anyOf": [reference("K"), {"type": "null"}]}, reference("L")],
            },
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        // The style of the tagged union, nullable or not.
        let style = |name: &str| -> eyre::Result<Option<TagStyle>> {
            Ok(match payload_of(&shapes, name)? {
                Shape::Union(Union { tag: Some(tag), .. }) => Some(tag.style),
                _ => None,
            })
        };
        let keeps_kind = |name: &str| -> eyre::Result<bool> {
            let Shape::Struct(structure) = shape_of(&shapes, name)? else {
                return Err(eyre::eyre!("{name} is not a struct"));
            };
            Ok(structure.fields.iter().any(|field| field.wire == "kind"))
        };
        for name in ["Consumed", "Declared", "Spread", "Typed", "TypedSpread"] {
            assert_eq!(style(name)?, Some(TagStyle::Consumed), "{name}");
        }
        assert_eq!(style("Carried")?, Some(TagStyle::Carried));
        // A consumed tag comes off the variants, and a carried one stays on them.
        for (name, kept) in [
            ("A", false),
            ("E", false),
            ("G", false),
            ("I", false),
            ("K", false),
            ("C", true),
            ("D", true),
        ] {
            assert_eq!(keeps_kind(name)?, kept, "{name}");
        }
    }

    /// Closed objects that each require `type` from a list of their own, as MCP's elicitation
    /// schemas write them, where several list `string`.
    fn elicitation(title: &Value) -> Value {
        let kind = |values: &[&str]| json!({"type": "string", "enum": values});
        let closed = |kind: Value, required: &[&str], properties: Value| {
            let mut properties = properties;
            properties["type"] = kind;
            json!({
                "type": "object", "additionalProperties": false,
                "required": required, "properties": properties,
            })
        };
        let strings = json!({"type": "array", "items": {"type": "string"}});
        let branches = ["Choice", "Legacy", "Text", "Number", "Flag"]
            .map(|name| json!({"$ref": format!("#/components/schemas/{name}")}));
        json!({
            "Choice": closed(kind(&["string"]), &["type", "options"], json!({
                "options": strings, "title": {"type": ["string", "null"]},
            })),
            "Legacy": closed(kind(&["string"]), &["type", "options"], json!({
                "options": strings, "names": strings, "title": title,
            })),
            "Text": closed(kind(&["string"]), &["type"], json!({"format": {"type": "string"}})),
            "Number": closed(kind(&["number", "integer"]), &["type"], json!({
                "minimum": {"type": "number"},
            })),
            "Flag": closed(kind(&["boolean"]), &["type"], json!({"default": {"type": "boolean"}})),
            "Field": {"anyOf": branches},
        })
    }

    /// The branches are tried by the values they list of `type`, in order, and each carries its
    /// own `type`: no `string` branch is handed a `number`, which its open enum would read.
    #[test_util::test]
    fn branches_a_required_member_partitions_are_tried_by_its_value() {
        let (shapes, diagnostics) = shapes_of(with_schemas(elicitation(
            &json!({"type": ["string", "null"]}),
        )))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let Shape::Union(union) = shape_of(&shapes, "Field")? else {
            panic!("expected a union: {:?}", shape_of(&shapes, "Field")?);
        };
        let tag = union
            .tag
            .as_ref()
            .ok_or_eyre("the union should carry a tag")?;
        assert_eq!(
            (tag.property.as_str(), tag.style, tag.shared),
            ("type", TagStyle::Carried, true)
        );
        let leaves = ["Choice", "Legacy", "Text", "Number", "Flag"]
            .map(|name| component_key(&shapes, name))
            .into_iter()
            .collect::<eyre::Result<Vec<_>>>()?;
        assert_eq!(variant_keys(shape_of(&shapes, "Field")?), leaves);
        let spellings: Vec<(Option<&str>, Vec<&str>)> = union
            .variants
            .iter()
            .map(|variant| {
                (
                    variant.tag.as_deref(),
                    variant.aliases.iter().map(String::as_str).collect(),
                )
            })
            .collect();
        assert_eq!(
            spellings,
            [
                (Some("string"), vec![]),
                (Some("string"), vec![]),
                (Some("string"), vec![]),
                (Some("number"), vec!["integer"]),
                (Some("boolean"), vec![]),
            ]
        );
        // A declared discriminator says which branch each value is, so it is read instead.
        let mut schemas = elicitation(&json!({"type": ["string", "null"]}));
        schemas["Field"]["discriminator"] = json!({"propertyName": "type"});
        let (shapes, _) = shapes_of(with_schemas(schemas))?;
        let field = shape_of(&shapes, "Field")?;
        assert!(
            !matches!(field, Shape::Union(Union { tag: Some(tag), .. }) if tag.shared),
            "{field:?}"
        );
    }

    /// A branch lists the values its schema admits, so a `const` beside an `enum` narrows it.
    #[test_util::test]
    fn a_branch_lists_only_the_values_its_schema_admits() {
        let closed = |kind: Value| {
            json!({
                "type": "object", "additionalProperties": false, "required": ["type"],
                "properties": {"type": kind},
            })
        };
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "A": closed(json!({"type": "string", "enum": ["a", "b"], "const": "a"})),
            "B": closed(json!({"type": "string", "enum": ["b", "c"]})),
            "C": closed(json!({"type": "string", "enum": ["c"]})),
            "Field": {"anyOf": abc()},
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let Shape::Union(union) = shape_of(&shapes, "Field")? else {
            panic!("expected a union: {:?}", shape_of(&shapes, "Field")?);
        };
        // `{"type": "b"}` is only `B`'s, so `A` does not list it.
        let spellings: Vec<Vec<&str>> = union
            .variants
            .iter()
            .map(|variant| {
                variant
                    .tag
                    .iter()
                    .chain(&variant.aliases)
                    .map(String::as_str)
                    .collect()
            })
            .collect();
        assert_eq!(spellings, [vec!["a"], vec!["b", "c"], vec!["c"]]);

        // With nothing shared, there is nothing to partition, and the union degrades as before.
        assert!(degrades_as_wild_union(
            json!({
                "A": closed(json!({"type": "string", "enum": ["a", "b"], "const": "a"})),
                "B": closed(json!({"type": "string", "enum": ["b", "c"]})),
                "Field": {"anyOf": abc()[..2]},
            }),
            "Field",
        )?);
    }

    #[test_util::test]
    fn branches_sharing_a_value_still_have_to_tell_themselves_apart() {
        // `Choice` reads a `Legacy` payload without `names`, and its `title` is a different
        // schema, so it may not read that payload as `Legacy` would.
        assert!(degrades_as_wild_union(
            elicitation(&json!({"type": "string"})),
            "Field",
        )?);

        // An open branch reads every member a later one sharing its value adds.
        let mut schemas = elicitation(&json!({"type": ["string", "null"]}));
        schemas["Choice"]["additionalProperties"] = json!(true);
        schemas["Choice"]["required"] = json!(["type"]);
        assert!(degrades_as_wild_union(schemas, "Field")?);
        let (object, listing) = (tagged_object, listing);
        let branches = abc();

        // `B` admits members it does not declare, so `{"type": "s", "x": "b"}` is `B`'s, and `A`'s
        // open `x` would read it.
        assert!(degrades_as_wild_union(
            json!({
                "A": object(listing(&["s"]), true, json!({"x": listing(&["a"])}), &["type", "x"]),
                "B": object(listing(&["s"]), false, json!({}), &["type"]),
                "C": object(listing(&["c"]), true, json!({}), &["type"]),
                "Field": {"anyOf": branches.clone()},
            }),
            "Field",
        )?);

        // `A`'s two constants admit no value at all, so it lists none, and `{"type": "b"}` is `B`'s.
        assert!(degrades_as_wild_union(
            json!({
                "A": object(json!({"allOf": [{"const": "b"}, {"const": "a"}]}), true, json!({}), &["type"]),
                "B": object(listing(&["b", "c"]), true, json!({}), &["type"]),
                "Field": {"anyOf": [branches[0].clone(), branches[1].clone()]},
            }),
            "Field",
        )?);
        // A union beside `A`'s list narrows it to `a`, but a member that combines schemas is not
        // read for its values, so `{"type": "b"}`, which is `B`'s alone, is not handed to `A`.
        assert!(degrades_as_wild_union(
            json!({
                "A": object(
                    json!({"enum": ["a", "b"], "anyOf": [{"const": "a"}, {"type": "integer"}]}),
                    true,
                    json!({}),
                    &["type"],
                ),
                "B": object(listing(&["b", "c"]), true, json!({}), &["type"]),
                "C": object(listing(&["c"]), true, json!({}), &["type"]),
                "Field": {"anyOf": branches.clone()},
            }),
            "Field",
        )?);

        // `A`'s `x` lists a string beside an integer `type`, which is generated as a string enum,
        // so it reads `B`'s `x` and refuses nothing.
        assert!(degrades_as_wild_union(
            json!({
                "A": object(
                    listing(&["a", "b"]),
                    true,
                    json!({"x": {"type": "integer", "enum": ["oops"]}}),
                    &["type"],
                ),
                "B": object(listing(&["b", "c"]), true, json!({"x": {"type": "string"}}), &["type", "x"]),
                "C": object(listing(&["c"]), true, json!({"x": {"type": "string"}}), &["type", "x"]),
                "Field": {"anyOf": branches.clone()},
            }),
            "Field",
        )?);
    }

    /// An object whose `type` is `kind`, closed or not, beside `members`.
    fn tagged_object(kind: Value, closed: bool, members: Value, required: &[&str]) -> Value {
        let mut properties = members;
        properties["type"] = kind;
        json!({
            "type": "object", "additionalProperties": !closed,
            "required": required, "properties": properties,
        })
    }

    /// A string listing `values`.
    fn listing(values: &[&str]) -> Value {
        json!({"type": "string", "enum": values})
    }

    /// References to `A`, `B` and `C`.
    fn abc() -> [Value; 3] {
        ["A", "B", "C"].map(|name| json!({"$ref": format!("#/components/schemas/{name}")}))
    }

    /// A partition reads what is written, however far it is from the branch: every schema a
    /// member's references pass through, and every schema a branch's `allOf` lists.
    #[test_util::test]
    fn a_partition_reads_what_is_written_however_far_away() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let closed = |kind: Value| tagged_object(kind, true, json!({}), &["type"]);
        let shared = |schemas: &mut Value| {
            schemas["B"] = closed(listing(&["b", "c"]));
            schemas["C"] = closed(listing(&["c"]));
            schemas["Field"] = json!({"anyOf": abc()});
        };

        // `A`'s tag is five references away from the empty list that admits nothing, which is
        // as far as the walk goes.
        let mut schemas = json!({
            "R1": reference("R2"), "R2": reference("R3"), "R3": reference("R4"),
            "R4": reference("Tag"),
            "Tag": {"type": "string", "enum": [], "const": "b"},
            "A": closed(reference("R1")),
        });
        shared(&mut schemas);
        assert!(degrades_as_wild_union(schemas, "Field")?);

        // `A` is `false` beside a closed object, with more `true`s between them than a merge
        // follows.
        let mut all = vec![json!(false)];
        all.extend(std::iter::repeat_n(json!(true), 510));
        all.push(closed(listing(&["a", "b"])));
        let mut schemas = json!({"A": {"allOf": all}});
        shared(&mut schemas);
        assert!(degrades_as_wild_union(schemas, "Field")?);
    }

    /// Two branches that share a tag value are told apart by the `null` that a member admits in one of
    /// them, since the other would read it as an absent member.
    #[test_util::test]
    fn a_partition_tells_a_nullable_member_from_one_that_is_not() {
        let string = json!({"type": "string"});
        let schemas = |later: &Value| {
            let of = |values: &[&str], note: &Value| {
                tagged_object(listing(values), true, json!({"note": note}), &["type"])
            };
            json!({
                "A": of(&["a", "b"], &string),
                "B": of(&["b", "c"], later),
                "C": of(&["c"], later),
                "Field": {"anyOf": abc()},
            })
        };
        assert!(!degrades_as_wild_union(schemas(&string), "Field")?);
        assert!(degrades_as_wild_union(schemas(&or_null(&string)), "Field")?);
    }

    #[test_util::test]
    fn a_partition_reads_the_whole_schema_of_each_branch() {
        let (object, branches) = (tagged_object, abc());
        // Each schema below makes a payload of `B` naming `b` `B`'s alone, by something only the
        // whole schema says, so `A`, tried first, may not be handed it.
        let string = json!({"type": "string"});
        let mut patterned = object(listing(&["b", "c"]), true, json!({}), &["type"]);
        patterned["patternProperties"] = json!({"^x$": {}});
        let mut refusing = object(listing(&["a", "b"]), true, json!({}), &["type"]);
        refusing["not"] = json!({"properties": {"type": {"const": "b"}}, "required": ["type"]});
        let mut long = object(listing(&["a", "b"]), true, json!({}), &["type"]);
        long["properties"]["type"]["allOf"] = json!(
            std::iter::once(json!({"const": "a"}))
                .chain(std::iter::repeat_n(json!({"type": "string"}), 511))
                .collect::<Vec<_>>()
        );
        let cases = [
            // A closed `B` still admits the names its patterns match, `x` among them.
            (
                object(listing(&["a", "b"]), true, json!({"x": string}), &["type"]),
                patterned,
            ),
            // `B`'s required `x` names no `type`, so it admits `null`, which `A`'s optional `x`
            // reads as absent, however the two objects' required members differ.
            (
                object(
                    listing(&["s"]),
                    true,
                    json!({"x": {
                        "type": "object", "additionalProperties": false,
                        "required": ["a"], "properties": {"a": {"type": "string"}},
                    }}),
                    &["type"],
                ),
                object(
                    listing(&["s"]),
                    true,
                    json!({"x": {
                        "additionalProperties": false,
                        "required": ["b"], "properties": {"b": {"type": "string"}},
                    }}),
                    &["type", "x"],
                ),
            ),
            // `A`'s empty list admits nothing beside its `const`.
            (
                object(
                    json!({"type": "string", "enum": [], "const": "b"}),
                    true,
                    json!({}),
                    &["type"],
                ),
                object(listing(&["b", "c"]), true, json!({}), &["type"]),
            ),
            // `A` refuses `b` beside its members.
            (
                refusing,
                object(listing(&["b", "c"]), true, json!({}), &["type"]),
            ),
            // `A`'s first part is closed and forbids the `x` its second declares.
            (
                json!({"allOf": [
                    object(listing(&["a", "b"]), true, json!({}), &["type"]),
                    {"properties": {"x": string}},
                ]}),
                object(listing(&["b", "c"]), true, json!({"x": string}), &["type"]),
            ),
            // `A`'s tag is more schemas than a merge follows, its first `const` among them.
            (
                long,
                object(listing(&["b", "c"]), true, json!({}), &["type"]),
            ),
        ];
        for (case, (a, b)) in cases.into_iter().enumerate() {
            assert!(
                degrades_as_wild_union(
                    json!({
                        "A": a,
                        "B": b,
                        "C": object(listing(&["c"]), true, json!({}), &["type"]),
                        "Field": {"anyOf": branches.clone()},
                    }),
                    "Field",
                )?,
                "case {case}"
            );
        }

        // `A`'s `type` admits integers alone, so it admits none of the strings it lists.
        assert!(degrades_as_wild_union(
            json!({
                "A": object(json!({"type": "integer", "enum": ["a", "b"]}), true, json!({}), &["type"]),
                "B": object(listing(&["b", "c"]), true, json!({}), &["type"]),
                "C": object(listing(&["c"]), true, json!({}), &["type"]),
                "Field": {"anyOf": branches},
            }),
            "Field",
        )?);
    }

    /// A partition is not proved by a branch whose key leaves out something it references.
    #[test_util::test]
    fn a_partition_reads_what_a_branch_references() {
        let object = tagged_object;
        // `A` references a schema whose `allOf` is more schemas than a merge follows, the
        // `false` that refuses everything last among them, so its key is `A` alone however much
        // the merge left out.
        let mut truncating = object(listing(&["a", "b"]), true, json!({}), &["type"]);
        truncating["$ref"] = json!("#/components/schemas/R");
        let refusing_all = std::iter::once(json!(false))
            .chain(std::iter::repeat_n(json!(true), 600))
            .collect::<Vec<_>>();
        // `A`'s tag is `AB` and `OnlyA` both, which resolution reads as `AB` alone.
        let both = object(
            json!({
                "$ref": "#/components/schemas/AB",
                "$dynamicRef": "#/components/schemas/OnlyA",
            }),
            true,
            json!({}),
            &["type"],
        );
        // `A` is a branch that is `AB` and `OnlyA` both, which resolution reads as `AB` alone.
        let wrapped = json!({
            "$ref": "#/components/schemas/ABObject",
            "$dynamicRef": "#/components/schemas/OnlyAObject",
        });
        for (case, a) in [truncating, both, wrapped].into_iter().enumerate() {
            let [_, b, c] = abc();
            assert!(
                degrades_as_wild_union(
                    json!({
                        "R": {"allOf": refusing_all},
                        "AB": listing(&["a", "b"]),
                        "OnlyA": {"const": "a"},
                        "ABObject": object(listing(&["a", "b"]), true, json!({}), &["type"]),
                        "OnlyAObject": {"properties": {"type": {"const": "a"}}},
                        "B": object(listing(&["b", "c"]), true, json!({}), &["type"]),
                        "C": object(listing(&["c"]), true, json!({}), &["type"]),
                        "Field": {"anyOf": [a, b, c]},
                    }),
                    "Field",
                )?,
                "case {case}"
            );
        }
    }

    /// A member is judged by the type generated for it, so a branch is not proved to refuse
    /// another by a kind its member's type does not have.
    #[test_util::test]
    fn a_member_is_the_kind_its_generated_type_reads() {
        let required =
            |kind: Value, x: Value| tagged_object(kind, true, json!({"x": x}), &["type", "x"]);
        let cases = [
            // `B`'s `x` lists strings beside members, which makes it a string enum that `A`'s
            // string reads too.
            (
                json!({"type": "string"}),
                json!({"enum": ["keep"], "properties": {"ignored": {"type": "string"}}}),
            ),
            // `A`'s `x` has items beside patterns, which makes it a list of floats that reads
            // `B`'s integers, rounding the ones past 2^53.
            (
                json!({
                    "items": {"type": "number"},
                    "patternProperties": {".*": {"type": "string"}},
                }),
                json!({"type": "array", "items": {"type": "integer"}}),
            ),
        ];
        for (case, (a, b)) in cases.into_iter().enumerate() {
            assert!(
                degrades_as_wild_union(
                    json!({
                        "A": required(listing(&["a", "b"]), a),
                        "B": required(listing(&["b", "c"]), b),
                        "C": tagged_object(listing(&["c"]), true, json!({}), &["type"]),
                        "Field": {"anyOf": abc()},
                    }),
                    "Field",
                )?,
                "case {case}"
            );
        }

        // `A`'s `x` is a `type: file`, which is read as a string whatever members it declares,
        // and `A` is open, so it reads `B`'s payloads and drops `keep`.
        assert!(degrades_as_wild_union(
            json!({
                "A": {
                    "type": "object", "required": ["x"],
                    "properties": {"x": {"type": "file", "properties": {"ignored": {}}}},
                },
                "B": {
                    "type": "object", "required": ["x", "keep"],
                    "properties": {
                        "x": {"enum": ["keep"], "properties": {"ignored": {}}},
                        "keep": {"type": "integer"},
                    },
                },
                "Field": {"anyOf": [
                    {"$ref": "#/components/schemas/A"},
                    {"$ref": "#/components/schemas/B"},
                ]},
            }),
            "Field",
        )?);
    }

    #[test_util::test]
    fn a_nested_union_of_strings_is_one_string_branch() {
        // `Mode` becomes one string enum, which turns every object down, so it can sit first.
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Mode": {"anyOf": [{"const": "fast"}, {"const": "slow"}]},
            "Custom": {
                "type": "object", "required": ["speed"],
                "properties": {"speed": {"type": "number"}},
            },
            "Setting": {"oneOf": [
                {"$ref": "#/components/schemas/Mode"},
                {"$ref": "#/components/schemas/Custom"},
            ]},
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert!(matches!(shape_of(&shapes, "Setting")?, Shape::Union(_)));
    }

    #[test_util::test]
    fn string_branches_merge_into_one_open_enum() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Effort": {"oneOf": [
                {"type": "string", "enum": ["auto", "concise", "detailed"]},
                {"type": "string", "enum": ["none"]},
            ]},
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let values = ["auto", "concise", "detailed", "none"].map(ToOwned::to_owned);
        assert_eq!(
            shape_of(&shapes, "Effort")?,
            &Shape::StringEnum(StringEnum::listed(values.to_vec()))
        );
    }

    /// Known values beside any string are one string enum that admits every other string, in
    /// whichever order the document lists the branches: `anyOf` is a set, and the union of its
    /// branches is any string with some of them named.
    #[test_util::test]
    fn known_values_or_any_string_are_one_enum_that_admits_the_rest() {
        let admits = |values: &[&str]| {
            Shape::StringEnum(StringEnum {
                values: values.iter().map(|&value| value.to_owned()).collect(),
                any_other: true,
            })
        };
        for branches in [
            json!([{"type": "string", "enum": ["small", "large"]}, {"type": "string"}]),
            json!([{"type": "string"}, {"type": "string", "enum": ["small", "large"]}]),
            // `anthropic` names its models as a plain string then one constant per model.
            json!([{"type": "string"}, {"const": "small"}, {"const": "large"}]),
        ] {
            let (shapes, diagnostics) =
                shapes_of(with_schemas(json!({"Model": {"anyOf": branches}})))?;
            assert!(diagnostics.is_empty(), "{diagnostics:?}");
            assert_eq!(shape_of(&shapes, "Model")?, &admits(&["small", "large"]));
        }

        // A catch-all that admits `null` too makes the enum optional, in either order.
        for branches in [
            json!([{"type": "string", "enum": ["small", "large"]}, {"type": ["string", "null"]}]),
            json!([{"type": ["string", "null"]}, {"type": "string", "enum": ["small", "large"]}]),
        ] {
            let (shapes, diagnostics) =
                shapes_of(with_schemas(json!({"Model": {"anyOf": branches}})))?;
            assert!(diagnostics.is_empty(), "{diagnostics:?}");
            assert_eq!(payload_of(&shapes, "Model")?, &admits(&["small", "large"]));
        }

        // A string with a format is a different type, so it is no catch-all for the enum.
        let (shapes, _) = shapes_of(with_schemas(json!({"Model": {"anyOf": [
            {"type": "string", "enum": ["small"]},
            {"type": "string", "format": "uuid"},
        ]}})))?;
        assert!(
            !matches!(shape_of(&shapes, "Model")?, Shape::StringEnum(_)),
            "{:?}",
            shape_of(&shapes, "Model")?
        );
    }

    #[test_util::test]
    fn a_constrained_string_branch_is_not_folded_out_of_sight() {
        // Folded into one enum, the first branch would never be classified and its `pattern` never
        // reported, so the union is matched by shape instead, where the open enum it becomes
        // would read `"b"`.
        assert!(degrades_as_wild_union(
            json!({"Code": {"oneOf": [
                {"type": "string", "enum": ["aa", "ab"], "pattern": "^aa$"},
                {"type": "string", "enum": ["b"]},
            ]}}),
            "Code",
        )?);
    }

    #[test_util::test]
    fn an_optional_wrapper_does_not_hide_a_nested_unions_fallback() {
        let object = |name: &str| {
            json!({
                "type": "object", "required": [name],
                "properties": {name: {"type": "string"}},
            })
        };
        // `Maybe` is an `Option<Inner>`, and `Inner`'s fallback reads `{"d": …}` before `D` is
        // tried, however many wrappers stand between them.
        // `Inner`'s `type` keeps it the type generated for it.
        assert!(degrades_as_wild_union(
            json!({
                "B": object("b"), "C": object("c"), "D": object("d"),
                "Inner": {"type": "object", "oneOf": [
                    {"$ref": "#/components/schemas/B"},
                    {"$ref": "#/components/schemas/C"},
                ]},
                "Maybe": {"anyOf": [{"type": "null"}, {"$ref": "#/components/schemas/Inner"}]},
                "Outer": {"oneOf": [
                    {"$ref": "#/components/schemas/Maybe"},
                    {"$ref": "#/components/schemas/D"},
                ]},
            }),
            "Outer",
        )?);
    }

    #[test_util::test]
    fn a_nested_union_of_strings_is_one_branch_wherever_it_sits() {
        // `Mode` is one string enum, so its two constants are never compared with each other.
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Mode": {"anyOf": [{"const": "fast"}, {"const": "slow"}]},
            "Setting": {"oneOf": [
                {"type": "integer"},
                {"$ref": "#/components/schemas/Mode"},
            ]},
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert!(matches!(shape_of(&shapes, "Setting")?, Shape::Union(_)));
    }

    #[test_util::test]
    fn only_a_member_the_struct_insists_on_tells_objects_apart() {
        // A second member keeps each branch from being read by its one key.
        let d = json!({
            "type": "object", "required": ["d"],
            "properties": {"d": {"type": "string"}, "y": {"type": "string"}},
        });
        // Required but nullable, `a` is an `Option` that reads a missing member as `None`, so the
        // first branch reads `{"d": …}` and drops `d`.
        assert!(degrades_as_wild_union(
            json!({
                "A": {
                    "type": "object", "required": ["a"],
                    "properties": {"a": {"type": ["string", "null"]}, "x": {"type": "string"}},
                },
                "D": d,
                "Either": {"oneOf": [
                    {"$ref": "#/components/schemas/A"},
                    {"$ref": "#/components/schemas/D"},
                ]},
            }),
            "Either",
        )?);

        // `p` is a string in one and a number in the other, but a payload of the second may leave
        // it out, and then nothing shows the first one the other kind.
        assert!(degrades_as_wild_union(
            json!({
                "A": {"type": "object", "properties": {"p": {"type": "string"}}},
                "B": {
                    "type": "object", "required": ["b"],
                    "properties": {"p": {"type": "number"}, "b": {"type": "string"}},
                },
                "Either": {"oneOf": [
                    {"$ref": "#/components/schemas/A"},
                    {"$ref": "#/components/schemas/B"},
                ]},
            }),
            "Either",
        )?);
    }

    #[test_util::test]
    fn a_nullable_member_behind_an_alias_does_not_tell_objects_apart() {
        // `P` is a union of one nullable branch, so `p` is still an `Option` that reads a missing
        // member as `None`, and the first branch reads `{"d": …}`.
        assert!(degrades_as_wild_union(
            json!({
                "P": {"anyOf": [{"type": ["string", "null"]}]},
                // A second member keeps each branch from being read by its one key.
                "A": {
                    "type": "object", "required": ["p"],
                    "properties": {"p": {"$ref": "#/components/schemas/P"}, "x": {"type": "string"}},
                },
                "D": {
                    "type": "object", "required": ["d"],
                    "properties": {"d": {"type": "string"}, "y": {"type": "string"}},
                },
                "Either": {"oneOf": [
                    {"$ref": "#/components/schemas/A"},
                    {"$ref": "#/components/schemas/D"},
                ]},
            }),
            "Either",
        )?);
    }

    #[test_util::test]
    fn a_nested_union_is_compared_as_the_type_it_becomes() {
        let object = |name: &str| {
            json!({
                "type": "object", "required": [name],
                "properties": {name: {"type": "string"}},
            })
        };
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "A": object("a"), "B": object("b"),
            // `A` again inside `Inner` is the same branch, which reads a payload the same way
            // whichever of the two matches it.
            "Inner": {"anyOf": [
                {"$ref": "#/components/schemas/A"},
                {"$ref": "#/components/schemas/B"},
            ]},
            "Repeats": {"anyOf": [
                {"$ref": "#/components/schemas/A"},
                {"$ref": "#/components/schemas/Inner"},
            ]},
            // A union of nothing but `null` is `null`, and so the outer union's own.
            "Nothing": {"anyOf": [{"type": "null"}, {"type": "null"}]},
            "Null": {"anyOf": [
                {"$ref": "#/components/schemas/Nothing"},
                {"$ref": "#/components/schemas/A"},
            ]},
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert!(matches!(shape_of(&shapes, "Repeats")?, Shape::Union(_)));
        assert!(matches!(payload_of(&shapes, "Null")?, Shape::Alias(_)));
    }

    #[test_util::test]
    fn a_string_branch_with_its_own_diagnostic_is_not_folded() {
        // Folded, the vendor `type` would never be reported, so the branches stay separate and the
        // union is matched by shape, where the first open enum would read `"c"`.
        let (_, diagnostics) = shapes_of(with_schemas(json!({"Code": {"oneOf": [
            {"type": "vendor-string", "enum": ["a", "b"]},
            {"enum": ["c"]},
        ]}})))?;
        assert!(
            !diagnostics.is_empty(),
            "a folded branch hid its diagnostic: {diagnostics:?}"
        );
    }

    #[test_util::test]
    fn an_open_tuple_is_arbitrary_json_and_tells_nothing_apart() {
        // A prefix followed by an `items` that admits values degrades to `serde_json::Value`,
        // which reads `{"d": …}` before `D` is tried.
        assert!(degrades_as_wild_union(
            json!({
                "D": {
                    "type": "object", "required": ["d"],
                    "properties": {"d": {"type": "string"}},
                },
                "Either": {"oneOf": [
                    {
                        "type": "array",
                        "prefixItems": [{"type": "string"}],
                        "items": {"type": "number"},
                    },
                    {"$ref": "#/components/schemas/D"},
                ]},
            }),
            "Either",
        )?);

        // Beside `type: string` the same keywords make no array at all, so the branch is the string
        // it says it is, which turns every object down.
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "D": {
                "type": "object", "required": ["d"],
                "properties": {"d": {"type": "string"}},
            },
            "Either": {"oneOf": [
                {"type": "string", "prefixItems": [{"type": "string"}], "items": true},
                {"$ref": "#/components/schemas/D"},
            ]},
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert!(matches!(shape_of(&shapes, "Either")?, Shape::Union(_)));
    }

    /// A last branch that admits anything is reached only by what every earlier branch refuses.
    #[test_util::test]
    fn a_last_catch_all_follows_only_branches_that_admit_what_they_read() {
        let listed = |closed: bool| {
            json!({
                "type": "object", "required": ["kind"], "additionalProperties": !closed,
                "properties": {"kind": {"type": "string", "enum": ["a"]}},
            })
        };
        // The open enum reads `{"kind": "b", "keep": 7}` as its own unlisted value, though only
        // the catch-all admits it.
        // A closed struct keeps `"b"` whole, but as the wrong variant.
        let degraded = [
            json!({"oneOf": [listed(false), {}]}),
            json!({"oneOf": [listed(true), {}]}),
            json!({"oneOf": [
                {"type": "array", "items": listed(false)},
                {"type": "array", "items": {}},
            ]}),
            json!({"oneOf": [
                {"type": "object", "properties": {"n": {"type": "integer", "enum": [1, 2]}}},
                {},
            ]}),
            // A whole branch that lists its values reads `"b"` as its own.
            json!({"oneOf": [{"type": "string", "enum": ["a"]}, {}]}),
            // A member union's fallback reads `{"v": true}`, which neither of its branches admits.
            json!({"oneOf": [
                {"type": "object", "required": ["v"], "properties": {"v": {"oneOf": [
                    {"type": "string"},
                    {"type": "integer"},
                ]}}},
                {},
            ]}),
            // A required member that may be `null` is an `Option`, which reads `{"keep": 7}`.
            json!({"oneOf": [
                {"type": "object", "required": ["id"],
                 "properties": {"id": {"type": ["string", "null"]}}},
                {},
            ]}),
            // A member that only requires names is arbitrary JSON, which reads `{"v": {}}`.
            json!({"oneOf": [
                {"type": "object", "required": ["v"],
                 "properties": {"v": {"required": ["id"]}}},
                {},
            ]}),
            // A member whose `type` names two kinds is arbitrary JSON, which reads `{"v": true}`.
            json!({"oneOf": [
                {"type": "object", "required": ["v"],
                 "properties": {"v": {"type": ["string", "integer"]}}},
                {},
            ]}),
            // A member's list beside its union is that list, whose open enum reads `"b"`.
            json!({"oneOf": [
                {"type": "object", "required": ["v"], "properties": {"v": {
                    "enum": ["a"],
                    "anyOf": [{"const": "a"}, {"type": "string"}],
                }}},
                {},
            ]}),
            // The same for a whole branch, which reads `"b"` too.
            json!({"oneOf": [
                {"enum": ["a"], "anyOf": [{"const": "a"}, {"type": "string"}]},
                {},
            ]}),
            // A list with no prefix whose items admit nothing is no tuple, and reads `[7]`.
            json!({"oneOf": [{"type": "array", "prefixItems": [], "items": false}, {}]}),
            // A constant beside both booleans admits one of them.
            json!({"oneOf": [{"type": "boolean", "enum": [true, false], "const": true}, {}]}),
            // A catch-all for objects alone is reached only by what the earlier branch refuses.
            json!({"oneOf": [listed(false), {"type": "object"}]}),
        ];
        for schema in degraded {
            assert!(
                degrades_as_wild_union(json!({"Either": schema.clone()}), "Either")?,
                "{schema} should degrade"
            );
        }

        // An open struct of plain members admits every payload it reads, and drops the members
        // it does not declare as every struct does.
        // A catch-all for objects or lists alone is the same catch-all for that kind.
        // An enum that admits any other string refuses nothing its schema admits either.
        let named = json!({
            "type": "object", "required": ["name"], "properties": {"name": {"type": "string"}},
        });
        let typed = [
            json!({"oneOf": [named, {}]}),
            json!({"oneOf": [named, {"type": "object"}]}),
            json!({"oneOf": [named, {"type": "object", "additionalProperties": {}}]}),
            json!({"oneOf": [
                {"type": "array", "items": named},
                {"type": "array"},
            ]}),
            // A tuple whose tail admits nothing refuses `[7]` and `["a", 7]`.
            json!({"oneOf": [
                {"type": "array", "prefixItems": [{"type": "string"}], "items": false},
                {},
            ]}),
            // Both booleans listed are every boolean.
            json!({"oneOf": [{"type": "boolean", "enum": [true, false]}, {}]}),
            json!({"oneOf": [
                {"type": "object", "properties": {"size": {"anyOf": [
                    {"type": "string", "enum": ["small"]},
                    {"type": "string"},
                ]}}},
                {},
            ]}),
        ];
        for schema in typed {
            let (shapes, diagnostics) = shapes_of(with_schemas(json!({"Either": schema.clone()})))?;
            assert!(diagnostics.is_empty(), "{schema}: {diagnostics:?}");
            assert!(
                matches!(shape_of(&shapes, "Either")?, Shape::Union(_)),
                "{schema} should stay typed"
            );
        }
    }

    /// A later branch's payloads carry the members it declares, so a member the earlier branch
    /// insists on and the later one never declares tells them apart, even where an open later
    /// object could carry it.
    #[test_util::test]
    fn a_later_branch_is_taken_to_carry_only_the_members_it_declares() {
        // `{"id": "b", "x": "keep"}` validates only against the second branch, and reads as the
        // first with `id` unlisted; `{"x": "keep"}` lacks `id` and reaches the second.
        // Each branch has a second member, so the union is not read by a single key.
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({"Either": {"oneOf": [
            {"type": "object", "required": ["id"], "properties": {
                "id": {"type": "string", "enum": ["a"]},
                "note": {"type": "string"},
            }},
            {"type": "object", "required": ["x"], "properties": {
                "x": {"type": "string"},
                "note": {"type": "string"},
            }},
        ]}})))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert!(matches!(shape_of(&shapes, "Either")?, Shape::Union(_)));
    }

    /// Both booleans beside a union nested too deep to check are kept, but not as a list the type
    /// holds, so they are not every boolean either, and the catch-all after them is still reached.
    #[test_util::test]
    fn an_unchecked_list_is_no_list_a_catch_all_may_follow() {
        let deep = (0..6).fold(json!({"const": true}), |inner, _| json!({"anyOf": [inner]}));
        assert!(degrades_as_wild_union(
            json!({"Either": {"anyOf": [
                {"enum": [true, false], "anyOf": [deep]},
                {},
            ]}}),
            "Either",
        )?);
    }

    /// A closed branch that keeps whole what it reads still takes the wrong variant when what it
    /// reads is a value it does not admit.
    #[test_util::test]
    fn a_closed_branch_does_not_take_an_unlisted_value_meant_for_a_later_one() {
        let closed = |member: Value| {
            json!({
                "type": "object", "additionalProperties": false, "required": ["a"],
                "properties": {"a": member},
            })
        };
        // `{"a": "zzz"}` is the second branch's, and the first reads it as `Unknown("zzz")`.
        assert!(degrades_as_wild_union(
            json!({"Either": {"oneOf": [
                closed(json!({"type": "string", "enum": ["x"]})),
                closed(json!({"type": "string"})),
            ]}}),
            "Either",
        )?);
    }

    /// A `null` that a branch admits is the union's own, however the branch says so, so no earlier
    /// branch's fallback reads it first.
    #[test_util::test]
    fn a_null_of_a_later_branch_is_read_before_any_branch() {
        // The middle union's fallback would read a `null` before the last branch is tried.
        // Its `type` keeps it the type generated for it.
        let either = |last: &Value| {
            json!({"Either": {"oneOf": [
                {"type": "string"},
                {
                    "type": ["integer", "boolean"],
                    "anyOf": [{"type": "integer"}, {"type": "boolean"}],
                },
                last,
            ]}})
        };
        let last = [
            json!({"type": ["string", "null"], "enum": ["a", null]}),
            json!({"anyOf": [{"enum": ["a", null]}, {"enum": ["b"]}]}),
            json!({"anyOf": [{"const": "a"}, {"const": "b"}, {"type": "null"}]}),
        ];
        for last in last {
            let (shapes, diagnostics) = shapes_of(with_schemas(either(&last)))?;
            assert!(diagnostics.is_empty(), "{last}: {diagnostics:?}");
            assert!(
                matches!(payload_of(&shapes, "Either")?, Shape::Union(_)),
                "{last}"
            );
        }
    }

    #[test_util::test]
    fn a_member_the_earlier_struct_insists_on_tells_objects_apart_by_kind() {
        // The later `p` may be `null`, but the earlier one is a required `String`, which turns down
        // an integer, a `null` and an absent member alike.
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({"Either": {"oneOf": [
            {
                "type": "object", "required": ["p"],
                "properties": {"p": {"type": "string"}},
            },
            {
                "type": "object", "required": ["p", "x"],
                "properties": {"p": {"type": ["integer", "null"]}, "x": {"type": "integer"}},
            },
        ]}})))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert!(matches!(shape_of(&shapes, "Either")?, Shape::Union(_)));
    }

    /// A union whose branches each list numbers under one type, one numeric enum split across
    /// branches as cloudflare writes its `feedback` parameter, reads as the enum it splits.
    /// As branches, each would be the same scalar, and the first would read every number.
    #[test_util::test]
    fn a_numeric_enum_split_across_branches_reads_as_that_enum() -> eyre::Result<()> {
        let number = |value: f64| json!({"type": "number", "enum": [value]});
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            // An OpenAPI extension, as cloudflare marks this union with, is no restriction.
            "Feedback": {
                "x-auditable": true,
                "anyOf": [number(-1.0), number(0.0), number(1.0)],
            },
            "Code": {"oneOf": [{"const": 1}, {"const": 2}]},
            "Nullable": {"anyOf": [number(1.5), number(2.5), {"type": "null"}]},
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        // Each reads as the single enum that says the same: a declared `number` is an `f64`
        // whatever its values, and bare whole constants are the integer a bare `enum` is.
        assert_eq!(
            shape_of(&shapes, "Feedback")?,
            &Shape::Scalar(Scalar::Number)
        );
        assert_eq!(
            shape_of(&shapes, "Code")?,
            &Shape::Scalar(Scalar::Integer(IntType::I64))
        );
        assert_eq!(
            payload_of(&shapes, "Nullable")?,
            &Shape::Scalar(Scalar::Number)
        );
        Ok(())
    }

    /// Named enums keep the union they are branches of, which a fold would erase.
    #[test_util::test]
    fn a_union_of_named_enums_is_not_folded() -> eyre::Result<()> {
        let to = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let (shapes, _) = shapes_of(with_schemas(json!({
            "Legacy": {"type": "integer", "enum": [1, 2], "deprecated": true},
            "Current": {"type": "integer", "enum": [2]},
            "Level": {"type": "integer", "enum": [1, 2]},
            "Either": {"anyOf": [to("Legacy"), to("Current")]},
            "Maybe": {"anyOf": [to("Level"), to("Level"), {"type": "null"}]},
        })))?;
        for name in ["Either", "Maybe"] {
            let shape = shape_of(&shapes, name)?;
            let folded = matches!(shape, Shape::Scalar(_))
                || matches!(shape, Shape::Optional(payload) if matches!(shapes.get(payload), Some(Shape::Scalar(_))));
            assert!(!folded, "{name}: {shape:?}");
        }
        Ok(())
    }

    /// A union is folded only where it is written as a plain numeric enum split across branches,
    /// and the fold is exact.
    /// Bounds and `not` are no part of that, a branch `format` sizes by the branch's own values, a
    /// `type` beside the union has to be the branches' scalar, and the scalar has to hold every
    /// value, which an `f64` does not for an integer above 2^53, nor an `i64` above its range.
    #[test_util::test]
    fn a_union_the_fold_cannot_read_exactly_stays_a_union() -> eyre::Result<()> {
        let integer = |value: i64| json!({"type": "integer", "enum": [value]});
        let unfolded = [
            json!({"maximum": 1, "anyOf": [integer(1), integer(2)]}),
            json!({"not": {"const": 1}, "anyOf": [{"const": 1}, {"const": 2}]}),
            json!({"type": "number", "anyOf": [{"const": 1}, {"const": 2}]}),
            json!({"anyOf": [
                {"type": "integer", "enum": [9_223_372_036_854_775_808_u64]},
                integer(1),
            ]}),
            // A bound is no part of a plain list, and the bounded branch may refuse `7`.
            json!({"anyOf": [
                {"type": "integer", "enum": [1]},
                {"type": "integer", "maximum": 5, "enum": [1, 7]},
            ]}),
            json!({"anyOf": [{"type": "integer", "format": "uint8", "enum": [1]}, integer(300)]}),
            json!({"anyOf": [
                {"type": "number", "enum": [9_007_199_254_740_993_u64]},
                {"type": "number", "enum": [1]},
            ]}),
            // A keyword progeny does not know may be one a validator acts on.
            json!({"oneOf": [{"const": 300}, {"const": 300, "range": [0, 255]}, {"const": 1}]}),
            // Only exact numbers keep a decimal spelling an `f64` would round, or one the default
            // decoder reads as another number.
            #[cfg(feature = "exact-numbers")]
            serde_json::from_str(
                r#"{"anyOf": [{"type": "number", "enum": [9007199254740993.0]}, {"type": "number", "enum": [1]}]}"#,
            )?,
            #[cfg(feature = "exact-numbers")]
            serde_json::from_str(
                r#"{"anyOf": [{"type": "number", "enum": [0.9999999999999999]}, {"type": "number", "enum": [2]}]}"#,
            )?,
            // The trailing zero is a digit the default decoder scales, and the two would read
            // as one `f64`.
            #[cfg(feature = "exact-numbers")]
            serde_json::from_str(
                r#"{"oneOf": [{"type": "number", "enum": [900719925474099.10]}, {"type": "number", "enum": [900719925474099]}]}"#,
            )?,
        ];
        for schema in unfolded {
            assert!(
                degrades_as_wild_union(json!({"Code": schema.clone()}), "Code")?,
                "{schema} should stay a union"
            );
        }
        Ok(())
    }

    /// The fold reads the values the union admits, and an enclosing union compares the folded
    /// branch by all of them.
    #[test_util::test]
    fn a_folded_union_admits_what_the_union_does() -> eyre::Result<()> {
        let inner = json!({"anyOf": [
            {"type": "number", "enum": [1.5]},
            {"type": "number", "enum": [1]},
        ]});
        let number = |values: &[f64]| json!({"type": "number", "enum": values});
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            // `oneOf` refuses `1`, which two branches list, so an integer branch before the
            // union reads none of the numbers it admits, and the two are told apart.
            "Exclusive": {"oneOf": [number(&[1.0, 2.5]), number(&[1.0]), number(&[3.5])]},
            "Distinct": {"oneOf": [
                {"type": "integer", "enum": [1]},
                {"$ref": "#/components/schemas/Exclusive"},
            ]},
            "Inner": inner,
            // The integer branch reads `1`, which the inner union admits after `1.5`.
            "Code": {"oneOf": [
                {"type": "integer", "enum": [0]},
                {"$ref": "#/components/schemas/Inner"},
            ]},
        })))?;
        assert_eq!(
            shape_of(&shapes, "Exclusive")?,
            &Shape::Scalar(Scalar::Number)
        );
        assert!(
            matches!(shape_of(&shapes, "Distinct")?, Shape::Union(_)),
            "{:?}",
            shape_of(&shapes, "Distinct")?
        );
        assert_eq!(shape_of(&shapes, "Inner")?, &Shape::Scalar(Scalar::Number));
        assert_eq!(shape_of(&shapes, "Code")?, &Shape::Any);
        assert!(
            diagnostics
                .iter()
                .any(|d| d.class() == BreakageClass::WildUnion
                    && d.location().to_string() == "/components/schemas/Code"),
            "{diagnostics:#?}"
        );
        Ok(())
    }

    /// airflow's `DagWarningType`, which its warning-type unions name beside a restricted string.
    fn warning_type() -> Value {
        json!({"type": "string", "enum": ["asset conflict", "duplicate dag id"]})
    }

    /// airflow's restricted string branch, which admits strings the enum does not list.
    fn custom_warning() -> Value {
        json!({"type": "string", "maxLength": 50, "pattern": r"^[a-z][a-z0-9_]*:[a-z0-9_.\-]+$"})
    }

    /// Known strings beside strings a branch restricts read as one plain string, as airflow's
    /// `warning_type` does, and the restrictions it does not hold are reported.
    #[test_util::test]
    fn known_strings_beside_restricted_ones_read_as_one_string() -> eyre::Result<()> {
        let to = json!({"$ref": "#/components/schemas/DagWarningType"});
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "DagWarningType": warning_type(),
            // The query parameter's union, marked with an extension, which is no restriction.
            "Parameter": {
                "title": "Warning Type",
                "x-origin": "airflow",
                "anyOf": [to, custom_warning(), {"type": "null"}],
            },
            "Field": {"anyOf": [to, custom_warning()]},
            "Typed": {"type": "string", "anyOf": [to, custom_warning(), {"type": "null"}]},
            // The enum alone beside `null` is still that enum, made optional.
            "Named": {"anyOf": [to, {"type": "null"}]},
        })))?;
        let string = Shape::Scalar(Scalar::String);

        // As variants the enum would read every string, so the union is the string it admits,
        // optional where a branch is `null`.
        assert_eq!(payload_of(&shapes, "Parameter")?, &string);
        assert_eq!(shape_of(&shapes, "Field")?, &string);
        assert_eq!(payload_of(&shapes, "Typed")?, &string);
        let listed = component_key(&shapes, "DagWarningType")?;
        assert_eq!(shape_of(&shapes, "Named")?, &Shape::Optional(listed));

        // Each folded union reports the length and pattern the string does not hold, and none
        // degrades.
        assert!(
            diagnostics
                .iter()
                .all(|d| d.class() != BreakageClass::WildUnion),
            "{diagnostics:#?}"
        );
        let reported: Vec<String> = diagnostics
            .iter()
            .filter(|d| {
                d.class() == BreakageClass::UnsupportedConstruct
                    && d.detail().starts_with("`maxLength`, `pattern` narrow")
            })
            .flat_map(|d| std::iter::once(d.location()).chain(d.related()))
            .map(ToString::to_string)
            .collect();
        for name in ["Parameter", "Field", "Typed"] {
            assert!(
                reported.contains(&format!("/components/schemas/{name}")),
                "{name}: {diagnostics:#?}"
            );
        }
        Ok(())
    }

    /// Restricted branches that share a keyword report it once, at the union.
    #[test_util::test]
    fn restricted_branches_report_a_shared_keyword_once() -> eyre::Result<()> {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "DagWarningType": warning_type(),
            "Code": {"anyOf": [
                {"$ref": "#/components/schemas/DagWarningType"},
                {"type": "string", "pattern": "^custom:"},
                {"type": "string", "pattern": "^plugin:"},
            ]},
        })))?;
        assert_eq!(shape_of(&shapes, "Code")?, &Shape::Scalar(Scalar::String));
        // One diagnostic names `pattern` once, at the union alone.
        let [reported] = diagnostics.as_slice() else {
            eyre::bail!("expected one diagnostic: {diagnostics:#?}");
        };
        assert_eq!(reported.class(), BreakageClass::UnsupportedConstruct);
        assert!(
            reported.detail().starts_with("`pattern` narrows"),
            "{reported:#?}"
        );
        assert_eq!(reported.occurrences().get(), 1, "{reported:#?}");
        assert_eq!(reported.location().to_string(), "/components/schemas/Code");
        Ok(())
    }

    /// A branch that reads every string makes known strings an enum that admits any other, and
    /// the values every enum branch lists, inline or named, are its values in document order.
    #[test_util::test]
    fn known_strings_beside_any_string_read_as_one_open_enum() -> eyre::Result<()> {
        let to = json!({"$ref": "#/components/schemas/DagWarningType"});
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "DagWarningType": warning_type(),
            // The restricted branch is what keeps the existing fold from reading it.
            "Open": {"anyOf": [to, {"type": "string"}, custom_warning()]},
            "Combined": {"anyOf": [
                {"const": "custom"},
                to,
                custom_warning(),
                {"type": "string", "enum": ["duplicate dag id", "unknown"]},
                {"type": "string", "description": "Any other warning."},
            ]},
            // A `format` progeny gives no type of its own restricts nothing it enforces, so the
            // branch reads every string beside the restricted one.
            "Formatted": {"anyOf": [to, {"type": "string", "format": "email"}, custom_warning()]},
            "Nullable": {
                "type": ["string", "null"],
                "anyOf": [to, {"type": "string"}, custom_warning(), {"type": "null"}],
            },
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:#?}");
        let open = |values: &[&str]| {
            Shape::StringEnum(StringEnum {
                values: values.iter().map(|&value| value.to_owned()).collect(),
                any_other: true,
            })
        };
        assert_eq!(
            shape_of(&shapes, "Open")?,
            &open(&["asset conflict", "duplicate dag id"])
        );
        assert_eq!(payload_of(&shapes, "Nullable")?, shape_of(&shapes, "Open")?);
        assert_eq!(
            shape_of(&shapes, "Combined")?,
            &open(&["custom", "asset conflict", "duplicate dag id", "unknown"])
        );
        assert_eq!(
            shape_of(&shapes, "Formatted")?,
            &open(&["asset conflict", "duplicate dag id"])
        );
        Ok(())
    }

    /// Only an `anyOf` written as strings alone, whose branches cannot be told apart, reads as one
    /// string.
    #[test_util::test]
    fn a_string_union_that_cannot_read_as_one_string_stays_a_union() -> eyre::Result<()> {
        let to = json!({"$ref": "#/components/schemas/DagWarningType"});
        // A restricted string before the enum reads the unlisted strings first, so the variants
        // are told apart and kept.
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "DagWarningType": warning_type(),
            "Reversed": {"anyOf": [custom_warning(), to, {"type": "null"}]},
        })))?;
        assert!(
            diagnostics
                .iter()
                .all(|d| d.class() != BreakageClass::WildUnion),
            "{diagnostics:#?}"
        );
        assert!(matches!(payload_of(&shapes, "Reversed")?, Shape::Union(_)));

        let unfolded = [
            // A `oneOf` refuses a listed value the restricted branch admits too.
            json!({"oneOf": [to, custom_warning()]}),
            // A date is a type of its own, which no plain string is.
            json!({"anyOf": [to, {"type": "string", "format": "date-time"}]}),
            // A keyword progeny does not know may be one a validator acts on, beside the
            // reference as well as in a branch.
            json!({"anyOf": [{"$ref": "#/components/schemas/DagWarningType", "lang": "en"}, custom_warning()]}),
            json!({"anyOf": [to, {"type": "string", "maxLength": 50, "lang": "en"}]}),
            json!({"type": "integer", "anyOf": [to, custom_warning()]}),
        ];
        for schema in unfolded {
            assert!(
                degrades_as_wild_union(
                    json!({"DagWarningType": warning_type(), "Code": schema.clone()}),
                    "Code",
                )?,
                "{schema} should stay a union"
            );
        }
        Ok(())
    }

    /// An enclosing union compares a folded union as the string it is generated as, which a later
    /// integer branch is told apart from.
    /// That string reads strings the folded union refuses, so a later string branch is not.
    #[test_util::test]
    fn an_enclosing_union_compares_a_string_union_as_one_string() -> eyre::Result<()> {
        // `"reserved"` is neither `known` nor custom, so it is meant for the later branch.
        let code = json!({"anyOf": [
            {"const": "known"},
            {"type": "string", "pattern": "^custom:"},
        ]});
        assert!(degrades_as_wild_union(
            json!({
                "Code": code,
                "Outer": {"oneOf": [
                    {"$ref": "#/components/schemas/Code"},
                    {"const": "reserved"},
                ]},
            }),
            "Outer",
        )?);

        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "DagWarningType": warning_type(),
            "WarningType": {"anyOf": [
                {"$ref": "#/components/schemas/DagWarningType"},
                custom_warning(),
            ]},
            "Code": {"oneOf": [
                {"$ref": "#/components/schemas/WarningType"},
                {"type": "integer"},
            ]},
        })))?;
        assert!(
            diagnostics
                .iter()
                .all(|d| d.class() != BreakageClass::WildUnion),
            "{diagnostics:#?}"
        );
        assert!(
            matches!(shape_of(&shapes, "Code")?, Shape::Union(_)),
            "{:?}",
            shape_of(&shapes, "Code")?
        );
        Ok(())
    }

    /// twitter's `CreateUsersBookmarkRequest`, whose union says only that a `tweet_id` or
    /// `tweet_ids` is present, written as `keyword`.
    fn bookmark(keyword: &str) -> Value {
        json!({
            "type": "object",
            "description": "At least one of `tweet_id`, `tweet_ids` is required.",
            "properties": {
                "folder_id": {"type": "string"},
                "tweet_id": {"type": "string"},
                "tweet_ids": {"type": "array", "items": {"type": "string"}},
            },
            keyword: [{"required": ["tweet_id"]}, {"required": ["tweet_ids"]}],
        })
    }

    /// Whether `shape` is the plain struct of its members, optional or not, with no union beside
    /// them.
    fn plain_struct(shape: &Shape) -> bool {
        matches!(shape, Shape::Struct(structure) if structure.flattened.is_none())
    }

    /// The wire names of a struct's fields, each with whether it is required.
    fn fields_of(shape: &Shape) -> eyre::Result<Vec<(&str, bool)>> {
        let Shape::Struct(structure) = shape else {
            eyre::bail!("not a struct: {shape:?}");
        };
        Ok(structure
            .fields
            .iter()
            .map(|field| {
                (
                    field.wire.as_str(),
                    field.required == super::Required::Always,
                )
            })
            .collect())
    }

    /// A union whose branches only require members the schema declares says which members are
    /// present, not which type the value is, so the schema reads as the struct of its members.
    /// As branches, each would read every object, and the union would be arbitrary JSON.
    #[test_util::test]
    fn a_union_of_required_lists_reads_as_the_struct_it_constrains() -> eyre::Result<()> {
        for keyword in ["anyOf", "oneOf"] {
            let (shapes, diagnostics) =
                shapes_of(with_schemas(json!({"Bookmark": bookmark(keyword)})))?;
            // Every member is optional, since no one of them is present in every payload.
            assert_eq!(
                fields_of(shape_of(&shapes, "Bookmark")?)?,
                [
                    ("folder_id", false),
                    ("tweet_id", false),
                    ("tweet_ids", false)
                ],
                "{keyword}"
            );
            // The rule the struct does not hold is reported once, at the schema.
            let [reported] = diagnostics.as_slice() else {
                eyre::bail!("{keyword}: expected one diagnostic: {diagnostics:#?}");
            };
            assert_eq!(reported.class(), BreakageClass::UnsupportedConstruct);
            assert!(
                reported
                    .detail()
                    .starts_with(&format!("`{keyword}` narrows")),
                "{reported:#?}"
            );
            assert_eq!(
                reported.location().to_string(),
                "/components/schemas/Bookmark"
            );
        }
        Ok(())
    }

    /// A schema keeps what it says beside the rule: the members it requires on its own, a `null`
    /// an `anyOf` admits, `additionalProperties`, and a `not` reported with the union, as openai's
    /// `ImageRefParam` writes "exactly one of `image_url` or `file_id`".
    #[test_util::test]
    fn a_presence_rule_keeps_what_its_schema_says_beside_it() -> eyre::Result<()> {
        let string = json!({"type": "string"});
        let members = json!({"id": string, "name": string, "slug": string});
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            // A branch may name a member the schema requires already, with annotations.
            "Required": {
                "type": "object",
                "required": ["id"],
                "properties": members,
                "anyOf": [
                    {"required": ["id", "name"], "description": "By name.", "x-origin": "test"},
                    {"required": ["id", "slug"]},
                ],
            },
            // A `oneOf` branch the schema satisfies on its own still refuses the other branch.
            "Exclusive": {
                "type": "object",
                "required": ["id"],
                "properties": members,
                "oneOf": [{"required": ["id"]}, {"required": ["name"]}],
            },
            "Nullable": {
                "type": ["object", "null"],
                "properties": members,
                "anyOf": [{"required": ["name"]}, {"required": ["slug"]}],
            },
            "ImageRef": {
                "type": "object",
                "properties": {"image_url": string, "file_id": string},
                "anyOf": [{"required": ["image_url"]}, {"required": ["file_id"]}],
                "not": {"required": ["image_url", "file_id"]},
                "additionalProperties": false,
            },
        })))?;

        // The members required on their own stay required, and the rest are optional.
        let required = [("id", true), ("name", false), ("slug", false)];
        assert_eq!(fields_of(shape_of(&shapes, "Required")?)?, required);
        assert_eq!(fields_of(shape_of(&shapes, "Exclusive")?)?, required);
        // An `anyOf` beside `null` admits `null`, which every branch does.
        assert_eq!(
            fields_of(payload_of(&shapes, "Nullable")?)?,
            [("id", false), ("name", false), ("slug", false)]
        );
        // The struct is closed, and both keywords it does not hold are reported together.
        let Shape::Struct(image) = shape_of(&shapes, "ImageRef")? else {
            eyre::bail!("not a struct: {:?}", shape_of(&shapes, "ImageRef")?);
        };
        assert_eq!(image.extra, Extra::Denied);
        assert!(
            diagnostics.iter().any(|d| {
                d.location().to_string() == "/components/schemas/ImageRef"
                    && d.detail().starts_with("`not`, `anyOf` narrow")
            }),
            "{diagnostics:#?}"
        );
        assert!(
            diagnostics
                .iter()
                .all(|d| d.class() != BreakageClass::WildUnion),
            "{diagnostics:#?}"
        );
        Ok(())
    }

    /// Only a union written as `required` lists of the schema's own members, beside an object's
    /// members, reads as a rule of presence.
    /// Anything else keeps the union, which is told apart, flattened or degraded as before.
    #[test_util::test]
    fn a_union_that_is_no_plain_presence_rule_stays_a_union() -> eyre::Result<()> {
        let string = json!({"type": "string"});
        let members = json!({"a": string, "b": string});
        let requires = |names: &[&str]| json!({"required": names});
        let object = |extra: Value| {
            let mut schema = json!({
                "type": "object",
                "properties": members,
                "anyOf": [requires(&["a"]), requires(&["b"])],
            });
            if let (Value::Object(schema), Value::Object(extra)) = (&mut schema, extra) {
                schema.extend(extra);
            }
            schema
        };
        let cases = [
            // A branch names a member the schema does not declare, as GitHub's Pages `PUT` names
            // `public`.
            object(json!({"anyOf": [requires(&["a"]), requires(&["public"])]})),
            // Without `type: object`, a struct would refuse the non-objects the schema admits.
            json!({"properties": members, "anyOf": [requires(&["a"]), requires(&["b"])]}),
            object(json!({"type": "array"})),
            // A `oneOf` refuses the `null` that every branch admits.
            json!({
                "type": ["object", "null"],
                "properties": members,
                "oneOf": [requires(&["a"]), requires(&["b"])],
            }),
            object(json!({"discriminator": {"propertyName": "a"}})),
            object(json!({"minProperties": 1})),
            object(json!({"required": ["id"]})),
            // The schema's own requirement satisfies a branch, so the `anyOf` admits every object.
            object(json!({"required": ["a"]})),
            object(json!({"anyOf": [requires(&["a"])]})),
            json!({
                "type": "object",
                "properties": members,
                "oneOf": [requires(&["a"]), requires(&[])],
            }),
            object(json!({"anyOf": [requires(&["a"]), {"description": "Anything else."}]})),
            object(json!({"anyOf": [
                requires(&["a"]),
                {"required": ["b"], "properties": {}},
            ]})),
            object(json!({"anyOf": [
                requires(&["a"]),
                {"$ref": "#/components/schemas/RequiresB"},
            ]})),
        ];
        for schema in cases {
            let schemas = json!({"Code": schema.clone(), "RequiresB": requires(&["b"])});
            let (shapes, _) = shapes_of(with_schemas(schemas))?;
            let shape = apart_from_null(&shapes, "Code")?;
            assert!(
                !plain_struct(shape),
                "{schema} should stay a union, not {shape:?}"
            );
        }

        // A branch with members of its own is a variant flattened beside the schema's members.
        let (shapes, _) = shapes_of(with_schemas(json!({"Code": object(json!({"anyOf": [
            {"required": ["c"], "properties": {"c": string}},
            {"required": ["d"], "properties": {"d": string}},
        ]}))})))?;
        let Shape::Struct(structure) = shape_of(&shapes, "Code")? else {
            eyre::bail!("not a struct: {:?}", shape_of(&shapes, "Code")?);
        };
        assert!(structure.flattened.is_some(), "{structure:?}");
        Ok(())
    }

    /// An enclosing union compares a rule of presence as the struct it reads as, which reads an
    /// object the rule refuses, such as `{}`, so it does not stand before a catch-all object.
    #[test_util::test]
    fn a_presence_rule_does_not_stand_before_a_catch_all_object() -> eyre::Result<()> {
        assert!(degrades_as_wild_union(
            json!({
                "Bookmark": bookmark("anyOf"),
                "Outer": {"anyOf": [
                    {"$ref": "#/components/schemas/Bookmark"},
                    {"type": "object"},
                ]},
            }),
            "Outer",
        )?);
        Ok(())
    }

    /// A listed integer branch is the plain integer, which refuses a number that is not whole, so
    /// a later branch that lists only such numbers is still reached.
    #[test_util::test]
    fn an_integer_branch_refuses_the_fractions_a_later_branch_lists() {
        // `2.5` is no `i64`, and `-1` is no `u64`.
        let typed = [
            json!({"oneOf": [
                {"type": "integer", "enum": [1]},
                {"type": "number", "enum": [2.5]},
            ]}),
            json!({"oneOf": [
                {"type": "integer", "enum": [1.0]},
                {"type": "number", "enum": [1.5]},
            ]}),
            // The first branch is an integer once its parts are merged.
            json!({"oneOf": [
                {"type": "number", "enum": [1], "allOf": [{"type": "integer"}]},
                {"type": "number", "enum": [1.5]},
            ]}),
            json!({"oneOf": [{"enum": [1]}, {"enum": [2.5, 3.5]}]}),
            json!({"oneOf": [
                {"type": "integer", "minimum": 0, "enum": [1]},
                {"type": "integer", "enum": [-1]},
            ]}),
        ];
        for schema in typed {
            let (shapes, diagnostics) = shapes_of(with_schemas(json!({"Code": schema.clone()})))?;
            assert!(diagnostics.is_empty(), "{schema}: {diagnostics:?}");
            assert!(
                matches!(shape_of(&shapes, "Code")?, Shape::Union(_)),
                "{schema} should stay typed"
            );
        }

        // The integer reads `2` as well, which `2.0` admits by the same value.
        let degraded = [
            json!({"oneOf": [
                {"type": "integer", "enum": [1]},
                {"type": "number", "enum": [2, 2.5]},
            ]}),
            json!({"oneOf": [
                {"type": "integer", "enum": [1]},
                {"type": "number", "enum": [2.0]},
            ]}),
        ];
        for schema in degraded {
            assert!(
                degrades_as_wild_union(json!({"Code": schema.clone()}), "Code")?,
                "{schema} should degrade"
            );
        }
    }

    /// A list beside a union reads as that list, narrowed to the values the union admits.
    #[test_util::test]
    fn a_list_beside_a_union_is_the_list_the_union_admits() {
        let listed = |values: &[&str]| {
            Shape::StringEnum(StringEnum::listed(
                values.iter().map(|value| (*value).to_owned()).collect(),
            ))
        };
        let cases = [
            // The list is the tighter bound, so `"b"` is no declared value.
            (
                json!({"enum": ["a"], "anyOf": [{"const": "a"}, {"type": "string"}]}),
                listed(&["a"]),
            ),
            // An integer branch admits no string, so there is no integer arm.
            (
                json!({"enum": ["a", "b"], "anyOf": [{"const": "a"}, {"type": "integer"}]}),
                listed(&["a"]),
            ),
            // A list that restates its union's values, the way vapi writes one, stays that list.
            (
                json!({"enum": ["x", "y", "auto"], "oneOf": [
                    {"type": "string", "enum": ["x", "y"]},
                    {"type": "string", "enum": ["auto"]},
                ]}),
                listed(&["x", "y", "auto"]),
            ),
            // A constant beside the list narrows it to itself.
            (
                json!({"enum": ["a", "b"], "const": "b", "anyOf": [{"type": "string"}]}),
                listed(&["b"]),
            ),
            // `null` stays only where the union admits it.
            (
                json!({"enum": ["a", null], "anyOf": [{"const": "a"}, {"type": "integer"}]}),
                listed(&["a"]),
            ),
            // An empty list beside a reference, as discord writes one, is no list.
            (
                json!({"type": "string", "enum": [], "anyOf": [{"const": "a"}, {"const": "b"}]}),
                listed(&["a", "b"]),
            ),
            // An empty list is no list, wherever it is written, so the other parts' list and a
            // branch's type still count.
            (
                json!({"enum": [], "allOf": [{"enum": ["a"]}], "anyOf": [{"type": "string"}]}),
                listed(&["a"]),
            ),
            (
                json!({"enum": ["a"], "anyOf": [{"const": "a"}, {"type": "integer", "enum": []}]}),
                listed(&["a"]),
            ),
            // A `false` branch is no `null` branch, so this union is no alias to keep.
            (
                json!({"enum": ["a"], "anyOf": [{"const": "a"}, false]}),
                listed(&["a"]),
            ),
            // A `null` branch that admits nothing makes no `Option` of the list.
            (
                json!({"enum": ["a"], "anyOf": [
                    {"const": "a"},
                    {"allOf": [{"type": "null"}, false]},
                ]}),
                listed(&["a"]),
            ),
            // A constant beside an empty list is still the constant.
            (
                json!({"enum": [], "const": "a", "anyOf": [{"type": "integer"}, {"type": "string"}]}),
                listed(&["a"]),
            ),
            // Two constants of one kind are read as the list, whose one integer tells them apart
            // where two integer branches would not.
            (
                json!({"enum": [1, 2], "anyOf": [{"const": 1}, {"const": 2}]}),
                Shape::Scalar(Scalar::Integer(IntType::I64)),
            ),
            // A list narrowed to `null` alone is `null`.
            (
                json!({"enum": [null], "anyOf": [{"type": "null"}, {"type": "string"}]}),
                Shape::Null,
            ),
            (
                json!({"enum": ["a", null], "anyOf": [{"type": "null"}]}),
                Shape::Null,
            ),
            // `2.0` stays a number, because the integer would refuse the way it is written, and
            // so does a number no `i64` holds.
            (
                json!({"enum": [9_223_372_036_854_775_808_u64], "anyOf": [{"type": "number"}]}),
                Shape::Scalar(Scalar::Number),
            ),
            (
                json!({"type": "number", "enum": [2.0], "anyOf": [{"type": "number"}]}),
                Shape::Scalar(Scalar::Number),
            ),
            // An unsigned integer holds what an `i64` cannot.
            (
                json!({
                    "type": "integer", "minimum": 0, "enum": [18_446_744_073_709_551_615_u64],
                    "anyOf": [{"type": "integer"}],
                }),
                Shape::Scalar(Scalar::Integer(IntType::U64)),
            ),
        ];
        for (schema, expected) in cases {
            let (shapes, diagnostics) = shapes_of(with_schemas(json!({"Code": schema.clone()})))?;
            assert!(diagnostics.is_empty(), "{schema}: {diagnostics:?}");
            assert_eq!(shape_of(&shapes, "Code")?, &expected, "{schema}");
        }
    }

    /// A union that is one branch and perhaps `null`, admitting listed values alone, already
    /// holds the list, so it keeps its own reading, a reference to a named type included.
    #[test_util::test]
    fn a_list_a_nullable_alias_holds_keeps_the_alias() {
        // Here an `Option` of its one other branch.
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({"Code": {
            "enum": ["a", null], "anyOf": [{"const": "a"}, {"type": "null"}],
        }})))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert!(matches!(shape_of(&shapes, "Code")?, Shape::Optional(_)));

        // The union's own `null` branch is the one `null`, however the `type` beside it says so.
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({"Code": {
            "type": ["string", "null"], "enum": ["a", null],
            "anyOf": [{"const": "a"}, {"type": "null"}],
        }})))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let payload = payload_of(&shapes, "Code")?;
        assert!(!matches!(payload, Shape::Optional(_)), "{payload:?}");

        // A `type` that admits `null` beside a union that refuses it is no `Option`.
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({"Code": {
            "type": ["string", "null"], "enum": ["a", null], "anyOf": [{"const": "a"}],
        }})))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert!(matches!(shape_of(&shapes, "Code")?, Shape::Alias(_)));
    }

    /// A list beside a union that cannot be narrowed exactly is reported, never dropped.
    #[test_util::test]
    fn a_list_beside_a_union_that_cannot_be_checked_is_reported() {
        let reported = |schema: Value| -> eyre::Result<(Shape, bool)> {
            let (shapes, diagnostics) = shapes_of(with_schemas(json!({"Code": schema})))?;
            let narrows = diagnostics.iter().any(|d| {
                d.class() == crate::BreakageClass::UnsupportedConstruct
                    && d.detail().contains("`enum` narrows")
            });
            Ok((shape_of(&shapes, "Code")?.clone(), narrows))
        };

        // A `pattern` might refuse `"a"`, so it is kept, and the list is reported.
        let (shape, narrows) = reported(json!({
            "enum": ["a"], "anyOf": [{"type": "string", "pattern": "^b"}, {"type": "integer"}],
        }))?;
        assert_eq!(
            shape,
            Shape::StringEnum(StringEnum::listed(vec!["a".to_owned()]))
        );
        assert!(narrows);

        // A list of objects is not checked, so the union stays and the list is reported.
        let (shape, narrows) = reported(json!({
            "enum": [{"kind": "a"}],
            "anyOf": [
                {"type": "object", "required": ["kind"], "properties": {"kind": {"const": "a"}}},
                {"type": "object", "required": ["kind"], "properties": {"kind": {"const": "b"}}},
            ],
        }))?;
        assert!(!matches!(shape, Shape::StringEnum(_)), "{shape:?}");
        assert!(narrows);

        // `1` and `1.0` are one value, so both survive the `allOf`, and a list of a string and a
        // number has no one Rust type to be.
        let (shape, _) = reported(json!({
            "allOf": [{"enum": [1, "a"]}, {"enum": [1.0, "a"]}],
            "anyOf": [{"type": "integer"}, {"type": "string"}],
        }))?;
        assert_eq!(shape, Shape::Any);

        // A list beside a union of members is not narrowed, and is reported.
        let (_, narrows) = reported(json!({
            "enum": ["a"],
            "properties": {"unused": {"type": "string"}},
            "anyOf": [{"const": "a"}, {"type": "string"}],
        }))?;
        assert!(narrows);

        // A list and a constant that share no value admit nothing either.
        let (shapes, _) = shapes_of(with_schemas(json!({"Code": {
            "enum": ["a"], "const": "b", "anyOf": [{"type": "string"}],
        }})))?;
        assert_eq!(shape_of(&shapes, "Code")?, &Shape::Any);

        // A branch that refers back to the schema is read without recursing into it, so this
        // returns at all.
        let (shapes, _) = shapes_of(with_schemas(json!({"Code": {
            "enum": ["a"], "anyOf": [{"const": "a"}, {"$ref": "#/components/schemas/Code"}],
        }})))?;
        shape_of(&shapes, "Code")?;

        // Under `oneOf` a value two branches admit is refused, so this admits nothing at all.
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({"Code": {
            "enum": ["a"], "oneOf": [{"const": "a"}, {"type": "string"}],
        }})))?;
        assert_eq!(shape_of(&shapes, "Code")?, &Shape::Any);
        assert!(
            diagnostics
                .iter()
                .any(|d| d.detail().contains("accepts no value at all")),
            "{diagnostics:?}"
        );
    }

    /// A union branch whose list beside its own union is narrowed is the enum it reads as, so a
    /// later branch of another kind is still reached.
    #[test_util::test]
    fn a_narrowed_branch_leaves_other_kinds_to_later_branches() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({"Either": {"anyOf": [
            {"enum": ["a"], "anyOf": [{"const": "a"}, {"type": "integer"}]},
            {"type": "integer"},
        ]}})))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert!(matches!(shape_of(&shapes, "Either")?, Shape::Union(_)));
    }

    #[test_util::test]
    fn a_bare_numeric_enum_is_a_number_rather_than_arbitrary_json() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Code": {"enum": [1, 2, 3]},
            "Ratio": {"enum": [0.5, 1.5]},
            "Flag": {"enum": [true, false]},
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        // `type` is not the only way a document names a kind, and reading these as arbitrary JSON
        // lost the type *and* gave a union branch that swallows its siblings.
        assert_eq!(
            shape_of(&shapes, "Code")?,
            &Shape::Scalar(Scalar::Integer(IntType::I64))
        );
        assert_eq!(shape_of(&shapes, "Ratio")?, &Shape::Scalar(Scalar::Number));
        assert_eq!(shape_of(&shapes, "Flag")?, &Shape::Scalar(Scalar::Bool));
    }

    #[test_util::test]
    fn an_enum_that_repeats_a_value_gives_one_variant_per_distinct_value() {
        let (shapes, _) = shapes_of(with_schemas(json!({
            // Not adjacent, which is the whole reason `Vec::dedup` missed it: two variants renamed
            // to `"a"` gave serde a second one it can never produce or report.
            "Repeats": {"type": "string", "enum": ["a", "b", "a"]},
        })))?;
        assert_eq!(
            shape_of(&shapes, "Repeats")?,
            &Shape::StringEnum(StringEnum::listed(vec!["a".to_owned(), "b".to_owned()]))
        );
    }

    #[test_util::test]
    fn branches_of_different_kinds_still_need_no_tag() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Either": {"anyOf": [
                {"type": "string"},
                {"type": "integer"},
                {"type": "array", "items": {"type": "string"}},
            ]},
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let Shape::Union(either) = shape_of(&shapes, "Either")? else {
            panic!("expected a union");
        };
        // 754 of the corpus's `anyOf`s are this. Nothing is lost by matching them structurally,
        // and degrading them would be a large loss for a hazard that does not apply.
        assert_eq!(either.variants.len(), 3);
        assert_eq!(either.tag, None);
    }

    #[test_util::test]
    fn an_unmapped_variant_is_refused_rather_than_named_after_its_rust_type() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Holder": {
                "type": "object",
                "properties": {
                    "either": {
                        "oneOf": [
                            {"type": "object", "properties": {"kind": {"type": "string"}, "a": {"type": "string"}}},
                            {"type": "object", "properties": {"kind": {"type": "string"}, "b": {"type": "string"}}},
                        ],
                        "discriminator": {"propertyName": "kind"},
                    },
                },
            },
        })))?;
        let Shape::Struct(holder) = shape_of(&shapes, "Holder")? else {
            panic!("expected a struct");
        };
        let either = &holder.fields[0].shape;
        // Inline branches have no component name, and the mapping names nothing either, so there
        // is no string the tag would hold that the document actually stated.
        assert_eq!(shapes.get(either), Some(&Shape::Any));
        assert!(
            diagnostics
                .iter()
                .any(|d| d.class() == crate::BreakageClass::DiscriminatorEdgeCase),
            "{diagnostics:?}"
        );
    }

    #[test_util::test]
    fn a_variant_that_is_itself_a_response_body_keeps_its_tag() {
        let document = json!({
            "openapi": "3.1.0",
            "info": {"title": "t", "version": "1"},
            "paths": {
                "/file": {"get": {
                    "operationId": "getFile",
                    "responses": {"200": {
                        "description": "the file itself, where `kind` really is on the wire",
                        "content": {"application/json": {
                            "schema": {"$ref": "#/components/schemas/FromFile"},
                        }},
                    }},
                }},
            },
            "components": {"schemas": {
                "FromFile": {
                    "type": "object", "required": ["kind", "location"],
                    "properties": {"kind": {"type": "string"}, "location": {"type": "string"}},
                },
                "FromUrl": {
                    "type": "object", "required": ["kind", "location"],
                    "properties": {"kind": {"type": "string"}, "location": {"type": "string"}},
                },
                "Source": {
                    "oneOf": [
                        {"$ref": "#/components/schemas/FromFile"},
                        {"$ref": "#/components/schemas/FromUrl"},
                    ],
                    "discriminator": {"propertyName": "kind"},
                },
            }},
        });
        let (shapes, diagnostics) = shapes_of(document)?;
        // The refusal of consumption comes from the half of the safety condition that has no edge
        // to be found by: an API-surface position points at no shape, so a walk over shapes alone
        // never sees that `FromFile` is a `200` body. Stripping `kind` there loses it on the
        // wire — so the tag stays on the variants and the union carries it instead.
        let Shape::Struct(from_file) = shape_of(&shapes, "FromFile")? else {
            panic!("expected a struct");
        };
        assert!(
            from_file.fields.iter().any(|field| field.wire == "kind"),
            "the response body kept `kind`: {from_file:?}"
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let Shape::Union(source) = shape_of(&shapes, "Source")? else {
            panic!("expected a union");
        };
        assert_eq!(
            source.tag,
            Some(Tag {
                property: "kind".to_owned(),
                style: TagStyle::Carried,
                absent: None,
                null: None,
                shared: false,
                kinds: Vec::new(),
            })
        );
    }

    #[test_util::test]
    fn a_variant_only_a_declared_component_points_at_is_not_on_the_wire() {
        // The same document, with the `200` moved into a `components.responses` entry that no
        // operation references. Being *declared* is not being on the wire — the same reason a
        // `components.schemas` entry does not count — so the tag is affordable here and the union
        // keeps its type instead of degrading to arbitrary JSON.
        let document = json!({
            "openapi": "3.1.0",
            "info": {"title": "t", "version": "1"},
            "paths": {
                "/source": {"get": {
                    "operationId": "getSource",
                    "responses": {"200": {
                        "description": "the union itself",
                        "content": {"application/json": {
                            "schema": {"$ref": "#/components/schemas/Source"},
                        }},
                    }},
                }},
            },
            "components": {
                "responses": {
                    "TheFile": {
                        "description": "declared and never used",
                        "content": {"application/json": {
                            "schema": {"$ref": "#/components/schemas/FromFile"},
                        }},
                    },
                },
                "schemas": {
                    "FromFile": {
                        "type": "object", "required": ["kind", "location"],
                        "properties": {"kind": {"type": "string"}, "location": {"type": "string"}},
                    },
                    "FromUrl": {
                        "type": "object", "required": ["kind", "location"],
                        "properties": {"kind": {"type": "string"}, "location": {"type": "string"}},
                    },
                    "Source": {
                        "oneOf": [
                            {"$ref": "#/components/schemas/FromFile"},
                            {"$ref": "#/components/schemas/FromUrl"},
                        ],
                        "discriminator": {"propertyName": "kind"},
                    },
                },
            },
        });
        let (shapes, _) = shapes_of(document)?;
        let Shape::Union(union) = shape_of(&shapes, "Source")? else {
            panic!(
                "the union should have kept its type: {:?}",
                shape_of(&shapes, "Source")?
            );
        };
        assert_eq!(
            union.tag,
            Some(Tag {
                property: "kind".to_owned(),
                style: TagStyle::Consumed,
                absent: None,
                null: None,
                shared: false,
                kinds: Vec::new(),
            })
        );
        // And the variant gave the property up, because nothing else carries it.
        let Shape::Struct(from_file) = shape_of(&shapes, "FromFile")? else {
            panic!("expected a struct");
        };
        assert!(
            !from_file.fields.iter().any(|field| field.wire == "kind"),
            "{from_file:?}"
        );
    }

    #[test_util::test]
    fn an_explicit_mapping_names_the_variants_the_document_chose() {
        let (shapes, _) = shapes_of(with_schemas(json!({
            "A": {"type": "object", "properties": {"kind": {"type": "string"}, "shared": {"type": "string"}}},
            "B": {"type": "object", "properties": {"kind": {"type": "string"}, "shared": {"type": "string"}}},
            "Either": {
                "oneOf": [
                    {"$ref": "#/components/schemas/A"},
                    {"$ref": "#/components/schemas/B"},
                ],
                "discriminator": {
                    "propertyName": "kind",
                    // Both spellings OpenAPI allows, side by side.
                    "mapping": {"first": "#/components/schemas/A", "second": "B"},
                },
            },
        })))?;
        let Shape::Union(either) = shape_of(&shapes, "Either")? else {
            panic!("expected a union");
        };
        let tags: Vec<Option<&str>> = either
            .variants
            .iter()
            .map(|variant| variant.tag.as_deref())
            .collect();
        assert_eq!(tags, [Some("first"), Some("second")]);
    }

    #[test_util::test]
    fn a_draft_04_tuple_is_a_tuple_once_normalization_has_run() {
        let (shapes, _) = shapes_of(with_schemas(json!({
            "Pair": {"type": "array", "items": [{"type": "string"}, {"type": "integer"}]},
        })))?;
        let Shape::Tuple { items } = shape_of(&shapes, "Pair")? else {
            panic!("expected a tuple");
        };
        assert_eq!(items.len(), 2);
    }

    /// `additionalItems: false` — normalized to `items: false` — forbids a tail, which is
    /// exactly what a fixed-arity tuple expresses.
    #[test_util::test]
    fn a_tuple_whose_tail_admits_nothing_stays_a_tuple() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Pair": {"type": "array",
                     "items": [{"type": "string"}, {"type": "integer"}],
                     "additionalItems": false},
        })))?;
        let Shape::Tuple { items } = shape_of(&shapes, "Pair")? else {
            panic!("expected a tuple");
        };
        assert_eq!(items.len(), 2);
        assert!(
            !diagnostics
                .iter()
                .any(|found| found.class() == BreakageClass::UnsupportedConstruct),
            "{diagnostics:?}"
        );
    }

    /// A prefix followed by an `items` that admits values allows instances longer than the
    /// prefix, and a generated `(A, B)` would refuse them — wrong about the wire, and until this
    /// diagnostic existed, silently so: the tail was carried in a field nothing ever lowered.
    #[test_util::test]
    fn a_tuple_whose_tail_admits_values_degrades_loudly() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Row": {"type": "array",
                    "prefixItems": [{"type": "string"}, {"type": "integer"}],
                    "items": {"type": "number"}},
        })))?;
        assert!(matches!(shape_of(&shapes, "Row")?, Shape::Any));
        let found: Vec<_> = diagnostics
            .iter()
            .filter(|found| found.class() == BreakageClass::UnsupportedConstruct)
            .collect();
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(found[0].detail().contains("prefixItems"), "{found:#?}");
    }

    /// A prefix of 16 positions is a tuple, and one of 17 is past what serde and the lenient
    /// decoder implement, so it degrades with a diagnostic naming both numbers.
    #[test_util::test]
    fn a_tuple_past_sixteen_positions_degrades_loudly() {
        let tuple = |arity: usize| {
            json!({"type": "array", "prefixItems": vec![json!({"type": "string"}); arity],
                   "items": false})
        };
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Longest": tuple(16),
            "TooLong": tuple(17),
        })))?;
        assert!(matches!(
            shape_of(&shapes, "Longest")?,
            Shape::Tuple { items } if items.len() == 16
        ));
        assert_eq!(shape_of(&shapes, "TooLong")?, &Shape::Any);
        let [found] = diagnostics.as_slice() else {
            eyre::bail!("one diagnostic: {diagnostics:#?}");
        };
        assert_eq!(found.class(), BreakageClass::UnsupportedConstruct);
        assert_eq!(found.location().to_string(), "/components/schemas/TooLong");
        assert!(
            found.detail().contains("lists 17 positions, past the 16"),
            "{found:#?}"
        );
    }

    /// A tuple too long to generate is arbitrary JSON in a union too, which reads `{"d": …}`
    /// before `D` is tried, so the union cannot tell its branches apart.
    /// The branch is never classified on its own, so the union's diagnostic names the arity
    /// limit.
    #[test_util::test]
    fn a_long_tuple_is_arbitrary_json_and_tells_nothing_apart() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
                "D": {
                    "type": "object", "required": ["d"],
                    "properties": {"d": {"type": "string"}},
                },
                "Either": {"oneOf": [
                    {
                        "type": "array",
                        "prefixItems": vec![json!({"type": "string"}); 17],
                        "items": false,
                    },
                    {"$ref": "#/components/schemas/D"},
                ]},
        })))?;
        assert_eq!(shape_of(&shapes, "Either")?, &Shape::Any);
        let [found] = diagnostics.as_slice() else {
            eyre::bail!("one diagnostic: {diagnostics:#?}");
        };
        assert_eq!(found.class(), BreakageClass::WildUnion);
        assert!(
            found
                .detail()
                .contains("lists 17 `prefixItems` positions, past the 16"),
            "{found:#?}"
        );

        // An open tail, or a second kind, degrades the branch whatever its length, so the limit
        // is not given as the reason.
        for branch in [
            json!({
                "type": "array",
                "prefixItems": vec![json!({"type": "string"}); 17],
                "items": true,
            }),
            json!({
                "type": ["array", "string"],
                "prefixItems": vec![json!({"type": "string"}); 17],
                "items": false,
            }),
        ] {
            let (_, diagnostics) = shapes_of(with_schemas(json!({
                "D": {
                    "type": "object", "required": ["d"],
                    "properties": {"d": {"type": "string"}},
                },
                "Either": {"oneOf": [branch, {"$ref": "#/components/schemas/D"}]},
            })))?;
            let wild = diagnostics
                .iter()
                .find(|found| found.class() == BreakageClass::WildUnion)
                .ok_or_eyre("the union degrades")?;
            assert!(!wild.detail().contains("past the 16"), "{wild:#?}");
        }
    }

    #[test_util::test]
    fn a_fixed_length_array_is_told_apart_from_a_list() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Point": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3},
            "List": {"type": "array", "items": {"type": "number"}, "minItems": 1},
        })))?;
        assert!(matches!(
            shape_of(&shapes, "Point")?,
            Shape::FixedArray { len: 3, .. }
        ));
        assert!(matches!(shape_of(&shapes, "List")?, Shape::Array { .. }));
        let reported = diagnostics
            .iter()
            .find(|diagnostic| diagnostic.detail().contains("`minItems`"))
            .ok_or_eyre("the list's untyped lower bound should be reported")?;
        assert_eq!(reported.occurrences().get(), 1);
        assert!(!reported.detail().contains("`maxItems`"), "{reported}");
    }

    #[test_util::test]
    fn a_validating_keyword_does_not_narrow_the_type_but_is_reported() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Odd": {
                "type": "object",
                "properties": {"a": {"type": "string"}},
                "not": {"required": ["b"]},
            },
        })))?;
        // The struct survives: `not` narrows validity, and dropping the type would lose more than
        // ignoring the keyword does.
        assert!(matches!(shape_of(&shapes, "Odd")?, Shape::Struct(_)));
        let reported = diagnostics
            .iter()
            .find(|d| d.class() == crate::BreakageClass::UnsupportedConstruct)
            .ok_or_eyre("test fixture should contain this value")?;
        assert!(reported.detail().contains("`not`"), "{reported}");
    }

    #[test_util::test]
    fn every_untyped_value_constraint_is_reported() {
        let (_, diagnostics) = shapes_of(with_schemas(json!({
            "Multiple": {"type": "number", "multipleOf": 2},
            "Maximum": {"type": "number", "maximum": 10},
            "ExclusiveMaximum": {"type": "number", "exclusiveMaximum": 10},
            "Minimum": {"type": "number", "minimum": -10},
            "ExclusiveMinimum": {"type": "number", "exclusiveMinimum": -10},
            "MaxLength": {"type": "string", "maxLength": 10},
            "MinLengthA": {"type": "string", "minLength": 1},
            "MinLengthB": {"type": "string", "minLength": 2},
            "Pattern": {"type": "string", "pattern": "^[a-z]+$"},
            "MaxItems": {"type": "array", "items": true, "maxItems": 10},
            "MinItems": {"type": "array", "items": true, "minItems": 1},
            "UniqueItems": {"type": "array", "items": true, "uniqueItems": true},
            "MaxContains": {
                "type": "array",
                "contains": {"type": "string"},
                "maxContains": 2
            },
            "MinContains": {
                "type": "array",
                "contains": {"type": "string"},
                "minContains": 1
            },
            "MaxProperties": {"type": "object", "maxProperties": 2},
            "MinProperties": {"type": "object", "minProperties": 1},
        })))?;
        for keyword in [
            "multipleOf",
            "maximum",
            "exclusiveMaximum",
            "minimum",
            "exclusiveMinimum",
            "maxLength",
            "minLength",
            "pattern",
            "maxItems",
            "minItems",
            "uniqueItems",
            "maxContains",
            "minContains",
            "maxProperties",
            "minProperties",
        ] {
            let named = format!("`{keyword}`");
            assert!(
                diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.detail().contains(&named)),
                "{keyword} was silent: {diagnostics:#?}"
            );
        }
        let min_length = diagnostics
            .iter()
            .find(|diagnostic| diagnostic.detail().starts_with("`minLength` narrow"))
            .ok_or_eyre("the repeated constraint should produce a diagnostic")?;
        assert_eq!(min_length.occurrences().get(), 2);
    }

    #[test_util::test]
    fn a_value_constraint_beside_a_reference_cannot_vanish() {
        let (_, diagnostics) = shapes_of(with_schemas(json!({
            "Base": {"type": "string"},
            "Constrained": {
                "$ref": "#/components/schemas/Base",
                "pattern": "^[a-z]+$"
            },
        })))?;
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.detail().contains("`pattern`")),
            "{diagnostics:#?}"
        );
    }

    #[test_util::test]
    fn the_swagger_era_file_type_is_repaired_into_a_binary_string() {
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Upload": {"type": "file"},
            "MaybeUpload": {"type": ["file", "null"]},
        })))?;
        let binary = Shape::Format(super::Format::Binary);
        assert_eq!(shape_of(&shapes, "Upload")?, &binary);
        assert_eq!(payload_of(&shapes, "MaybeUpload")?, &binary);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].action(), crate::Action::Repair);
        assert_eq!(diagnostics[0].occurrences().get(), 2);
    }

    /// A lower bound of zero is what an unsigned integer expresses, so it is not a degradation.
    #[test_util::test]
    fn a_zero_lower_bound_on_an_unsigned_integer_is_not_reported() {
        struct Case {
            /// Text, because `json!` would read `1e-400` as `0.0` before progeny sees it.
            schema: &'static str,
            shape: Option<Shape>,
            bound_reported: bool,
        }
        let unsigned = || Shape::Scalar(Scalar::Integer(IntType::U64));
        // Whether `serde_json` keeps literals as written, which `exact-numbers` turns on and so
        // may another crate in the build.
        let exact = serde_json::from_str::<Value>("1e-400")? != json!(0.0);
        let case = |schema, shape, bound_reported| Case {
            schema,
            shape,
            bound_reported,
        };
        let cases = [
            // Expressed by the unsigned integer
            case(
                r#"{"type": "integer", "minimum": 0}"#,
                Some(unsigned()),
                false,
            ),
            case(
                r#"{"type": ["integer", "null"], "format": "uint32", "minimum": 0}"#,
                Some(unsigned()),
                false,
            ),
            case(
                r#"{"allOf": [{"type": "integer"}, {"minimum": 0}, {"minimum": -3}]}"#,
                Some(unsigned()),
                false,
            ),
            case(r#"{"enum": [0, 1], "minimum": 0}"#, Some(unsigned()), false),
            // Zero spelled as a float, the way schemars writes every bound
            case(
                r#"{"type": "integer", "minimum": 0.0}"#,
                Some(unsigned()),
                false,
            ),
            case(
                r#"{"type": ["integer", "null"], "minimum": 0.0}"#,
                Some(unsigned()),
                false,
            ),
            case(
                r#"{"type": "integer", "minimum": -0.0}"#,
                Some(unsigned()),
                false,
            ),
            case(
                r#"{"type": "integer", "minimum": 0e0}"#,
                Some(unsigned()),
                false,
            ),
            // Narrower than the unsigned integer
            case(
                r#"{"type": "integer", "minimum": 1}"#,
                Some(unsigned()),
                true,
            ),
            case(
                r#"{"type": "integer", "exclusiveMinimum": 0}"#,
                Some(unsigned()),
                true,
            ),
            case(
                r#"{"allOf": [{"type": "integer", "minimum": 0}, {"minimum": 2}]}"#,
                Some(unsigned()),
                true,
            ),
            case(
                r#"{"type": "integer", "minimum": 1.0}"#,
                Some(unsigned()),
                true,
            ),
            // Above zero, which only a build that keeps number literals can tell from `0.0`
            case(
                r#"{"type": "integer", "minimum": 1e-400}"#,
                Some(unsigned()),
                exact,
            ),
            // Not an unsigned integer at all
            case(r#"{"type": "number", "minimum": 0}"#, None, true),
            case(
                r#"{"type": "integer", "minimum": 0, "anyOf": [{"type": "integer"}]}"#,
                None,
                true,
            ),
        ];
        for Case {
            schema,
            shape,
            bound_reported,
        } in cases
        {
            let parsed: Value = serde_json::from_str(schema)?;
            let (shapes, diagnostics) = shapes_of(with_schemas(json!({ "Bounded": parsed })))?;
            let reported = diagnostics
                .iter()
                .any(|found| found.class() == BreakageClass::UnsupportedConstruct);
            assert_eq!(reported, bound_reported, "{schema}: {diagnostics:#?}");
            if let Some(shape) = shape {
                assert_eq!(apart_from_null(&shapes, "Bounded")?, &shape, "{schema}");
            }
        }
    }

    /// Integers sized by format take the width and sign their `format` names, where the bounds
    /// and listed values fit it, and keep the wide type, reported, where they do not.
    #[test_util::test]
    fn integers_sized_by_format_follow_a_format_they_fit() {
        use crate::config::IntegerWidth;

        let integer = |integer| Shape::Scalar(Scalar::Integer(integer));
        // The schema, the shape it becomes, and a phrase its one report says, if it has one.
        let cases = [
            (
                json!({"type": "integer", "format": "int32"}),
                integer(IntType::I32),
                None,
            ),
            (
                json!({"type": ["integer", "null"], "format": "uint16", "minimum": 0}),
                integer(IntType::U16),
                None,
            ),
            // A bound at the end of the range is what the type expresses.
            (
                json!({"type": "integer", "format": "uint16", "maximum": 65535}),
                integer(IntType::U16),
                None,
            ),
            (
                json!({"type": "integer", "format": "uint8", "exclusiveMaximum": 256}),
                integer(IntType::U8),
                None,
            ),
            (
                json!({"type": "integer", "format": "uint8", "maximum": 255.0}),
                integer(IntType::U8),
                None,
            ),
            (
                json!({"type": "integer", "format": "uint"}),
                integer(IntType::U64),
                None,
            ),
            // The format's sign wins, and a `minimum` the signed type does not hold is reported.
            (
                json!({"type": "integer", "format": "int32", "minimum": 0}),
                integer(IntType::I32),
                Some("`minimum` narrows"),
            ),
            // A bound or listed value past the width, an unknown format, and parts that
            // disagree keep the wide type.
            (
                json!({"type": "integer", "format": "uint8", "maximum": 256}),
                integer(IntType::I64),
                Some("reaches past it"),
            ),
            (
                json!({"type": "integer", "format": "uint", "minimum": -1}),
                integer(IntType::I64),
                Some("reaches past it"),
            ),
            (
                json!({"type": "integer", "format": "uint8", "enum": [0, 300]}),
                integer(IntType::I64),
                Some("does not fit it"),
            ),
            (
                json!({"type": "integer", "format": "int128"}),
                integer(IntType::I64),
                Some("names no integer width"),
            ),
            (
                json!({"allOf": [{"type": "integer", "format": "int32"}, {"format": "int64"}]}),
                integer(IntType::I64),
                Some("different `format`s"),
            ),
            // A `number` stays a float.
            (
                json!({"type": "number", "format": "int32"}),
                Shape::Scalar(Scalar::Number),
                Some("but the schema is a `number`"),
            ),
        ];
        for (schema, shape, reported) in cases {
            let (shapes, diagnostics) = shapes_sized(
                with_schemas(json!({"Count": schema.clone()})),
                IntegerWidth::ByFormat,
            )?;
            assert_eq!(apart_from_null(&shapes, "Count")?, &shape, "{schema}");
            match reported {
                Some(phrase) => assert!(
                    diagnostics.iter().any(|d| d.detail().contains(phrase)),
                    "{schema}: {diagnostics:#?}"
                ),
                None => assert!(diagnostics.is_empty(), "{schema}: {diagnostics:#?}"),
            }
        }
    }

    /// Integers listed across a union's branches are the integer they list, so a format beside
    /// the union sizes it by every listed value, as it sizes a single `enum`.
    #[test_util::test]
    fn a_format_beside_a_folded_union_sizes_it_by_every_listed_value() {
        use crate::config::IntegerWidth;

        let union = |values: [i64; 2]| {
            json!({"format": "uint8", "anyOf": [
                {"type": "integer", "enum": [values[0]]},
                {"type": "integer", "enum": [values[1]]},
            ]})
        };
        let (shapes, diagnostics) = shapes_sized(
            with_schemas(json!({"Small": union([1, 2]), "Large": union([1, 300])})),
            IntegerWidth::ByFormat,
        )?;
        assert_eq!(
            shape_of(&shapes, "Small")?,
            &Shape::Scalar(Scalar::Integer(IntType::U8))
        );
        // `300` does not fit, so the integer stays wide and the format is reported.
        assert_eq!(
            shape_of(&shapes, "Large")?,
            &Shape::Scalar(Scalar::Integer(IntType::I64))
        );
        assert!(
            diagnostics.iter().any(|d| d
                .detail()
                .contains("a value the schema lists does not fit it")),
            "{diagnostics:#?}"
        );
    }

    /// A format sizes an integer of its schema's own only, and only where the configuration says
    /// so.
    #[test_util::test]
    fn an_integer_format_sizes_nothing_it_does_not_describe() {
        use crate::config::IntegerWidth;

        // A format beside a union sizes nothing, which is reported.
        let (_, diagnostics) = shapes_sized(
            with_schemas(json!({"Count": {
                "format": "int32", "anyOf": [{"type": "integer"}, {"type": "string"}],
            }})),
            IntegerWidth::ByFormat,
        )?;
        assert!(
            diagnostics
                .iter()
                .any(|d| d.detail().contains("the format sizes nothing")),
            "{diagnostics:#?}"
        );

        // Without the setting, a format sizes nothing, and is not reported.
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Count": {"type": "integer", "format": "int32"},
        })))?;
        assert_eq!(
            shape_of(&shapes, "Count")?,
            &Shape::Scalar(Scalar::Integer(IntType::I64))
        );
        assert!(diagnostics.is_empty(), "{diagnostics:#?}");
    }

    /// A branch whose format may make it a signed integer is not shown to refuse a negative
    /// value, however the later branch spells it, whichever way the configuration sizes it.
    #[test_util::test]
    fn a_format_that_may_sign_a_branch_keeps_it_from_refusing_a_negative() {
        for integers in [
            crate::config::IntegerWidth::Wide,
            crate::config::IntegerWidth::ByFormat,
        ] {
            let (shapes, diagnostics) = shapes_sized(
                with_schemas(json!({"Either": {"anyOf": [
                    {"type": "integer", "format": "int32", "minimum": 0, "enum": [0]},
                    {"type": "number", "enum": [-1.0]},
                ]}})),
                integers,
            )?;
            let wild = diagnostics
                .iter()
                .any(|d| d.class() == crate::BreakageClass::WildUnion);
            assert!(
                wild && shape_of(&shapes, "Either")? == &Shape::Any,
                "{integers:?}"
            );
        }
    }

    #[test_util::test]
    fn integers_take_their_sign_from_bounds_and_never_their_width() {
        let (shapes, _) = shapes_of(with_schemas(json!({
            "Count": {"type": "integer", "minimum": 0, "maximum": 100},
            "Offset": {"type": "integer", "minimum": -5},
            "Plain": {"type": "integer"},
        })))?;
        assert_eq!(
            shape_of(&shapes, "Count")?,
            &Shape::Scalar(Scalar::Integer(IntType::U64))
        );
        assert_eq!(
            shape_of(&shapes, "Offset")?,
            &Shape::Scalar(Scalar::Integer(IntType::I64))
        );
        assert_eq!(
            shape_of(&shapes, "Plain")?,
            &Shape::Scalar(Scalar::Integer(IntType::I64))
        );
    }

    /// Every location `class` is reported at, the ones folded into another record's included,
    /// sorted.
    fn reported_at(diagnostics: &[Diagnostic], class: BreakageClass) -> Vec<String> {
        let mut locations: Vec<String> = diagnostics
            .iter()
            .filter(|found| found.class() == class)
            .flat_map(|found| std::iter::once(found.location()).chain(found.related()))
            .map(ToString::to_string)
            .collect();
        locations.sort();
        locations
    }

    /// The key of the component named `name`.
    fn component_key(shapes: &Shapes, name: &str) -> eyre::Result<ShapeKey> {
        let root = shapes
            .roots()
            .iter()
            .find(|root| root.hint.iter().any(|segment| segment == name))
            .ok_or_else(|| eyre::eyre!("no root named {name}"))?;
        Ok(root.key.clone())
    }

    /// An object requiring `member` with the values `values`, beside a member every such object
    /// declares, so by shape alone each would read the others' payloads.
    fn named_object(member: &str, values: &[&str]) -> Value {
        json!({
            "type": "object",
            "required": [member],
            "properties": {member: {"type": "string", "enum": values}, "model": {"type": "string"}},
        })
    }

    /// The tagged variants of `union` as the component each holds and the tag it writes, and the
    /// branches of other kinds.
    fn tagged_and_kinds(union: &Union) -> (Vec<(ShapeKey, Option<String>)>, Vec<ShapeKey>) {
        let tagged = union
            .variants
            .iter()
            .map(|variant| (variant.shape.clone(), variant.tag.clone()))
            .collect();
        let kinds = union
            .tag
            .as_ref()
            .map(|tag| tag.kinds.clone())
            .unwrap_or_default();
        (tagged, kinds)
    }

    /// vapi's voicemail detection: `"off"` beside four objects each requiring `provider` with a
    /// value of its own reads a string as the string branch and an object by its tag, where it
    /// used to degrade because one object reads another's payloads by shape.
    #[test_util::test]
    fn a_string_beside_objects_that_name_themselves_reads_each_by_kind_then_tag() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Google": named_object("provider", &["google"]),
            "OpenAi": named_object("provider", &["openai"]),
            "Twilio": named_object("provider", &["twilio"]),
            "Vapi": named_object("provider", &["vapi"]),
            "Detection": {"oneOf": [
                {"type": "string", "enum": ["off"]},
                reference("Google"),
                reference("OpenAi"),
                reference("Twilio"),
                reference("Vapi"),
            ]},
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let Shape::Union(union) = shape_of(&shapes, "Detection")? else {
            eyre::bail!("`Detection` is a union");
        };
        let (tagged, kinds) = tagged_and_kinds(union);

        // One object arm per provider, each named by its own value of `provider`.
        let mut expected = Vec::new();
        for (name, tag) in [
            ("Google", "google"),
            ("OpenAi", "openai"),
            ("Twilio", "twilio"),
            ("Vapi", "vapi"),
        ] {
            expected.push((component_key(&shapes, name)?, Some(tag.to_owned())));
        }
        assert_eq!(tagged, expected);
        // The string is the one branch of another kind, and it reads as the string it lists.
        let [string] = kinds.as_slice() else {
            eyre::bail!("one branch of another kind: {kinds:?}");
        };
        assert_eq!(
            shapes.get(string),
            Some(&Shape::StringEnum(StringEnum::listed(vec![
                "off".to_owned()
            ])))
        );
        // Only this union reads the objects, so they keep their tag and the union carries it.
        let tag = union.tag.as_ref().ok_or_eyre("the union is tagged")?;
        assert_eq!(
            (tag.property.as_str(), tag.style),
            ("provider", TagStyle::Carried)
        );
        let Shape::Struct(google) = shape_of(&shapes, "Google")? else {
            eyre::bail!("`Google` is a struct");
        };
        assert!(google.fields.iter().any(|field| field.wire == "provider"));
    }

    /// A list beside objects that name themselves, as opensearch's geo shapes put an envelope's
    /// coordinates beside six tagged objects, reads a list as the list and an object by its tag.
    /// An arm may list several spellings of its name, as long as no two arms share one.
    #[test_util::test]
    fn a_list_beside_objects_whose_tags_list_several_spellings_reads_each_by_kind_then_tag() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Point": named_object("type", &["point", "Point"]),
            "Line": named_object("type", &["line"]),
            "Shapes": {"oneOf": [
                reference("Point"),
                {"type": "array", "items": {"type": "number"}},
                reference("Line"),
            ]},
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let Shape::Union(union) = shape_of(&shapes, "Shapes")? else {
            eyre::bail!("`Shapes` is a union");
        };
        let (tagged, kinds) = tagged_and_kinds(union);
        assert_eq!(
            tagged,
            [
                (component_key(&shapes, "Point")?, Some("point".to_owned())),
                (component_key(&shapes, "Line")?, Some("line".to_owned())),
            ]
        );
        // The other spelling names the point too, and the list is the branch of another kind.
        let aliases: Vec<&[String]> = union
            .variants
            .iter()
            .map(|variant| variant.aliases.as_slice())
            .collect();
        assert_eq!(aliases, [&["Point".to_owned()][..], &[][..]]);
        let [list] = kinds.as_slice() else {
            eyre::bail!("one branch of another kind: {kinds:?}");
        };
        assert!(matches!(shapes.get(list), Some(Shape::Array { .. })));
    }

    /// A fixed-position list beside objects that name themselves stays arbitrary JSON, because a
    /// tuple of 17 positions is past what its generated Rust can debug-print or deserialize.
    #[test_util::test]
    fn a_tuple_beside_objects_that_name_themselves_still_degrades() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let positions = vec![json!({"type": "string"}); 17];
        let (shapes, diagnostics) = shapes_admitting(with_schemas(json!({
            "Point": named_object("type", &["point"]),
            "Line": named_object("type", &["line"]),
            "Shapes": {"oneOf": [
                reference("Point"),
                {"type": "array", "prefixItems": positions, "items": false},
                reference("Line"),
            ]},
        })))?;
        assert_eq!(shape_of(&shapes, "Shapes")?, &Shape::Any);
        assert_eq!(
            reported_at(&diagnostics, BreakageClass::WildUnion),
            ["/components/schemas/Shapes"],
            "{diagnostics:?}"
        );
    }

    /// Beside a string, objects that share a spelling of their tag name no branch by it, and an
    /// earlier listed number takes the payloads of a later plain one, so each union still degrades.
    #[test_util::test]
    fn what_the_kind_and_tag_reading_cannot_settle_still_degrades() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Point": named_object("type", &["point", "shape"]),
            "Line": named_object("type", &["line", "shape"]),
            "Circle": named_object("type", &["circle"]),
            "Square": named_object("type", &["square"]),
            "Overlapping": {"oneOf": [
                {"type": "string"},
                reference("Point"),
                reference("Line"),
            ]},
            "Numbers": {"oneOf": [
                {"type": "integer", "enum": [1]},
                reference("Circle"),
                {"type": "integer"},
                reference("Square"),
            ]},
        })))?;
        assert_eq!(
            reported_at(&diagnostics, BreakageClass::WildUnion),
            [
                "/components/schemas/Numbers",
                "/components/schemas/Overlapping",
            ],
            "{diagnostics:?}"
        );
        for name in ["Overlapping", "Numbers"] {
            assert_eq!(shape_of(&shapes, name)?, &Shape::Any, "{name}");
        }
    }

    /// A closed object with one required member and no tag, as a requirement written as a
    /// built-in reference or a bare instruction is.
    fn tagless_object(member: &str, others: &[&str]) -> Value {
        let mut properties = serde_json::Map::new();
        for name in std::iter::once(member).chain(others.iter().copied()) {
            properties.insert(name.to_owned(), json!({"type": "string"}));
        }
        json!({
            "type": "object",
            "additionalProperties": false,
            "required": [member],
            "properties": properties,
        })
    }

    /// Requirements that name themselves in `kind` beside two closed ones without it, told apart
    /// by a required member of their own: a payload with a tag is the branch it names, and one
    /// without is tried against the closed branches, which are read first, in order.
    #[test_util::test]
    fn closed_objects_without_the_tag_beside_objects_that_name_themselves_are_read_first() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Builtin": tagless_object("builtin", &[]),
            "Instruction": tagless_object("instruction", &[]),
            "MaxAge": named_object("kind", &["max_age"]),
            "Text": named_object("kind", &["text"]),
            "Signed": named_object("kind", &["signed"]),
            "Requirement": {"oneOf": [
                reference("Builtin"),
                reference("Instruction"),
                reference("MaxAge"),
                reference("Text"),
                reference("Signed"),
            ]},
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let Shape::Union(union) = shape_of(&shapes, "Requirement")? else {
            eyre::bail!("`Requirement` is a union");
        };
        let (tagged, untagged) = tagged_and_kinds(union);

        // One arm per object that names itself, named by its own value of `kind`.
        let mut expected = Vec::new();
        for (name, tag) in [
            ("MaxAge", "max_age"),
            ("Text", "text"),
            ("Signed", "signed"),
        ] {
            expected.push((component_key(&shapes, name)?, Some(tag.to_owned())));
        }
        assert_eq!(tagged, expected);
        // The closed objects without the tag are tried in the order the document lists them.
        assert_eq!(
            untagged,
            [
                component_key(&shapes, "Builtin")?,
                component_key(&shapes, "Instruction")?,
            ]
        );
        // Only this union reads the objects, so they keep their tag and the union carries it.
        let tag = union.tag.as_ref().ok_or_eyre("the union is tagged")?;
        assert_eq!(
            (tag.property.as_str(), tag.style, tag.absent, tag.null),
            ("kind", TagStyle::Carried, None, None)
        );
    }

    /// Closed branches without the tag have to be told apart by a member one of them insists on
    /// and the other refuses, and every object that names itself has to require the one property
    /// that can name it, or the union degrades.
    ///
    /// Without such a member a value of one closed branch may write a payload the other reads,
    /// in whichever order the two are listed.
    /// A branch that is open, or declares the tag without listing its value, may read a payload
    /// with a tag.
    /// An object that leaves its tag out is a payload without one too, and where two properties
    /// would name the objects, nothing says which one does.
    #[test_util::test]
    fn branches_without_the_tag_that_could_read_one_payload_still_degrade() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let requirement = |first: &str, second: &str| {
            json!({"oneOf": [
                reference(first),
                reference(second),
                reference("MaxAge"),
                reference("Text"),
            ]})
        };
        let with = |mut schema: Value, edit: &dyn Fn(&mut serde_json::Map<String, Value>)| {
            if let Some(object) = schema.as_object_mut() {
                edit(object);
            }
            schema
        };
        let nullable = |member: &str| {
            json!({
                "type": "object",
                "additionalProperties": false,
                "required": [member],
                "properties": {member: {"type": ["string", "null"]}},
            })
        };
        let coded = |kind: &str, code: &str| {
            json!({
                "type": "object",
                "required": ["kind", "code"],
                "properties": {
                    "kind": {"type": "string", "enum": [kind]},
                    "code": {"type": "string", "enum": [code]},
                },
            })
        };
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Builtin": tagless_object("builtin", &["note"]),
            "Instruction": tagless_object("instruction", &[]),
            // Every payload of this one is a payload of the built-in reference too
            "Narrower": tagless_object("builtin", &[]),
            "Open": with(tagless_object("instruction", &[]), &|object| {
                object.remove("additionalProperties");
            }),
            "Declaring": tagless_object("instruction", &["kind"]),
            "NullableA": nullable("a"),
            "NullableB": nullable("b"),
            "MaxAge": named_object("kind", &["max_age"]),
            "Text": named_object("kind", &["text"]),
            "OptionalText": with(named_object("kind", &["text"]), &|object| {
                object.insert("required".to_owned(), json!([]));
            }),
            "CodedA": coded("a", "x"),
            "CodedB": coded("b", "y"),
            // The control, typed
            "Typed": requirement("Builtin", "Instruction"),
            "Overlapping": requirement("Builtin", "Narrower"),
            "Reversed": requirement("Narrower", "Builtin"),
            "Admitting": requirement("Builtin", "Open"),
            "Untagged": requirement("Builtin", "Declaring"),
            "Nullable": requirement("NullableA", "NullableB"),
            "Optional": {"oneOf": [
                reference("Instruction"),
                reference("MaxAge"),
                reference("OptionalText"),
            ]},
            "TwoTags": {"oneOf": [
                reference("Instruction"),
                reference("CodedA"),
                reference("CodedB"),
            ]},
        })))?;
        assert!(matches!(shape_of(&shapes, "Typed")?, Shape::Union(_)));
        let degraded = [
            "Admitting",
            "Nullable",
            "Optional",
            "Overlapping",
            "Reversed",
            "TwoTags",
            "Untagged",
        ];
        for name in degraded {
            assert_eq!(shape_of(&shapes, name)?, &Shape::Any, "{name}");
        }
        // Each is reported as a wild union, in one diagnostic that lists only the first few.
        let [wild] = diagnostics.as_slice() else {
            eyre::bail!("one diagnostic: {diagnostics:?}");
        };
        assert_eq!(wild.class(), BreakageClass::WildUnion);
        assert_eq!(
            wild.occurrences().get(),
            u32::try_from(degraded.len())?,
            "{wild:?}"
        );
    }

    /// A union flattened into an object that another union consumes its tag from stays arbitrary
    /// JSON, because that union settled on taking the tag without knowing this one reads it.
    #[test_util::test]
    fn a_union_beside_closed_objects_flattened_where_its_tag_is_taken_degrades() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let (shapes, _) = shapes_admitting(with_schemas(json!({
            "Builtin": tagless_object("builtin", &[]),
            "MaxAge": named_object("kind", &["max_age"]),
            "Text": named_object("kind", &["text"]),
            "Envelope": {
                "type": "object",
                "properties": {"meta": {"type": "string"}},
                "oneOf": [reference("Builtin"), reference("MaxAge"), reference("Text")],
            },
            "Other": {
                "type": "object",
                "required": ["other"],
                "properties": {"other": {"type": "string"}},
            },
            "Outer": {
                "oneOf": [reference("Envelope"), reference("Other")],
                "discriminator": {
                    "propertyName": "kind",
                    "mapping": {
                        "a": "#/components/schemas/Envelope",
                        "b": "#/components/schemas/Other",
                    },
                },
            },
        })))?;
        // The outer union takes `kind` before the envelope's union could read it.
        let Shape::Union(outer) = shape_of(&shapes, "Outer")? else {
            eyre::bail!("`Outer` is a union");
        };
        let tag = outer.tag.as_ref().ok_or_eyre("the outer union is tagged")?;
        assert_eq!(
            (tag.property.as_str(), tag.style),
            ("kind", TagStyle::Consumed)
        );
        let Shape::Struct(envelope) = shape_of(&shapes, "Envelope")? else {
            eyre::bail!("`Envelope` is a struct");
        };
        let Some(flattened) = &envelope.flattened else {
            eyre::bail!("the envelope's union is flattened: {envelope:?}");
        };
        assert_eq!(shapes.get(flattened), Some(&Shape::Any));
    }

    /// The reading by kind and then tag only steps in where shape and every other reading gave
    /// up, so a union told apart today keeps its variants in their order, untagged, and a
    /// declared family listed first, whose open arm reads every kind, still degrades.
    #[test_util::test]
    fn unions_told_apart_or_led_by_a_family_keep_their_reading() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Google": named_object("provider", &["google"]),
            "Vapi": named_object("provider", &["vapi"]),
            "Family": {
                "oneOf": [reference("Google"), reference("Vapi")],
                "discriminator": {"propertyName": "provider"},
            },
            "Told": {"oneOf": [
                {"type": "string"},
                {"type": "integer"},
                reference("Google"),
            ]},
            "StringFirst": {"oneOf": [{"type": "string"}, reference("Family")]},
            "FamilyFirst": {"oneOf": [reference("Family"), {"type": "string"}]},
        })))?;
        // Told apart by shape, in the order the document lists them.
        let Shape::Union(told) = shape_of(&shapes, "Told")? else {
            eyre::bail!("`Told` is a union");
        };
        assert_eq!(told.tag, None);
        assert_eq!(told.variants.len(), 3);
        assert_eq!(told.variants[2].shape, component_key(&shapes, "Google")?);
        // A string before the family is an untagged union whose second arm is the tagged family.
        let Shape::Union(string_first) = shape_of(&shapes, "StringFirst")? else {
            eyre::bail!("`StringFirst` is a union");
        };
        assert_eq!(string_first.tag, None);
        assert_eq!(
            string_first.variants[1].shape,
            component_key(&shapes, "Family")?
        );
        // The family first would take the string into its open arm.
        assert_eq!(shape_of(&shapes, "FamilyFirst")?, &Shape::Any);
        assert_eq!(
            reported_at(&diagnostics, BreakageClass::WildUnion),
            ["/components/schemas/FamilyFirst"],
            "{diagnostics:?}"
        );
    }

    /// A union beside other kinds is typed only over objects no settled union takes a member off,
    /// so the unions that do keep their reading and the union beside the other kinds degrades as
    /// it did.
    ///
    /// The pets lose `kind`, which a payload beside a string or a list would still carry, and serde
    /// would read `["cat"]` as the cat, an object holding nothing but its tag.
    /// The fish loses `water` to a union that tags by it, which the union tagging by `kind` does
    /// not even read.
    #[test_util::test]
    fn a_union_beside_other_kinds_over_objects_another_union_takes_from_degrades() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let named_water = |kind: &str, water: &str| {
            json!({
                "type": "object",
                "required": ["kind", "water"],
                "properties": {
                    "kind": {"type": "string", "enum": [kind]},
                    "water": {"type": "string", "enum": [water]},
                },
            })
        };
        let (shapes, diagnostics) = shapes_of(with_schemas(json!({
            "Cat": tag_only("cat"),
            "Dog": tag_only("dog"),
            "Pet": {
                "oneOf": [reference("Cat"), reference("Dog")],
                "discriminator": {"propertyName": "kind"},
            },
            "PetOrName": {"oneOf": [{"type": "string"}, reference("Cat"), reference("Dog")]},
            "PetOrList": {"oneOf": [
                reference("Cat"),
                reference("Dog"),
                {"type": "array", "items": {"type": "string"}},
            ]},
            // The fish and the trout share their `kind`, so their union consumes `water` instead.
            "Fish": named_water("fish", "salt"),
            "Trout": named_water("fish", "fresh"),
            "Bird": named_water("bird", "none"),
            "ByWater": {"oneOf": [reference("Fish"), reference("Trout")]},
            "FishOrName": {"oneOf": [{"type": "string"}, reference("Fish"), reference("Bird")]},
        })))?;
        for (name, property) in [("Pet", "kind"), ("ByWater", "water")] {
            let Shape::Union(union) = shape_of(&shapes, name)? else {
                eyre::bail!("`{name}` is a union");
            };
            assert_eq!(
                union
                    .tag
                    .as_ref()
                    .map(|tag| (tag.property.as_str(), tag.style)),
                Some((property, TagStyle::Consumed)),
                "{name}"
            );
        }
        for name in ["PetOrName", "PetOrList", "FishOrName"] {
            assert_eq!(shape_of(&shapes, name)?, &Shape::Any, "{name}");
        }
        assert_eq!(
            reported_at(&diagnostics, BreakageClass::WildUnion),
            [
                "/components/schemas/FishOrName",
                "/components/schemas/PetOrList",
                "/components/schemas/PetOrName",
            ],
            "{diagnostics:?}"
        );
    }

    /// An object that requires `kind` with one value and declares nothing else.
    fn tag_only(kind: &str) -> Value {
        json!({
            "type": "object",
            "required": ["kind"],
            "properties": {"kind": {"type": "string", "enum": [kind]}},
        })
    }

    /// What a union beside other kinds would newly reach cannot move another union's tag, because
    /// its branches of other kinds hold scalar data alone.
    /// A list of cats is a place the cat keeps `kind`, which the unions over the cats take off it,
    /// and a list of a union of its own would settle a tag nothing settled before.
    /// So the unions over the cats keep consuming the tag, and still say they both do, the hen
    /// keeps hers, and each union beside a list degrades as it did.
    #[test_util::test]
    fn what_a_union_beside_other_kinds_reaches_leaves_other_tags_alone() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let named = |kind: &str| named_object("kind", &[kind]);
        let (shapes, diagnostics) = shapes_admitting(with_schemas(json!({
            "Cat": named("cat"),
            "Dog": named("dog"),
            "Pet": {
                "oneOf": [reference("Cat"), reference("Dog")],
                "discriminator": {"propertyName": "kind"},
            },
            "Animal": {
                "oneOf": [reference("Cat"), reference("Dog")],
                "discriminator": {"propertyName": "kind"},
            },
            "PetOrList": {"oneOf": [
                reference("Cat"),
                reference("Dog"),
                {"type": "array", "items": reference("Cat")},
            ]},
            "Bird": named("bird"),
            "Fish": named("fish"),
            "BirdOrCats": {"oneOf": [
                reference("Bird"),
                reference("Fish"),
                {"type": "array", "items": reference("Cat")},
            ]},
            "Hen": named("hen"),
            "Duck": named("duck"),
            "BirdOrFlock": {"oneOf": [
                reference("Bird"),
                reference("Fish"),
                {"type": "array", "items": {"oneOf": [reference("Hen"), reference("Duck")]}},
            ]},
        })))?;
        for name in ["Pet", "Animal"] {
            let Shape::Union(union) = shape_of(&shapes, name)? else {
                eyre::bail!("`{name}` is a union");
            };
            assert_eq!(
                union.tag.as_ref().map(|tag| tag.style),
                Some(TagStyle::Consumed),
                "{name}"
            );
        }
        let Shape::Struct(cat) = shape_of(&shapes, "Cat")? else {
            eyre::bail!("`Cat` is a struct");
        };
        assert!(cat.fields.iter().all(|field| field.wire != "kind"));
        assert!(
            !reported_at(&diagnostics, BreakageClass::MultiParentDiscriminator).is_empty(),
            "{diagnostics:?}"
        );
        let Shape::Struct(hen) = shape_of(&shapes, "Hen")? else {
            eyre::bail!("`Hen` is a struct");
        };
        assert!(hen.fields.iter().any(|field| field.wire == "kind"));
        for name in ["PetOrList", "BirdOrCats", "BirdOrFlock"] {
            assert_eq!(shape_of(&shapes, name)?, &Shape::Any, "{name}");
        }
        assert_eq!(
            reported_at(&diagnostics, BreakageClass::WildUnion),
            [
                "/components/schemas/BirdOrCats",
                "/components/schemas/BirdOrFlock",
                "/components/schemas/PetOrList",
            ],
            "{diagnostics:?}"
        );
    }

    /// A union beside other kinds stays arbitrary JSON where typing it would change how anything
    /// else reads it: over an object with a union flattened into it, or beside members its objects
    /// would drop.
    #[test_util::test]
    fn a_union_beside_other_kinds_that_would_change_another_reading_degrades() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let detection = |members: Value| {
            let mut union = json!({"oneOf": [
                {"type": "string", "enum": ["off"]},
                reference("Google"),
                reference("Vapi"),
            ]});
            if let (Some(union), Value::Object(members)) = (union.as_object_mut(), members) {
                union.extend(members);
            }
            union
        };
        let (shapes, diagnostics) = shapes_admitting(with_schemas(json!({
            "Google": named_object("provider", &["google"]),
            "Vapi": named_object("provider", &["vapi"]),
            // The control, typed
            "Detection": detection(json!({})),
            // A member beside the union its objects do not declare
            "Described": detection(json!({"properties": {"note": {"type": "string"}}})),
            // An object with a union flattened beside its members
            "Mixed": {
                "type": "object",
                "required": ["provider"],
                "properties": {"provider": {"type": "string", "enum": ["mixed"]}},
                "anyOf": [
                    {"type": "object", "required": ["a"], "properties": {"a": {"type": "string"}}},
                    {"type": "object", "required": ["b"], "properties": {"b": {"type": "string"}}},
                ],
            },
            "Flattening": {"oneOf": [
                {"type": "string", "enum": ["off"]},
                reference("Google"),
                reference("Mixed"),
            ]},
        })))?;
        assert!(matches!(shape_of(&shapes, "Detection")?, Shape::Union(_)));
        for name in ["Described", "Flattening"] {
            assert_eq!(shape_of(&shapes, name)?, &Shape::Any, "{name}");
        }
        assert_eq!(
            reported_at(&diagnostics, BreakageClass::WildUnion),
            [
                "/components/schemas/Described",
                "/components/schemas/Flattening",
            ],
            "{diagnostics:?}"
        );
        assert!(
            reported_at(&diagnostics, BreakageClass::UnsupportedConstruct).is_empty(),
            "{diagnostics:?}"
        );
    }

    /// Which unions beside other kinds are typed does not turn on the order they are classified
    /// in: two over the same objects, listed either way round, are both typed, each the same.
    #[test_util::test]
    fn unions_beside_other_kinds_are_admitted_whatever_their_order() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let detection =
            |other: Value| json!({"oneOf": [other, reference("Google"), reference("Vapi")]});
        let schemas = |first: &str, second: &str| {
            let mut schemas = serde_json::Map::new();
            schemas.insert("Google".to_owned(), named_object("provider", &["google"]));
            schemas.insert("Vapi".to_owned(), named_object("provider", &["vapi"]));
            schemas.insert(first.to_owned(), detection(json!({"type": "string"})));
            schemas.insert(
                second.to_owned(),
                detection(json!({"type": "array", "items": {"type": "integer"}})),
            );
            Value::Object(schemas)
        };
        let (forward, forward_diagnostics) = shapes_admitting(with_schemas(schemas("Aa", "Bb")))?;
        let (backward, backward_diagnostics) = shapes_admitting(with_schemas(schemas("Bb", "Aa")))?;
        assert!(forward_diagnostics.is_empty(), "{forward_diagnostics:?}");
        assert!(backward_diagnostics.is_empty(), "{backward_diagnostics:?}");
        for name in ["Aa", "Bb"] {
            assert!(
                matches!(shape_of(&forward, name)?, Shape::Union(_)),
                "{name}"
            );
            assert!(
                matches!(shape_of(&backward, name)?, Shape::Union(_)),
                "{name}"
            );
        }
        let tags = |shapes: &Shapes, name: &str| -> eyre::Result<Option<Tag>> {
            let Shape::Union(union) = shape_of(shapes, name)? else {
                eyre::bail!("`{name}` is a union");
            };
            Ok(union.tag.clone().map(|tag| Tag {
                kinds: Vec::new(),
                ..tag
            }))
        };
        assert_eq!(tags(&forward, "Aa")?, tags(&backward, "Bb")?);
        assert_eq!(tags(&forward, "Bb")?, tags(&backward, "Aa")?);
    }

    /// [`shapes_of`], checking first that admitting the unions beside other kinds changes nothing
    /// but them ([`installs_only_what_it_admits`]).
    fn shapes_admitting(document: Value) -> eyre::Result<(Shapes, Vec<Diagnostic>)> {
        let mut ctx = Ctx::new();
        let normalized = normalize::normalize(document, &mut ctx)?;
        let parsed = doc_parse::document(normalized, &mut ctx);
        let resolved = resolve::resolve(parsed, &mut ctx);
        installs_only_what_it_admits(&resolved)?;
        let shapes = classify(&resolved, IntegerWidth::Wide, &mut ctx);
        Ok((shapes, ctx.into_diagnostics()))
    }

    /// Install what admission decided for `resolved`, check that it changed no shape
    /// classification found but each admitted union's arbitrary JSON, and that it added exactly
    /// the shapes those unions' branches of other kinds reach, and return the admitted unions.
    fn installs_only_what_it_admits(
        resolved: &ResolvedDocument,
    ) -> eyre::Result<BTreeSet<ShapeKey>> {
        let integers = IntegerWidth::Wide;
        let mut discovered = super::discover(resolved, integers);
        let settlement = super::discriminate::settle(&discovered.shapes);
        let admission = super::admit::admit(resolved, &discovered, &settlement, integers);
        let admitted: BTreeSet<ShapeKey> = admission.unions.keys().cloned().collect();
        let before = discovered.shapes.by_key.clone();
        discovered.install(resolved, admission);
        let after = &discovered.shapes.by_key;

        let mut queue = Vec::new();
        for (key, shape) in &before {
            let installed = after.get(key).ok_or_eyre("installing drops no shape")?;
            if !admitted.contains(key) {
                assert_eq!(installed, shape, "{key:?}");
                continue;
            }
            // Only the arbitrary JSON is typed.
            assert_eq!(shape, &Shape::Any, "{key:?}");
            let Shape::Union(union) = installed else {
                eyre::bail!("an admitted union is typed: {installed:?}");
            };
            queue.extend(union.tag.iter().flat_map(|tag| &tag.kinds).cloned());
        }
        // What the branches of other kinds reach that classification did not.
        let mut reached = BTreeSet::new();
        while let Some(key) = queue.pop() {
            if before.contains_key(&key) || !reached.insert(key.clone()) {
                continue;
            }
            let shape = after.get(&key).ok_or_eyre("a reached shape is installed")?;
            super::children(shape, &mut queue);
        }
        let added: BTreeSet<ShapeKey> = after
            .keys()
            .filter(|key| !before.contains_key(*key))
            .cloned()
            .collect();
        assert_eq!(added, reached);
        Ok(admitted)
    }

    /// A union beside other kinds stays arbitrary JSON where settling read a variant's tag
    /// declaration through it, however many `Option`s and aliases stand between, while one
    /// nothing reads so is typed, and the union reading the tag settles as it does without it.
    #[test_util::test]
    fn a_union_beside_other_kinds_a_tag_declaration_reads_through_degrades() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let detection = || {
            json!({"oneOf": [
                {"type": "string", "enum": ["off"]},
                reference("Google"),
                reference("Vapi"),
            ]})
        };
        let schemas = |label: Value| {
            with_schemas(json!({
                "Google": named_object("provider", &["google"]),
                "Vapi": named_object("provider", &["vapi"]),
                "Control": detection(),
                "Label": label,
                "Labelled": {
                    "type": "object",
                    "required": ["label"],
                    "properties": {"label": reference("Label"), "a": {"type": "string"}},
                },
                "Marked": {
                    "type": "object",
                    "required": ["label"],
                    "properties": {"label": {"type": "string"}, "b": {"type": "string"}},
                },
                // Nullable twice over: by its `type` and by a branch
                "Either": {
                    "type": ["object", "null"],
                    "oneOf": [reference("Labelled"), reference("Marked"), {"type": "null"}],
                    "discriminator": {"propertyName": "label"},
                },
                "Detection": detection(),
            }))
        };
        // The tag declared as `Detection` through a nullable alias, against the same tag declared
        // as arbitrary JSON.
        let (shapes, diagnostics) = shapes_admitting(schemas(
            json!({"anyOf": [reference("Detection"), {"type": "null"}]}),
        ))?;
        let (baseline, _) = shapes_of(schemas(json!({})))?;
        assert_eq!(shape_of(&shapes, "Detection")?, &Shape::Any);
        assert!(matches!(shape_of(&shapes, "Control")?, Shape::Union(_)));
        // How `Either` reads its tag and what its variants keep, by name.
        let reading = |shapes: &Shapes| -> eyre::Result<_> {
            let Shape::Union(either) = payload_of(shapes, "Either")? else {
                eyre::bail!("`Either` is a union");
            };
            let tag = either.tag.as_ref().ok_or_eyre("`Either` is tagged")?;
            let mut members = Vec::new();
            for name in ["Labelled", "Marked"] {
                let Shape::Struct(variant) = shape_of(shapes, name)? else {
                    eyre::bail!("`{name}` is a struct");
                };
                let wires: Vec<String> = variant.fields.iter().map(|f| f.wire.clone()).collect();
                members.push(wires);
            }
            let tags: Vec<Option<String>> = either.variants.iter().map(|v| v.tag.clone()).collect();
            Ok((tag.property.clone(), tag.style, tags, members))
        };
        assert_eq!(reading(&shapes)?, reading(&baseline)?);
        assert_eq!(reading(&shapes)?.1, TagStyle::Consumed);
        assert_eq!(
            reported_at(&diagnostics, BreakageClass::WildUnion),
            ["/components/schemas/Detection"],
            "{diagnostics:?}"
        );
    }

    /// A union beside other kinds that is nullable both by its `type` and by a branch is typed
    /// inside the one `Option` it is.
    #[test_util::test]
    fn a_union_beside_other_kinds_typed_keeps_the_option_around_it() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let (shapes, diagnostics) = shapes_admitting(with_schemas(json!({
            "Google": named_object("provider", &["google"]),
            "Vapi": named_object("provider", &["vapi"]),
            "Detection": {
                "type": ["string", "object", "null"],
                "oneOf": [
                    {"type": "string", "enum": ["off"]},
                    reference("Google"),
                    reference("Vapi"),
                    {"type": "null"},
                ],
            },
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert!(matches!(payload_of(&shapes, "Detection")?, Shape::Union(_)));
    }

    /// A bundle whose roots reach a string only through a union beside other kinds adds it when
    /// the union is typed, under the name the bundle gives it.
    #[test_util::test]
    fn a_bundle_adds_the_string_only_a_typed_union_reaches_under_its_own_name() {
        let reference = |name: &str| json!({"$ref": format!("#/definitions/{name}")});
        let bundle = json!({
            "$schema": "http://json-schema.org/draft-07/schema#",
            "definitions": {
                "Off": {"type": "string", "enum": ["off"]},
                "Google": named_object("provider", &["google"]),
                "Vapi": named_object("provider", &["vapi"]),
                "Detection": {"oneOf": [reference("Off"), reference("Google"), reference("Vapi")]},
                "Holder": {
                    "type": "object",
                    "properties": {
                        "detection": reference("Detection"),
                        "google": reference("Google"),
                        "vapi": reference("Vapi"),
                    },
                },
            },
        });
        let input = crate::SchemaInput {
            namespaces: vec!["/definitions".to_owned()],
            roots: vec![crate::SchemaRoot {
                name: "Holder".to_owned(),
                direction: crate::doc::Direction::Sent,
            }],
        };
        let mut ctx = Ctx::new();
        let parsed = crate::bundle::read(bundle, &input, &mut ctx)?;
        let resolved = resolve::resolve(parsed, &mut ctx);
        assert_eq!(installs_only_what_it_admits(&resolved)?.len(), 1);
        let shapes = classify(&resolved, IntegerWidth::Wide, &mut ctx);
        let off = component_key(&shapes, "Off")?;
        assert!(
            matches!(shapes.get(&off), Some(Shape::StringEnum(_))),
            "{:?}",
            shapes.get(&off)
        );
    }

    /// The address of a composed schema is where it is written, whatever the definitions compose that
    /// nothing selected reaches.
    #[test_util::test]
    fn a_composed_schema_of_a_bundle_has_the_address_of_the_one_on_its_wire() {
        let both = json!({"allOf": [
            {"$ref": "#/definitions/Record"},
            {"$ref": "#/definitions/Metadata"},
        ]});
        let defined = "/definitions/Live/$defs/Entry";
        for (entry, at) in [
            (both.clone(), "/definitions/Live/properties/entry"),
            (json!({"$ref": format!("#{defined}")}), defined),
        ] {
            let bundle = json!({
                "$schema": "http://json-schema.org/draft-07/schema#",
                "definitions": {
                    "Archive": {"type": "object", "properties": {"entry": both}},
                    "Live": {
                        "type": "object",
                        "properties": {"entry": entry},
                        "$defs": {"Entry": both},
                    },
                    "Metadata": {"type": "object", "properties": {"revision": {"type": "integer"}}},
                    "Record": {"type": "object", "properties": {"id": {"type": "string"}}},
                },
            });
            let input = crate::SchemaInput {
                namespaces: vec!["/definitions".to_owned()],
                roots: vec![crate::SchemaRoot {
                    name: "Live".to_owned(),
                    direction: crate::doc::Direction::Sent,
                }],
            };
            let mut ctx = Ctx::new();
            let parsed = crate::bundle::read(bundle, &input, &mut ctx)?;
            let resolved = resolve::resolve(parsed, &mut ctx);
            let shapes = classify(&resolved, IntegerWidth::Wide, &mut ctx);
            let Shape::Struct(live) = shape_of(&shapes, "Live")? else {
                eyre::bail!("`Live` is a struct");
            };
            let address = shapes
                .address(&live.fields[0].shape)
                .map(ToString::to_string);
            assert_eq!(address.as_deref(), Some(at));
        }
    }

    /// A bundle whose root reaches a nullable type only as a variant names what the variant is.
    #[test_util::test]
    fn a_bundle_names_a_nullable_type_only_a_variant_reaches() {
        let bundle = json!({
            "$schema": "http://json-schema.org/draft-07/schema#",
            "definitions": {
                "Code": {"type": ["string", "null"]},
                "Choice": {"anyOf": [{"$ref": "#/definitions/Code"}, {"type": "boolean"}]},
            },
        });
        let input = crate::SchemaInput {
            namespaces: vec!["/definitions".to_owned()],
            roots: vec![crate::SchemaRoot {
                name: "Choice".to_owned(),
                direction: crate::doc::Direction::Sent,
            }],
        };
        let mut ctx = Ctx::new();
        let parsed = crate::bundle::read(bundle, &input, &mut ctx)?;
        let resolved = resolve::resolve(parsed, &mut ctx);
        let shapes = classify(&resolved, IntegerWidth::Wide, &mut ctx);
        let code = component_key(&shapes, "Code")?;
        assert_eq!(shapes.get(&code), Some(&Shape::Scalar(Scalar::String)));
    }

    /// Scalar data two typed unions share is classified and reported once, and scalar data only a
    /// union that stays arbitrary JSON reaches is neither added nor reported.
    #[test_util::test]
    fn scalar_data_typed_unions_reach_is_reported_once_and_a_rejected_ones_never() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let detection =
            |other: Value| json!({"oneOf": [other, reference("Google"), reference("Vapi")]});
        let (shapes, diagnostics) = shapes_admitting(with_schemas(json!({
            "Google": named_object("provider", &["google"]),
            "Vapi": named_object("provider", &["vapi"]),
            // Only the unions reach the integer, which the second takes from the first.
            "First": detection(json!({"type": "integer", "minimum": 3})),
            "Second": detection(json!({
                "type": "array",
                "items": {"$ref": "#/components/schemas/First/oneOf/0"},
            })),
            // A list of objects is not scalar data, so the union stays arbitrary JSON however its
            // integer reads.
            "Rejected": {"oneOf": [
                {"type": "integer", "minimum": 5},
                {"type": "array", "items": {"type": "object", "properties": {"a": {"type": "string"}}}},
                reference("Google"),
                reference("Vapi"),
            ]},
        })))?;
        for name in ["First", "Second"] {
            assert!(
                matches!(shape_of(&shapes, name)?, Shape::Union(_)),
                "{name}"
            );
        }
        assert_eq!(shape_of(&shapes, "Rejected")?, &Shape::Any);
        let restricted: Vec<(String, u32)> = diagnostics
            .iter()
            .filter(|found| found.class() == BreakageClass::UnsupportedConstruct)
            .map(|found| (found.location().to_string(), found.occurrences().get()))
            .collect();
        assert_eq!(
            restricted,
            [("/components/schemas/First/oneOf/0".to_owned(), 1)],
            "{diagnostics:?}"
        );
    }

    /// Where a typed union would report the finding unions that stay arbitrary JSON report, the
    /// finding holds only the ones that stay, in the order they are classified (the work list's,
    /// last listed first), and an acceptance of the typed one matches nothing.
    #[test_util::test]
    fn a_typed_union_leaves_no_trace_in_the_finding_it_shares_with_those_that_stay() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        // Members beside the union that its objects do not declare keep it arbitrary JSON.
        let detection = |beside: bool| {
            let mut union = json!({"oneOf": [
                {"type": "string", "enum": ["off"]},
                reference("Google"),
                reference("Vapi"),
            ]});
            if beside && let Some(union) = union.as_object_mut() {
                union.insert("properties".to_owned(), json!({"note": {"type": "string"}}));
            }
            union
        };
        let document = with_schemas(json!({
            "Google": named_object("provider", &["google"]),
            "Vapi": named_object("provider", &["vapi"]),
            "Aa": detection(true),
            "Bb": detection(false),
            "Cc": detection(true),
            "Dd": detection(true),
        }));
        let accepted = |name: &str| -> eyre::Result<crate::diag::Accepted> {
            Ok(crate::diag::Accepted {
                class: BreakageClass::WildUnion,
                action: crate::diag::Action::Degrade,
                at: crate::diag::JsonPointer::parse(&format!("/components/schemas/{name}"))
                    .ok_or_eyre("a pointer")?,
            })
        };
        let mut ctx = Ctx::new().accepting([accepted("Bb")?, accepted("Dd")?]);
        let normalized = normalize::normalize(document, &mut ctx)?;
        let parsed = doc_parse::document(normalized, &mut ctx);
        let resolved = resolve::resolve(parsed, &mut ctx);
        let shapes = classify(&resolved, IntegerWidth::Wide, &mut ctx);
        assert!(matches!(shape_of(&shapes, "Bb")?, Shape::Union(_)));
        assert_eq!(ctx.unmatched_accepts().collect::<Vec<_>>(), [0]);
        let found: Vec<(String, Vec<String>, u32, bool)> = ctx
            .into_diagnostics()
            .iter()
            .filter(|found| found.class() == BreakageClass::WildUnion)
            .map(|found| {
                (
                    found.location().to_string(),
                    found.related().iter().map(ToString::to_string).collect(),
                    found.occurrences().get(),
                    found.accepted(),
                )
            })
            .collect();
        assert_eq!(
            found,
            [
                ("/components/schemas/Dd".to_owned(), vec![], 1, true),
                (
                    "/components/schemas/Cc".to_owned(),
                    vec!["/components/schemas/Aa".to_owned()],
                    2,
                    false
                ),
            ]
        );
    }

    /// A typed union reaching objects classification reached before it leaves the order of their
    /// findings alone: a finding they share with another type keeps the location it was first
    /// reported at.
    #[test_util::test]
    fn a_typed_union_keeps_where_its_objects_findings_were_first_reported() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let counted = |provider: &str| {
            json!({
                "type": "object",
                "required": ["provider"],
                "properties": {
                    "provider": {"type": "string", "enum": [provider]},
                    "count": {"type": "integer", "minimum": 3},
                },
            })
        };
        let schemas = json!({
            "Google": counted("google"),
            "Vapi": counted("vapi"),
            // Classified first and listing its objects the other way round, so it reaches them in
            // the other order.
            "Voicemail": {"oneOf": [
                {"type": "string", "enum": ["off"]},
                reference("Vapi"),
                reference("Google"),
            ]},
        });
        let (shapes, diagnostics) = shapes_admitting(with_schemas(schemas.clone()))?;
        assert!(matches!(shape_of(&shapes, "Voicemail")?, Shape::Union(_)));
        // The same document with the union left out reports the finding the same way.
        let mut without = schemas;
        if let Some(schemas) = without.as_object_mut() {
            schemas.remove("Voicemail");
        }
        let (_, baseline) = shapes_of(with_schemas(without))?;
        let restricted = |diagnostics: &[Diagnostic]| -> Vec<(String, Vec<String>)> {
            diagnostics
                .iter()
                .filter(|found| found.class() == BreakageClass::UnsupportedConstruct)
                .map(|found| {
                    (
                        found.location().to_string(),
                        found.related().iter().map(ToString::to_string).collect(),
                    )
                })
                .collect()
        };
        assert_eq!(restricted(&diagnostics), restricted(&baseline));
        assert_eq!(
            restricted(&diagnostics),
            [(
                "/components/schemas/Vapi/properties/count".to_owned(),
                vec!["/components/schemas/Google/properties/count".to_owned()]
            )]
        );
    }
}

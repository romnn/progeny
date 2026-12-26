//! The example payloads a document carries, and what the generated types must do with them.
//!
//! Every gate before this one asks a question about *source*: does it generate, does it compile,
//! does the model hold what the document said. None of them runs serde against data, which is
//! exactly the class of defect stage 4's review found five of — code that generates, compiles,
//! round-trips and snapshots green, and is wrong only about payloads.
//!
//! **The comparison is against the original payload, never against a second round of the type's
//! own output.** A member the type drops uniformly survives an idempotence check forever, because
//! the second round drops it too. So this hands the harness both the payload as written and what
//! the document says a faithful round trip keeps, and the generated test compares against the
//! second.
//!
//! What "the document says it keeps" means, precisely: the payload restricted to the members the
//! *shape* declares. A member the schema never named is not carried by the generated type and its
//! absence afterwards is correct, not a loss. Computing that from the shape rather than from the
//! rendering is what makes the test a test — it is the type layer's claim about what it carries,
//! checked against what the emitted Rust actually carries.

use std::collections::BTreeSet;

use serde_json::{Map, Value};

use super::{ApiModel, BodyContract};
use crate::contract::{
    Capture, ContractKind, Contracts, FieldContract, Presence, SkipRule, TypeContract, TypeIndex,
    TypeRef,
};
use crate::diag::JsonPointer;
use crate::doc::{MaybeRef, MediaType};
use crate::resolve::ResolvedDocument;
use crate::schema::SchemaId;
use crate::shape::{
    Extra, Format, Keyed, Shape, ShapeKey, ShapeRef, Shapes, Tag, TagStyle, Trail, Union,
};

/// One example payload, and what a faithful round trip through the generated type must produce.
#[derive(Debug, Clone)]
pub(crate) struct Payload {
    /// Where the example was written.
    pub(crate) location: String,
    /// The generated type the payload deserializes into.
    pub(crate) type_name: String,
    /// Whether the type lives in `types::read` rather than at the root of `types`.
    pub(crate) read: bool,
    /// The payload exactly as the document wrote it.
    pub(crate) original: Value,
    /// The payload restricted to what the document declares — what serializing back must produce.
    pub(crate) expected: Value,
    /// Whether the document's own example contradicts its own schema.
    ///
    /// 19 corpus documents carry such examples. A harness with no verdict for them reports 19
    /// failures that are findings about the vendor, not about progeny.
    pub(crate) vendor_defect: bool,
    /// The strings the expectation reached through a format, in the order the walk met them.
    pub(crate) formatted: Vec<Formatted>,
}

/// A string the expectation reached through a format, which the generated type may spell
/// differently: an IPv6 address compressed, a UUID in lower case, a date-time in UTC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Formatted {
    /// Where the string sits, as a JSON Pointer into the payload.
    pub(crate) at: String,
    pub(crate) format: Format,
}

/// Where a walk building an expectation is in the payload, and the formatted strings it has met.
#[derive(Debug, Default)]
struct Leaves {
    at: JsonPointer,
    formatted: Vec<Formatted>,
}

impl Leaves {
    /// Runs `walk` on the member or element `token` of the value at hand.
    fn inside<R>(&mut self, token: impl Into<String>, walk: impl FnOnce(&mut Self) -> R) -> R {
        self.at.push(token);
        let result = walk(self);
        self.at.pop();
        result
    }

    /// Records that the value at hand is a string of `format`.
    fn record(&mut self, format: Format) {
        self.formatted.push(Formatted {
            at: self.at.to_string(),
            format,
        });
    }
}

/// Why a position contributed no payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Skipped {
    /// The position's type is arbitrary JSON, so a round trip through it asserts nothing.
    Opaque,
    /// The type is spelled at the use site rather than named, so a test cannot name it either.
    Unnamed,
    /// The type keeps members the schema does not declare, so "what a faithful round trip keeps"
    /// is not the pruned payload and this cannot say what it is.
    Captures,
}

/// Every example payload the API surface carries, with the skipped positions counted.
pub(crate) fn collect(
    resolved: &ResolvedDocument,
    shapes: &Shapes,
    contracts: &Contracts,
    model: &ApiModel,
) -> (Vec<Payload>, Vec<Skipped>) {
    let mut found = Vec::new();
    let mut skipped = Vec::new();
    let collector = Collect {
        resolved,
        shapes,
        contracts,
    };

    for operation in model.operations() {
        let at = &operation.origin;
        // Every body that has a type, not only the JSON one. A multipart body's example is an
        // object describing its parts and deserializes into the same generated struct, so leaving
        // it out was coverage the gate could have had for nothing.
        if operation.body.as_ref().and_then(BodyContract::ty).is_some() {
            collector.position(
                &at.child("requestBody"),
                request_content(resolved, operation),
                false,
                &mut found,
                &mut skipped,
            );
        }
        let responses = at.child("responses");
        for (status, content) in response_content(resolved, operation) {
            collector.position(
                &responses.child(status),
                content,
                true,
                &mut found,
                &mut skipped,
            );
        }
    }
    (found, skipped)
}

fn request_content<'a>(
    resolved: &'a ResolvedDocument,
    operation: &super::OperationContract,
) -> Vec<(&'a String, &'a MediaType)> {
    // Re-read from the document rather than from the contract: the contract holds the type, and
    // the examples live beside the schema that produced it.
    let Some(node) =
        document_operation(resolved, operation).and_then(|op| op.request_body.as_ref())
    else {
        return Vec::new();
    };
    let Some(body) = resolved.item(node) else {
        return Vec::new();
    };
    body.content.iter().flatten().collect()
}

fn response_content<'a>(
    resolved: &'a ResolvedDocument,
    operation: &super::OperationContract,
) -> Vec<(&'a str, Vec<(&'a String, &'a MediaType)>)> {
    let Some(responses) =
        document_operation(resolved, operation).and_then(|op| op.responses.as_ref())
    else {
        return Vec::new();
    };
    responses
        .statuses
        .iter()
        .filter_map(|(status, node)| {
            let response = resolved.item(node)?;
            Some((
                status.as_str(),
                response.content.iter().flatten().collect::<Vec<_>>(),
            ))
        })
        .collect()
}

/// The document node an operation contract came from.
///
/// The contract's origin is a JSON pointer of the form `/paths/<route>/<method>`, which is exactly
/// enough to find it again — and re-finding it is cheaper than carrying a borrow of the document
/// through the whole API model for the sake of one harness.
fn document_operation<'a>(
    resolved: &'a ResolvedDocument,
    operation: &super::OperationContract,
) -> Option<&'a crate::doc::Operation> {
    let (route, method) = match operation.origin.tokens() {
        [paths, route, method] if paths == "paths" => (route, method),
        _ => return None,
    };
    let item = resolved.document().paths.as_ref()?.items.get(route)?;
    let item = resolved.item(item)?;
    item.operations()
        .find_map(|(name, operation)| (name.slug() == method).then_some(operation))
}

struct Collect<'a> {
    resolved: &'a ResolvedDocument,
    shapes: &'a Shapes,
    contracts: &'a Contracts,
}

/// The type a position decodes into.
struct Named {
    type_name: String,
    /// The shape the position classified as, which the payload is pruned under.
    key: ShapeKey,
    /// Whether it is a read form, which keeps every member the payload carried.
    lenient: bool,
}

impl Collect<'_> {
    /// The payloads at one position: a request body's, or — `response` — a response arm's.
    ///
    /// A response decodes into the read form of its type, and a read form keeps every member
    /// the payload carried and writes it back, so what it must reproduce is the payload exactly
    /// as written rather than pruned to the declaration.
    fn position(
        &self,
        at: &JsonPointer,
        content: Vec<(&String, &MediaType)>,
        response: bool,
        found: &mut Vec<Payload>,
        skipped: &mut Vec<Skipped>,
    ) {
        for (media_type, entry) in content {
            let Some(id) = entry.schema else {
                continue;
            };
            let examples = examples_of(at, media_type, entry);
            if examples.is_empty() {
                continue;
            }
            let Named {
                type_name,
                key,
                lenient,
            } = match self.named(id, response) {
                Ok(named) => named,
                Err(reason) => {
                    skipped.extend(std::iter::repeat_n(reason, examples.len()));
                    continue;
                }
            };
            for (location, original) in examples {
                let mut leaves = Leaves::default();
                let Some(expected) =
                    self.through(&original, &ShapeRef::Key(key.clone()), lenient, &mut leaves)
                else {
                    skipped.push(Skipped::Captures);
                    continue;
                };
                found.push(Payload {
                    // Asked per example rather than read back out of the diagnostics, which
                    // aggregate and cap their locations.
                    vendor_defect: super::examples::contradiction(
                        self.resolved,
                        self.shapes,
                        id,
                        &original,
                    )
                    .is_some(),
                    location,
                    type_name: type_name.clone(),
                    read: lenient,
                    original,
                    expected,
                    formatted: leaves.formatted,
                });
            }
        }
    }

    /// The generated type a schema became, when it is one a test can name.
    ///
    /// At a response position that is the type's read form, which lives in `read` when it is
    /// lenient.
    fn named(&self, id: SchemaId, response: bool) -> Result<Named, Skipped> {
        let key = crate::shape::key_of(self.resolved, id);
        if self.shapes.get(&key).is_none() {
            return Err(Skipped::Unnamed);
        }
        let ty = self.contracts.type_of(&key).ok_or(Skipped::Opaque)?;
        let ty = if response {
            self.contracts.read_form(ty)
        } else {
            ty.clone()
        };
        match ty {
            TypeRef::Named(index) => {
                let contract = self.contracts.get(index).ok_or(Skipped::Unnamed)?;
                Ok(Named {
                    type_name: contract.rust_name().as_str().to_owned(),
                    key,
                    lenient: contract.form().is_lenient(),
                })
            }
            TypeRef::Value => Err(Skipped::Opaque),
            _ => Err(Skipped::Unnamed),
        }
    }

    /// The payload restricted to what the shape declares, or nothing when the type keeps more.
    ///
    /// `lenient` says the payload decodes into a read form, which keeps what the description
    /// does not declare and makes every member optional; the rules differ at exactly those two
    /// points and nowhere else.
    ///
    /// Every shape is listed by name, and there is no wildcard arm: adding a shape should not
    /// compile until somebody has said what pruning a payload against it means, and a wildcard
    /// would quietly absorb the next one.
    fn prune(
        &self,
        value: &Value,
        shape: &Shape,
        lenient: bool,
        trail: &mut Trail,
        leaves: &mut Leaves,
    ) -> Option<Value> {
        match shape {
            Shape::Struct(structure) => {
                self.prune_struct(value, structure, None, lenient, trail, leaves)
            }
            Shape::Map { value: element } => {
                let members = value.as_object()?;
                let mut out = Map::new();
                for (key, member) in members {
                    let pruned = match element {
                        Some(element) => leaves.inside(key.clone(), |leaves| {
                            self.through(member, element, lenient, leaves)
                        })?,
                        None => member.clone(),
                    };
                    out.insert(key.clone(), pruned);
                }
                Some(Value::Object(out))
            }
            Shape::Array { item } => {
                let items = value.as_array()?;
                let mut out = Vec::with_capacity(items.len());
                for (index, element) in items.iter().enumerate() {
                    out.push(match item {
                        Some(item) => leaves.inside(index.to_string(), |leaves| {
                            self.through(element, item, lenient, leaves)
                        })?,
                        None => element.clone(),
                    });
                }
                Some(Value::Array(out))
            }
            Shape::FixedArray { item, .. } => {
                let items = value.as_array()?;
                let mut out = Vec::with_capacity(items.len());
                for (index, element) in items.iter().enumerate() {
                    out.push(leaves.inside(index.to_string(), |leaves| {
                        self.through(element, item, lenient, leaves)
                    })?);
                }
                Some(Value::Array(out))
            }
            Shape::Tuple { items, .. } => {
                let given = value.as_array()?;
                // A payload of a different length than the tuple is a vendor defect the
                // deserializer will report; there is nothing to prune it against.
                if given.len() != items.len() {
                    return Some(value.clone());
                }
                let mut out = Vec::with_capacity(given.len());
                for (index, (element, item)) in given.iter().zip(items).enumerate() {
                    out.push(leaves.inside(index.to_string(), |leaves| {
                        self.through(element, item, lenient, leaves)
                    })?);
                }
                Some(Value::Array(out))
            }
            Shape::Optional(inner) | Shape::Alias(inner) => {
                if value.is_null() {
                    return Some(Value::Null);
                }
                self.follow(value, inner, None, lenient, trail, leaves)
            }
            // Serde tries an untagged enum's variants in declaration order and takes the first
            // that deserializes, so the expectation is the payload pruned under that same first
            // branch. Keeping the payload whole instead would report every member the chosen
            // branch does not carry as a loss — which is a finding about the harness, not the code.
            Shape::Union(union) => {
                // …unless the union dispatches on a tag, where the first branch that accepts the
                // payload is not the branch serde takes.
                if let Some(tag) = &union.tag {
                    return self.tagged(value, union, tag, lenient, trail, leaves);
                }
                self.untagged(value, union, lenient, trail, leaves)
            }
            Shape::Keyed(keyed) => self.keyed(value, keyed, lenient, leaves),
            // The generated type may write a formatted string in a spelling of its own, so the
            // harness compares it as that type reads it.
            Shape::Format(format) => {
                if value.is_string() {
                    leaves.record(*format);
                }
                Some(value.clone())
            }
            // Arbitrary JSON is carried whole, so nothing is pruned from it, and a leaf has nothing
            // inside it to prune.
            Shape::Any | Shape::Null | Shape::Scalar(_) | Shape::StringEnum(_) => {
                Some(value.clone())
            }
        }
    }

    /// The expectation for an untagged union: the payload pruned under the first branch that
    /// accepts it, which is the branch serde takes.
    fn untagged(
        &self,
        value: &Value,
        union: &Union,
        lenient: bool,
        trail: &mut Trail,
        leaves: &mut Leaves,
    ) -> Option<Value> {
        for variant in &union.variants {
            if self.accepts(value, &variant.shape) {
                return self.follow(value, &variant.shape, None, lenient, trail, leaves);
            }
        }
        // No branch accepts it, so the open arm keeps it whole.
        // That is a finding about the document, which the example check has already made.
        Some(value.clone())
    }

    /// Whether the schema of a variant accepts the payload.
    fn accepts(&self, value: &Value, shape: &ShapeRef) -> bool {
        match shape {
            ShapeRef::Key(key) => self
                .shapes
                .get(key)
                .is_some_and(|shape| super::examples::accepts(self.shapes, value, shape)),
            ShapeRef::Inline(shape) => super::examples::accepts(self.shapes, value, shape),
        }
    }

    /// The expectation for a keyed union.
    ///
    /// A string, and an object that names no variant by its one key, stay whole in the open arm.
    /// A named payload is read the way its variant's type reads it, and one that type cannot read
    /// leaves the envelope whole too.
    fn keyed(
        &self,
        value: &Value,
        keyed: &Keyed,
        lenient: bool,
        leaves: &mut Leaves,
    ) -> Option<Value> {
        // Anything but an object is a unit variant or the open arm, and either writes it back as
        // it is.
        let Some(members) = value.as_object() else {
            return Some(value.clone());
        };
        // Only a single-member object whose key names a data variant reaches a payload.
        let mut named = members.iter().filter_map(|(key, payload)| {
            let variant = keyed.variants.iter().find(|variant| variant.name == *key)?;
            Some((key, payload, variant.payload.as_ref()?))
        });
        let (Some((key, payload, shape)), None, 1) = (named.next(), named.next(), members.len())
        else {
            return Some(value.clone());
        };
        let accepted = match shape {
            ShapeRef::Key(inner) => self
                .shapes
                .get(inner)
                .is_some_and(|inner| super::examples::accepts(self.shapes, payload, inner)),
            ShapeRef::Inline(inner) => super::examples::accepts(self.shapes, payload, inner),
        };
        // A payload its type cannot read leaves the envelope to the open arm.
        // The schema's verdict stands in for the decoder's, as it does for an untagged union's
        // branches: a value the schema accepts and its type still refuses, such as a malformed
        // `uuid`, is predicted wrong here and in [`Self::untagged`] alike.
        if !accepted {
            return Some(value.clone());
        }
        // Otherwise the envelope is the key around the payload as its type writes it.
        let mut out = Map::new();
        let pruned = leaves.inside(key.clone(), |leaves| {
            self.through(payload, shape, lenient, leaves)
        })?;
        out.insert(key.clone(), pruned);
        Some(Value::Object(out))
    }

    /// The expectation for a union that names its own variant in a tag property.
    ///
    /// Two things the structural walk gets wrong here, and a tagged union is exactly the case
    /// where it can: progeny only tags a union when the variants' shapes *cannot* tell them
    /// apart, so "the first branch that accepts the payload" is not the branch serde picks. It
    /// picks the one the payload names.
    ///
    /// And a [`TagStyle::Consumed`] tag is taken off the payload before the variant type reads it
    /// and written back by the union on the way out, so it survives the round trip even though no
    /// variant declares it. Pruning under the variant alone would leave it out of the expectation
    /// and report the union writing its own tag as an invention.
    /// A [`TagStyle::Carried`] tag the variant's field let go of is written back for the same
    /// reason.
    fn tagged(
        &self,
        value: &Value,
        union: &Union,
        tag: &Tag,
        lenient: bool,
        trail: &mut Trail,
        leaves: &mut Leaves,
    ) -> Option<Value> {
        // A payload without the tag member is read by the branches no tag names in order, the
        // first whose schema accepts it standing in for the first whose type reads it.
        let member = value
            .as_object()
            .and_then(|members| members.get(&tag.property));
        if member.is_none()
            && let Some(kind) = tag.kinds.iter().find(|kind| self.accepts(value, kind))
        {
            return self.follow(value, kind, None, lenient, trail, leaves);
        }
        // One of another kind no branch accepts is kept whole in the open arm, so it comes back as
        // it went in.
        if !value.is_object() {
            return Some(value.clone());
        }
        // Variants that list one spelling are tried in order, and the first whose schema accepts
        // the payload stands in for the first whose type reads it, as for an untagged union.
        let position = match union.tagged_positions(member).as_slice() {
            // An object that names no variant is kept whole in the open arm too.
            [] => return Some(value.clone()),
            [only] => *only,
            several => match several.iter().find(|&&position| {
                union
                    .variants
                    .get(position)
                    .is_some_and(|variant| self.accepts(value, &variant.shape))
            }) {
                Some(position) => *position,
                None => return Some(value.clone()),
            },
        };
        let variant = union.variants.get(position)?;
        let mut pruned = self.follow(value, &variant.shape, None, lenient, trail, leaves)?;
        let object = pruned.as_object_mut()?;
        match tag.style {
            // A consumed tag is always one of the listed strings, because a union that reads any
            // other tag leaves it on its variants.
            TagStyle::Consumed => {
                if let Some(named) = member {
                    object.insert(tag.property.clone(), named.clone());
                }
            }
            // A carried tag the variant type let go of, as a `null` its field reads as absent,
            // is written back as the variant's own name unless a missing tag names it too,
            // because the wire has to name the arm the payload was read as.
            TagStyle::Carried => {
                if !object.contains_key(&tag.property)
                    && tag.absent != Some(position)
                    && let Some(name) = &variant.tag
                {
                    object.insert(tag.property.clone(), Value::String(name.clone()));
                }
            }
        }
        Some(pruned)
    }

    /// A struct's payload restricted to its declared members.
    ///
    /// `fields` is the struct's frozen contract where the shape names one, which is what says
    /// whether a member writes an explicit `null` back.
    fn prune_struct(
        &self,
        value: &Value,
        structure: &crate::shape::Struct,
        fields: Option<&[FieldContract]>,
        lenient: bool,
        trail: &mut Trail,
        leaves: &mut Leaves,
    ) -> Option<Value> {
        let members = value.as_object()?;
        if matches!(structure.extra, Extra::Typed(_)) {
            // A typed catch-all keeps undeclared members in a map, so the pruned payload is
            // not what a round trip produces and this cannot say what is.
            return None;
        }
        let mut out = Map::new();
        for field in &structure.fields {
            let Some(present) = members.get(&field.wire) else {
                continue;
            };
            // A member left out when it is `None` reads an explicit `null` as `None`, so the
            // `null` comes back *absent*.
            // By default that is every optional member: the presence collapse, already reported
            // as a `Degrade` against the position it costs, and expecting the `null` back would
            // make this gate red for a documented policy rather than for a defect.
            // `preserve-optional-nullable` and `nullability-overrides` keep it instead, which the
            // member's contract says.
            // A read form collapses one step further: a required member that is not nullable is
            // an `Option` too, and a `null` in it is a tolerated deviation written back as absent.
            let contract = fields.and_then(|fields| {
                fields
                    .iter()
                    .find(|contract| contract.wire_name == field.wire)
            });
            if present.is_null() && !self.keeps_null(field, contract, lenient) {
                continue;
            }
            let ty = contract.map(|contract| contract.ty.clone());
            let pruned = leaves.inside(field.wire.clone(), |leaves| {
                self.through_typed(present, &field.shape, ty, lenient, leaves)
            })?;
            out.insert(field.wire.clone(), pruned);
        }
        if let Some(flattened) = &structure.flattened {
            // The union beside the members reads every other member as one object, and writes
            // back what it keeps among them.
            let rest: Map<String, Value> = members
                .iter()
                .filter(|(key, _)| !structure.fields.iter().any(|field| field.wire == **key))
                .map(|(key, member)| (key.clone(), member.clone()))
                .collect();
            // The rest is this same object less its declared members, so it stays on this trail.
            let Value::Object(kept) = self.follow(
                &Value::Object(rest),
                flattened,
                None,
                lenient,
                trail,
                leaves,
            )?
            else {
                return None;
            };
            out.extend(kept);
            return Some(Value::Object(out));
        }
        // The read form keeps every member the description did not declare, verbatim, in its
        // capture map.
        // The strict form has no such map and drops them, so a request does not expect them back.
        // Without the struct's contract, a lenient read is taken to keep them.
        let keeps_undeclared = fields.map_or(lenient, |fields| {
            fields
                .iter()
                .any(|field| field.capture == Some(Capture::Undeclared))
        });
        if keeps_undeclared {
            for (key, member) in members {
                if !structure.fields.iter().any(|field| field.wire == *key) {
                    out.insert(key.clone(), member.clone());
                }
            }
        }
        Some(Value::Object(out))
    }

    fn through(
        &self,
        value: &Value,
        reference: &ShapeRef,
        lenient: bool,
        leaves: &mut Leaves,
    ) -> Option<Value> {
        self.through_typed(value, reference, None, lenient, leaves)
    }

    /// [`Collect::through`], knowing the type the position became where the caller does.
    ///
    /// A keyed shape says which type it became itself.
    /// An inline one does not, so the type comes from the member that holds it, which is how a
    /// nullable nested object still reaches its struct's contract through the `Option` around it.
    fn through_typed(
        &self,
        value: &Value,
        reference: &ShapeRef,
        ty: Option<TypeRef>,
        lenient: bool,
        leaves: &mut Leaves,
    ) -> Option<Value> {
        self.follow(value, reference, ty, lenient, &mut Trail::default(), leaves)
    }

    /// [`Collect::through_typed`], for the same value a shape that holds this reference is pruning.
    ///
    /// A key the trail already holds names a shape that reaches itself without consuming any of
    /// the value, so it declares nothing that would prune the value and keeps it whole.
    fn follow(
        &self,
        value: &Value,
        reference: &ShapeRef,
        ty: Option<TypeRef>,
        lenient: bool,
        trail: &mut Trail,
        leaves: &mut Leaves,
    ) -> Option<Value> {
        match reference {
            ShapeRef::Key(key) => {
                let shape = self.shapes.get(key)?;
                let ty = self.type_of(key, lenient).or(ty);
                trail
                    .enter(key, |trail| {
                        self.shaped(value, shape, ty, lenient, trail, leaves)
                    })
                    .unwrap_or_else(|| Some(value.clone()))
            }
            ShapeRef::Inline(shape) => self.shaped(value, shape, ty, lenient, trail, leaves),
        }
    }

    /// The payload pruned under one resolved shape, whose type is `ty` where it is known.
    fn shaped(
        &self,
        value: &Value,
        shape: &Shape,
        ty: Option<TypeRef>,
        lenient: bool,
        trail: &mut Trail,
        leaves: &mut Leaves,
    ) -> Option<Value> {
        match shape {
            // A struct is pruned against its contract, which the shape alone does not settle.
            Shape::Struct(structure) => {
                let fields = ty.as_ref().and_then(|ty| self.fields_of(ty));
                self.prune_struct(value, structure, fields, lenient, trail, leaves)
            }
            // The wrapper's type holds the inner one.
            Shape::Optional(inner) | Shape::Alias(inner) => {
                if value.is_null() {
                    return Some(Value::Null);
                }
                let inner_ty = ty.and_then(|ty| self.unwrapped(ty));
                self.follow(value, inner, inner_ty, lenient, trail, leaves)
            }
            _ => self.prune(value, shape, lenient, trail, leaves),
        }
    }

    /// The type a classified shape became, in the form the payload decodes into.
    fn type_of(&self, key: &ShapeKey, lenient: bool) -> Option<TypeRef> {
        let ty = self.contracts.type_of(key)?;
        Some(if lenient {
            self.contracts.read_form(ty)
        } else {
            ty.clone()
        })
    }

    /// The type an `Option`, a box, a presence wrapper or an alias holds.
    fn unwrapped(&self, ty: TypeRef) -> Option<TypeRef> {
        match ty {
            TypeRef::Option(inner) | TypeRef::Presence(inner) | TypeRef::Boxed(inner) => {
                Some(*inner)
            }
            TypeRef::Named(index) => match self.contracts.get(index)?.kind() {
                ContractKind::Alias { target } => Some(target.clone()),
                _ => Some(ty),
            },
            other => Some(other),
        }
    }

    /// The frozen fields of the struct a type names, through any wrapper around it.
    fn fields_of(&self, ty: &TypeRef) -> Option<&[FieldContract]> {
        let mut ty = ty;
        // The named types looked into so far.
        // Alias promotion leaves no cycle of aliases to follow, and this keeps the walk finite
        // without leaning on that, however long an acyclic chain of aliases is.
        let mut followed = BTreeSet::new();
        loop {
            match ty {
                TypeRef::Named(index) => {
                    if !followed.insert(*index) {
                        return None;
                    }
                    match self.contracts.get(*index)?.kind() {
                        ContractKind::Struct { fields } => return Some(fields),
                        ContractKind::Alias { target } => ty = target,
                        _ => return None,
                    }
                }
                TypeRef::Option(inner) | TypeRef::Presence(inner) | TypeRef::Boxed(inner) => {
                    ty = inner;
                }
                _ => return None,
            }
        }
    }

    /// Whether a `null` in this member survives the round trip.
    ///
    /// The member's contract answers where there is one: a `null` is written back unless the
    /// member is left out when `None`, which is the presence collapse.
    /// That is the fact the renderer acts on, so the expectation and the emitted type agree,
    /// under `preserve-optional-nullable` and `nullability-overrides` as much as by default.
    /// A required member's read form is the exception: it is an `Option` left out when `None`,
    /// but the `null` is its type's to read, as strictly, so it survives where that type reads it
    /// ([`Collect::reads_null`]).
    ///
    /// Without one, strictly, a required member is always written; leniently, only a required
    /// member the description lets be `null` — everything else is an `Option` left out when
    /// `None`.
    fn keeps_null(
        &self,
        field: &crate::shape::Field,
        contract: Option<&FieldContract>,
        lenient: bool,
    ) -> bool {
        if let Some(contract) = contract {
            if contract.skip_serializing_if != SkipRule::WhenNone {
                return true;
            }
            return lenient
                && contract.presence == Presence::Required
                && match &contract.ty {
                    TypeRef::Option(read) => self.reads_null(read, &mut BTreeSet::new()),
                    _ => false,
                };
        }
        if field.required == crate::shape::Required::Never {
            return false;
        }
        if !lenient {
            return true;
        }
        match &field.shape {
            ShapeRef::Key(key) => self
                .shapes
                .get(key)
                .is_some_and(|shape| matches!(shape, Shape::Optional(_))),
            ShapeRef::Inline(shape) => matches!(**shape, Shape::Optional(_)),
        }
    }

    /// Whether a frozen type reads a `null` as a value of its own.
    ///
    /// Arbitrary JSON, `()` and an `Option` hold it, every union holds it in its open arm, and a
    /// box or newtype holds it where what it wraps does; every other type refuses it.
    /// A newtype that wraps itself holds no value at all, so it refuses it too.
    fn reads_null(&self, ty: &TypeRef, seen: &mut BTreeSet<TypeIndex>) -> bool {
        match self.contracts.unaliased(ty) {
            TypeRef::Value | TypeRef::Unit | TypeRef::Option(_) | TypeRef::Presence(_) => true,
            TypeRef::Boxed(inner) => self.reads_null(inner, seen),
            TypeRef::Named(index) => match self.contracts.get(*index).map(TypeContract::kind) {
                Some(
                    ContractKind::Enum { .. }
                    | ContractKind::TaggedEnum { .. }
                    | ContractKind::CarriedTagEnum { .. }
                    | ContractKind::KeyedEnum { .. },
                ) => true,
                Some(ContractKind::Newtype { inner }) if seen.insert(*index) => {
                    self.reads_null(inner, seen)
                }
                _ => false,
            },
            _ => false,
        }
    }
}

/// The examples one media type entry carries, with the pointer each was written at.
fn examples_of(at: &JsonPointer, media_type: &str, entry: &MediaType) -> Vec<(String, Value)> {
    let base = at.child("content").child(media_type);
    let mut out = Vec::new();
    if let Some(example) = &entry.example {
        out.push((base.child("example").to_string(), example.clone()));
    }
    let listed = base.child("examples");
    for (name, node) in entry.examples.iter().flatten() {
        if let MaybeRef::Item(example) = node
            && let Some(value) = &example.value
        {
            out.push((listed.child(name.clone()).to_string(), value.clone()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use color_eyre::eyre::{self, OptionExt as _};

    use serde_json::{Map, Value, json};

    use crate::api::tests::model_of;
    use crate::config::Config;
    use crate::diag::Ctx;
    use crate::doc::parse as doc_parse;
    use crate::shape::Format;
    use crate::{contract, normalize, resolve, shape};

    /// Collect the payloads of a document the way the harness does.
    fn payloads_of(document: Value) -> eyre::Result<Vec<super::Payload>> {
        payloads_under(document, &Config::default())
    }

    /// Collect the payloads of a document generated under `config`.
    fn payloads_under(document: Value, config: &Config) -> eyre::Result<Vec<super::Payload>> {
        let mut ctx = Ctx::new();
        let normalized = normalize::normalize(document, &mut ctx)?;
        let parsed = doc_parse::document(normalized, &mut ctx);
        let resolved = resolve::resolve(parsed, &mut ctx);
        let shapes = shape::classify(&resolved, crate::config::IntegerWidth::Wide, &mut ctx);
        let contracts = contract::build(&resolved, &shapes, config, &mut ctx)?;
        let model = crate::api::build(&resolved, &shapes, &contracts, config, &mut ctx)?;
        Ok(super::collect(&resolved, &shapes, &contracts, &model).0)
    }

    /// A document whose `200` response carries `schema` and `example`.
    /// A document whose one operation answers with `schema`, and writes `example` for it.
    fn responding(schema: &Value, example: &Value) -> Value {
        json!({
            "openapi": "3.1.0",
            "paths": {"/pets": {"get": {
                "operationId": "listPets",
                "responses": {"200": {"description": "ok", "content": {"application/json": {
                    "schema": schema,
                    "example": example,
                }}}},
            }}},
        })
    }

    /// A document whose one operation takes `schema` as its body, and writes `example` for it.
    ///
    /// A request body is decoded strictly, so this is where the pruning rules — what a strict
    /// type drops on the way through — are stated.
    fn requesting(schema: &Value, example: &Value) -> Value {
        json!({
            "openapi": "3.1.0",
            "paths": {"/pets": {"post": {
                "operationId": "createPet",
                "requestBody": {"content": {"application/json": {
                    "schema": schema,
                    "example": example,
                }}},
                "responses": {"201": {"description": "created"}},
            }}},
        })
    }

    /// An example of a type that names itself without consuming any input meets the same shape
    /// again with the same value, and the walk pruning it has to end there.
    /// Two unions naming only each other constrain nothing, so the example is expected back
    /// whole.
    /// So is one of a nullable wrapper around its own union, which is typed as `null`, and whose
    /// example of anything else is the document contradicting itself.
    #[test_util::test]
    fn an_example_of_a_self_naming_type_is_expected_back_whole() {
        for (schemas, contradicts) in [
            (
                json!({
                    "A": {"oneOf": [{"$ref": "#/components/schemas/B"}]},
                    "B": {"oneOf": [{"$ref": "#/components/schemas/A"}]},
                }),
                false,
            ),
            (
                json!({
                    "A": {"oneOf": [{"$ref": "#/components/schemas/B"}, {"type": "null"}]},
                    "B": {"oneOf": [{"$ref": "#/components/schemas/A"}]},
                }),
                true,
            ),
        ] {
            // Held in a member, because a nullable type at the top of a position has no name a
            // test could decode into.
            let mut document = responding(
                &json!({"type": "object", "properties": {"a": {"$ref": "#/components/schemas/A"}}}),
                &json!({"a": 1}),
            );
            document["components"]["schemas"] = schemas;
            let found = payloads_of(document)?;
            let [payload] = found.as_slice() else {
                eyre::bail!("one example is one payload: {found:#?}");
            };
            assert_eq!(payload.expected, json!({"a": 1}));
            assert_eq!(payload.vendor_defect, contradicts);
        }
    }

    /// A member typed by a wrapper whose only way out is `null` reads `null` and nothing else, so
    /// an example writing `null` there is sound, and one writing anything else contradicts the
    /// schema rather than finding a defect in the generated type.
    #[test_util::test]
    fn an_example_of_a_null_only_cycle_is_sound_only_as_null() {
        let schema = json!({
            "type": "object",
            "required": ["a"],
            "properties": {"a": {"$ref": "#/components/schemas/Maybe"}},
        });
        for (example, contradicts) in [
            (json!({"a": null}), false),
            (json!({"a": 1}), true),
            (json!({"a": {"b": null}}), true),
        ] {
            let mut document = requesting(&schema, &example);
            document["components"]["schemas"] = json!({
                "Maybe": {"oneOf": [{"$ref": "#/components/schemas/Maybe"}, {"type": "null"}]},
            });
            let found = payloads_of(document)?;
            let [payload] = found.as_slice() else {
                eyre::bail!("one example is one payload: {found:#?}");
            };
            assert_eq!(payload.vendor_defect, contradicts, "{example}");
            // Never rewritten to `null`: what the document wrote is what is expected back.
            assert_eq!(payload.expected, example);
        }
    }

    /// A chain of aliases is as long as the document makes it, and the struct at its end still
    /// says which of its members write a `null` back.
    #[test_util::test]
    fn the_fields_of_a_struct_are_found_through_a_long_chain_of_aliases() {
        // Ten single-branch unions, each naming the next, and a struct at the end.
        let mut schemas = Map::new();
        for depth in 0..10 {
            let next = if depth == 9 {
                "S".to_owned()
            } else {
                format!("A{}", depth + 1)
            };
            schemas.insert(
                format!("A{depth}"),
                json!({"oneOf": [{"$ref": format!("#/components/schemas/{next}")}]}),
            );
        }
        schemas.insert(
            "S".to_owned(),
            json!({"type": "object", "properties": {"name": {"type": "string"}}}),
        );
        let document = json!({
            "openapi": "3.1.0",
            "paths": {},
            "components": {"schemas": schemas},
        });

        let mut ctx = Ctx::new();
        let normalized = normalize::normalize(document, &mut ctx)?;
        let parsed = doc_parse::document(normalized, &mut ctx);
        let resolved = resolve::resolve(parsed, &mut ctx);
        let shapes = shape::classify(&resolved, crate::config::IntegerWidth::Wide, &mut ctx);
        let contracts = contract::build(&resolved, &shapes, &Config::default(), &mut ctx)?;
        let collector = super::Collect {
            resolved: &resolved,
            shapes: &shapes,
            contracts: &contracts,
        };

        let head = shapes
            .roots()
            .iter()
            .find(|root| root.hint.iter().any(|segment| segment == "A0"))
            .ok_or_eyre("`A0` is a root")?;
        let ty = contracts.type_of(&head.key).ok_or_eyre("`A0` has a type")?;
        let fields = collector
            .fields_of(ty)
            .ok_or_else(|| eyre::eyre!("no struct found through {ty:?}"))?;
        let names: Vec<&str> = fields
            .iter()
            .map(|field| field.wire_name.as_str())
            .collect();
        assert_eq!(names, ["name"]);
    }

    #[test_util::test]
    fn an_example_is_paired_with_the_type_generated_for_its_position() {
        let found = payloads_of(responding(
            &json!({"type": "object", "properties": {"name": {"type": "string"}}}),
            &json!({"name": "Rex"}),
        ))?;
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].type_name.as_str(), found[0].read),
            ("ListPetsResponse200", true)
        );
        assert_eq!(
            found[0].location,
            "/paths/~1pets/get/responses/200/content/application~1json/example"
        );
        assert_eq!(found[0].expected, json!({"name": "Rex"}));
    }

    #[test_util::test]
    fn a_member_the_schema_never_named_is_not_expected_back() {
        // A strict type ignores what it does not declare, so its absence afterwards is correct.
        // Expecting it back would fail every payload richer than its schema.
        let found = payloads_of(requesting(
            &json!({"type": "object", "properties": {"name": {"type": "string"}}}),
            &json!({"name": "Rex", "undeclared": 7}),
        ))?;
        assert_eq!(
            (found[0].type_name.as_str(), found[0].read),
            ("CreatePetBody", false)
        );
        assert_eq!(found[0].original, json!({"name": "Rex", "undeclared": 7}));
        assert_eq!(found[0].expected, json!({"name": "Rex"}));
    }

    /// A response decodes into its read form, which keeps every member the payload carried —
    /// declared or not — and writes it back; only a `null` the read form cannot hold collapses,
    /// exactly as the decoder reports it.
    #[test_util::test]
    fn a_response_is_expected_back_with_its_undeclared_members() {
        let found = payloads_of(responding(
            &json!({"type": "object", "required": ["name", "owner"],
                   "properties": {"name": {"type": "string"},
                                  "owner": {"type": ["string", "null"]},
                                  "tag": {"type": "string"}}}),
            &json!({"name": null, "owner": null, "undeclared": 7, "tag": null}),
        ))?;
        assert_eq!(
            (found[0].type_name.as_str(), found[0].read),
            ("ListPetsResponse200", true)
        );
        // `name` is required and not nullable, so its `null` is a tolerated deviation that comes
        // back absent; `owner` may be `null` and stays; `tag` is optional and collapses; the
        // undeclared member is kept.
        assert_eq!(found[0].expected, json!({"owner": null, "undeclared": 7}));
    }

    #[test_util::test]
    fn an_explicit_null_in_an_optional_member_is_expected_to_come_back_absent() {
        // The presence collapse, stated as an expectation rather than discovered as a failure: an
        // optional member is an `Option` that is skipped when it is `None`.
        let found = payloads_of(requesting(
            &json!({"type": "object", "properties": {"name": {"type": ["string", "null"]}}}),
            &json!({"name": null}),
        ))?;
        assert_eq!(found[0].expected, json!({}));

        // A *required* nullable member is always written, `null` included.
        let found = payloads_of(requesting(
            &json!({
                "type": "object",
                "required": ["name"],
                "properties": {"name": {"type": ["string", "null"]}},
            }),
            &json!({"name": null}),
        ))?;
        assert_eq!(found[0].expected, json!({"name": null}));
    }

    /// A response keeps the undeclared members of every struct in it, in its read form's capture
    /// map, a struct a request sends too among them, as influxdb's `links.logs` showed.
    #[test_util::test]
    fn a_response_keeps_the_undeclared_members_of_a_type_requests_send_too() {
        let owner = json!({"$ref": "#/components/schemas/Owner"});
        let found = payloads_of(json!({
            "openapi": "3.1.0",
            "paths": {"/owners": {"post": {
                "operationId": "addOwner",
                "requestBody": {"content": {"application/json": {"schema": owner}}},
                "responses": {"201": {"description": "created", "content": {"application/json": {
                    "schema": owner,
                    "example": {"name": "n", "links": {"self": "s", "logs": "l"}, "other": 1},
                }}}},
            }}},
            "components": {"schemas": {
                "Owner": {"type": "object", "required": ["name"], "properties": {
                    "name": {"type": "string"},
                    "links": {"$ref": "#/components/schemas/Links"},
                }},
                "Links": {"type": "object", "properties": {"self": {"type": "string"}}},
            }},
        }))?;
        let [payload] = found.as_slice() else {
            eyre::bail!("one payload: {found:?}");
        };
        assert_eq!(
            payload.expected,
            json!({"name": "n", "links": {"self": "s", "logs": "l"}, "other": 1})
        );
    }

    #[test_util::test]
    fn pruning_reaches_through_lists_and_named_references() {
        let found = payloads_of(json!({
            "openapi": "3.1.0",
            "paths": {"/pets": {"post": {
                "operationId": "createPets",
                "requestBody": {"content": {"application/json": {
                    "schema": {"$ref": "#/components/schemas/Page"},
                    "example": {"items": [{"name": "Rex", "undeclared": 1}], "extra": 2},
                }}},
                "responses": {"201": {"description": "created"}},
            }}},
            "components": {"schemas": {
                "Page": {"type": "object", "properties": {"items": {"type": "array", "items": {"$ref": "#/components/schemas/Pet"}}}},
                "Pet": {"type": "object", "properties": {"name": {"type": "string"}}},
            }},
        }))?;
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].type_name.as_str(), found[0].read),
            ("Page", false)
        );
        assert_eq!(found[0].expected, json!({"items": [{"name": "Rex"}]}));
    }

    #[test_util::test]
    fn a_closed_union_branch_does_not_claim_a_payload_carrying_more_than_it_declares() {
        // `github`'s `merge-async` details, reduced to the two branches that matter: a closed
        // message-only object, then a closed one that also carries `sha`. Serde refuses the first
        // over the undeclared member and takes the second, so an expectation pruned under the
        // first reports the surviving `sha` as invented — which is how this document turned the
        // payload gate red against generated code that was right.
        let closed = |required: Value, properties: Value| {
            json!({
                "type": "object",
                "additionalProperties": false,
                "required": required,
                "properties": properties,
            })
        };
        let found = payloads_of(responding(
            &json!({
                "type": "object",
                "required": ["details"],
                "properties": {"details": {"oneOf": [
                    closed(json!(["message"]), json!({"message": {"type": "string"}})),
                    closed(
                        json!(["message", "sha"]),
                        json!({"message": {"type": "string"}, "sha": {"type": "string"}}),
                    ),
                ]}},
            }),
            &json!({"details": {"message": "already merged", "sha": "6dcb09b"}}),
        ))?;
        assert_eq!(
            found[0].expected,
            json!({"details": {"message": "already merged", "sha": "6dcb09b"}})
        );
        // And the payload is the vendor's own, not a contradiction: a branch accepts it whole.
        assert!(!found[0].vendor_defect);
    }

    #[test_util::test]
    fn a_tagged_union_expects_the_branch_the_payload_names_and_its_tag_back() {
        // `okta`'s `ResendUserFactor`, reduced to two branches no shape can tell apart — which is
        // the only reason progeny tags a union at all. Two ways to call correct generated code
        // wrong follow from walking it structurally: the first branch that *accepts* an `sms`
        // payload is `call`, whose members are not the ones that survive; and the tag itself is
        // declared by no variant, so pruning under one leaves it out of the expectation while the
        // union writes it back on the way out.
        let found = payloads_of(json!({
            "openapi": "3.1.0",
            "paths": {"/pets": {"get": {
                "operationId": "listPets",
                "responses": {"200": {"description": "ok", "content": {"application/json": {
                    "schema": {"$ref": "#/components/schemas/Factor"},
                    "example": {"factorType": "sms", "phone": "+1-555-415-1337"},
                }}}},
            }}},
            "components": {"schemas": {
                "Factor": {
                    "oneOf": [
                        {"$ref": "#/components/schemas/Call"},
                        {"$ref": "#/components/schemas/Sms"},
                    ],
                    "discriminator": {
                        "propertyName": "factorType",
                        "mapping": {
                            "call": "#/components/schemas/Call",
                            "sms": "#/components/schemas/Sms",
                        },
                    },
                },
                "Call": {"type": "object", "properties": {"number": {"type": "string"}}},
                "Sms": {"type": "object", "properties": {"phone": {"type": "string"}}},
            }},
        }))?;
        assert_eq!(
            found[0].expected,
            json!({"factorType": "sms", "phone": "+1-555-415-1337"})
        );
    }

    /// A formatted string is recorded where it sits in the payload, so the harness can compare it
    /// as its type reads it, and a plain string beside it is not.
    #[test_util::test]
    fn a_formatted_member_is_recorded_at_its_pointer() {
        let example = json!({
            "hosts": [{"address": "2001:0DB8:0000:0000:0000:0000:0000:0001", "name": "A"}],
        });
        let schema = json!({
            "type": "object",
            "properties": {"hosts": {"type": "array", "items": {
                "type": "object",
                "properties": {
                    "address": {"type": "string", "format": "ipv6"},
                    "name": {"type": "string"},
                },
            }}},
        });
        let found = payloads_of(requesting(&schema, &example))?;
        let payload = found.first().ok_or_eyre("the example is a payload")?;
        assert_eq!(
            payload.formatted,
            [super::Formatted {
                at: "/hosts/0/address".to_owned(),
                format: Format::Ipv6,
            }]
        );
    }

    /// A string beside objects that name themselves is read by the branch of its kind, so a
    /// formatted one is recorded as that branch's type holds it.
    #[test_util::test]
    fn a_formatted_string_beside_tagged_objects_is_read_by_its_kind() {
        let object = |provider: &str| {
            json!({
                "type": "object", "required": ["provider"],
                "properties": {
                    "provider": {"type": "string", "enum": [provider]},
                    "model": {"type": "string"},
                },
            })
        };
        let example = json!("2001:0DB8:0000:0000:0000:0000:0000:0001");
        let mut document = requesting(&json!({"$ref": "#/components/schemas/Host"}), &example);
        document["components"] = json!({"schemas": {
            "Google": object("google"),
            "Vapi": object("vapi"),
            "Host": {"oneOf": [
                {"type": "string", "format": "ipv6"},
                {"$ref": "#/components/schemas/Google"},
                {"$ref": "#/components/schemas/Vapi"},
            ]},
        }});
        let found = payloads_of(document)?;
        let payload = found.first().ok_or_eyre("the example is a payload")?;
        assert_eq!(payload.expected, example);
        assert_eq!(
            payload.formatted,
            [super::Formatted {
                at: String::new(),
                format: Format::Ipv6,
            }]
        );
    }

    /// A list beside objects that name themselves is read by its kind, so an example list is the
    /// schema's own payload rather than a vendor's defect, and comes back as it went in.
    #[test_util::test]
    fn a_list_beside_tagged_objects_is_the_schemas_own_payload() {
        let object = |kind: &str| {
            json!({
                "type": "object", "required": ["type"],
                "properties": {"type": {"type": "string", "enum": [kind]}, "name": {"type": "string"}},
            })
        };
        let example = json!([1.5, 2]);
        let mut document = requesting(&json!({"$ref": "#/components/schemas/Shape"}), &example);
        document["components"] = json!({"schemas": {
            "Point": object("point"),
            "Line": object("line"),
            "Shape": {"oneOf": [
                {"$ref": "#/components/schemas/Point"},
                {"type": "array", "items": {"type": "number"}},
                {"$ref": "#/components/schemas/Line"},
            ]},
        }});
        let found = payloads_of(document)?;
        assert_eq!(found[0].expected, example);
        assert!(!found[0].vendor_defect);
    }

    /// Variants that list one value of their tag are tried in order, so a payload only the later
    /// one reads is expected back as that one reads it, not pruned under the first.
    #[test_util::test]
    fn a_tag_several_variants_list_expects_the_one_that_accepts_the_payload() {
        let closed = |kind: &str, member: &str| {
            json!({
                "type": "object", "additionalProperties": false, "required": ["type"],
                "properties": {
                    "type": {"type": "string", "enum": [kind]},
                    member: {"type": "string"},
                },
            })
        };
        let example = json!({"type": "s", "b": "keep"});
        let mut document = requesting(&json!({"$ref": "#/components/schemas/Field"}), &example);
        let branches =
            ["A", "B", "C"].map(|name| json!({"$ref": format!("#/components/schemas/{name}")}));
        document["components"] = json!({"schemas": {
            "A": closed("s", "a"),
            "B": closed("s", "b"),
            "C": closed("c", "c"),
            "Field": {"anyOf": branches},
        }});
        let found = payloads_of(document)?;
        assert_eq!(found[0].expected, example);
        assert!(!found[0].vendor_defect);
    }

    /// A `null` tag names the one branch that admits it, and the variant reads it as an absent
    /// member, so the union writes the branch's own name back in its place.
    /// Absence names no branch here, because both branches leave the tag out.
    #[test_util::test]
    fn a_carried_tag_the_variant_let_go_of_is_expected_back_as_its_name() {
        let found = payloads_of(json!({
            "openapi": "3.1.0",
            "paths": {"/pets": {"get": {
                "operationId": "listPets",
                "responses": {"200": {"description": "ok", "content": {"application/json": {
                    "schema": {"$ref": "#/components/schemas/Pet"},
                    "example": {"type": null, "size": 3},
                }}}},
            }}},
            "components": {"schemas": {
                "Pet": {"oneOf": [
                    {"$ref": "#/components/schemas/A"},
                    {"$ref": "#/components/schemas/B"},
                ]},
                "A": {"type": "object", "properties": {
                    "type": {"enum": ["a", null]},
                    "size": {"type": "integer"},
                }},
                "B": {"type": "object", "properties": {
                    "type": {"enum": ["b"]},
                    "size": {"type": "integer"},
                }},
            }},
        }))?;
        assert_eq!(found[0].expected, json!({"type": "a", "size": 3}));
    }

    /// A `null` the generated type writes back is expected back: an optional nullable member
    /// under `preserve-optional-nullable` or a `nullability-overrides` entry is three-state, and
    /// only the default collapse drops it.
    #[test_util::test]
    fn an_explicit_null_the_type_keeps_is_expected_back() {
        let schema = json!({"type": "object", "properties": {
            "note": {"type": ["string", "null"]},
            "anything": {},
        }});
        let example = json!({"note": null, "anything": null});

        // The default collapses both, so both come back absent.
        let found = payloads_of(requesting(&schema, &example))?;
        assert_eq!(found[0].expected, json!({}));

        // Preserving presence keeps both.
        let preserving = Config {
            preserve_optional_nullable: true,
            ..Config::default()
        };
        let found = payloads_under(requesting(&schema, &example), &preserving)?;
        assert_eq!(found[0].expected, example);

        // So does naming one position, and only that one.
        let overriding: Config = toml::from_str(indoc::indoc! {r#"
            [nullability-overrides]
            "/paths/~1pets/post/requestBody/content/application~1json/schema/properties/note" = "string"
        "#})?;
        let found = payloads_under(requesting(&schema, &example), &overriding)?;
        assert_eq!(found[0].expected, json!({"note": null}));

        // A nullable nested object is its own struct behind an `Option`, and its members keep
        // their `null` the same way.
        let nested = json!({"type": "object", "properties": {
            "child": {"type": ["object", "null"], "properties": {
                "note": {"type": ["string", "null"]},
            }},
        }});
        let example = json!({"child": {"note": null}});
        let found = payloads_under(requesting(&nested, &example), &preserving)?;
        assert_eq!(found[0].expected, example);
        let found = payloads_of(requesting(&nested, &example))?;
        assert_eq!(found[0].expected, json!({"child": {}}));
    }

    /// A response reads a required member's `null` the way its type does: arbitrary JSON keeps
    /// it, a union keeps it in its open arm, and both write it back, while a string refuses it, so
    /// it comes back absent.
    #[test_util::test]
    fn a_required_null_comes_back_where_its_type_reads_it() {
        let schema = json!({
            "type": "object",
            "required": ["anything", "either", "note"],
            "properties": {
                "anything": {},
                "either": {"oneOf": [{"type": "object"}, {"type": "array"}]},
                "note": {"type": "string"},
            },
        });
        let example = json!({"anything": null, "either": null, "note": null});
        let found = payloads_of(responding(&schema, &example))?;
        assert_eq!(found[0].expected, json!({"anything": null, "either": null}));
    }

    #[test_util::test]
    fn a_position_typed_as_arbitrary_json_contributes_nothing_to_check() {
        // `true` accepts everything, so it types as arbitrary JSON: a round trip through it is
        // `Value` in and `Value` out, which asserts nothing about the generated code.
        let document = responding(&json!(true), &json!({"anything": 1}));
        let config = Config::default();
        let mut ctx = Ctx::new();
        let normalized = normalize::normalize(document, &mut ctx)?;
        let parsed = doc_parse::document(normalized, &mut ctx);
        let resolved = resolve::resolve(parsed, &mut ctx);
        let shapes = shape::classify(&resolved, crate::config::IntegerWidth::Wide, &mut ctx);
        let contracts = contract::build(&resolved, &shapes, &config, &mut ctx)?;
        let model = crate::api::build(&resolved, &shapes, &contracts, &config, &mut ctx)?;
        let (found, skipped) = super::collect(&resolved, &shapes, &contracts, &model);
        assert!(found.is_empty());
        // Counted rather than dropped: a gate that omits silently reads as coverage it lacks.
        assert_eq!(skipped, [super::Skipped::Opaque]);
    }

    #[test_util::test]
    fn an_example_the_document_contradicts_carries_a_vendor_verdict() {
        let schema = json!({
            "type": "object",
            "required": ["name"],
            "properties": {"name": {"type": "string"}},
        });
        let found = payloads_of(responding(&schema, &json!({"other": 1})))?;
        assert!(found[0].vendor_defect);
        // And the same schema with an example that agrees carries none, so the verdict is a
        // judgement about the example rather than a property of the position.
        let found = payloads_of(responding(&schema, &json!({"name": "Rex"})))?;
        assert!(!found[0].vendor_defect);

        // The verdict is asked per example, so it survives past the fifth: the class aggregates
        // and caps its related locations, and reading it back from there would be right about the
        // first few examples of a document and quietly wrong about the rest.
        let (_, diagnostics) = model_of(responding(
            &json!({"type": "object", "required": ["name"], "properties": {"name": {"type": "string"}}}),
            &json!({"other": 1}),
        ))?;
        assert!(
            diagnostics
                .iter()
                .any(|found| found.class() == crate::BreakageClass::InvalidExample)
        );
    }
}

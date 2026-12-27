//! Expanding `$ref` and `allOf` into a key, and merging that key's schemas into one view.
//!
//! The predecessor's "heroic `allOf` reconciliation" was compensation for a model that could not
//! hold both sides of a merge. Here it is a boring fold: union the properties, union the required
//! names, intersect the type sets and the enums, and where two parts give one property two
//! different schemas, merge *those* — which is the same operation one level down, so it needs no
//! separate rule.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Number, Value};

use super::listed::Narrowed;
use super::{Docs, MAX_FIXED_ARRAY, Null, Part, Reading, ShapeKey};
use crate::doc::Direction;
use crate::resolve::ResolvedDocument;
use crate::schema::{Schema, SchemaId, SchemaObject, TypeName};

/// How deep a chain of `$ref`/`allOf` expansion goes before the walk calls it a loop.
const MAX_PARTS: usize = 512;

/// The key of the shape written at `id`.
pub(crate) fn key_of(resolved: &ResolvedDocument, id: SchemaId) -> ShapeKey {
    merged_key(resolved, &[id])
}

/// The key of the shape all of these schemas describe together.
///
/// Follows `$ref` and flattens `allOf`, collecting the schemas that actually constrain the value.
/// A schema that only points somewhere — `{$ref: X}`, `{allOf: [X]}`, `{$ref: X, description: …}` —
/// contributes nothing of its own and so drops out of the key entirely, which is what makes a
/// reference position share a type with its target instead of copying it.
/// So does one that says only "X, or `null`", because whether `null` is a value is a part of the key
/// of its own ([`super::null`]).
/// Where X is the schema's own subtype, it is the base of a family instead.
/// An `allOf` member naming the base of a family the schema belongs to contributes that base as an
/// inherited base ([`super::inheritance`]).
/// A walk cut short at [`MAX_PARTS`] keeps `ids` among the parts, so a key that lost schemas never
/// looks like the one schema it kept.
fn merged_key(resolved: &ResolvedDocument, ids: &[SchemaId]) -> ShapeKey {
    let mut parts = Vec::new();
    // By reading as well as by schema, so a base reached in full after it was reached as an
    // inherited base is still expanded.
    let mut seen = BTreeSet::new();
    let mut stack: Vec<Part> = ids.iter().map(|&id| Part::full(id)).collect();
    let mut truncated = false;
    while let Some(current) = stack.pop() {
        if !seen.insert(current) {
            continue;
        }
        if seen.len() > MAX_PARTS {
            truncated = true;
            continue;
        }
        if current.reading == Reading::InheritedBase {
            // The base refers to nothing itself, which the rule that recognized it checked.
            parts.push(current);
            continue;
        }
        match resolved.schema(current.id) {
            // `true` accepts anything, so it constrains nothing and adds nothing to a merge.
            Schema::Bool(true) => {}
            Schema::Bool(false) => parts.push(current),
            Schema::Object(object) => {
                if let Some(target) = resolved.follow(current.id) {
                    stack.push(Part::full(target));
                }
                for &member in object.all_of.iter().flatten() {
                    stack.push(super::inheritance::part(resolved, current.id, member));
                }
                if let Some(nullable) = Nullable::of(resolved, current.id)
                    && !super::inheritance::lists_subtypes(resolved, current.id)
                {
                    stack.push(Part::full(nullable.other));
                    if !nullable.alone {
                        parts.push(Part::beside_null(current.id));
                    }
                } else if constrains(object) {
                    parts.push(current);
                }
            }
        }
    }
    if truncated {
        parts.extend(ids.iter().map(|&id| Part::full(id)));
    }
    if parts.is_empty() {
        // Nothing constrains the value: the key holds the schema itself, which classifies as "any"
        // alone.
        parts.extend(ids.first().map(|&id| Part::full(id)));
    }
    ShapeKey::new(parts, super::null::of(resolved, ids))
}

/// A schema that says "this other schema, or `null`" in its `oneOf` or `anyOf`.
///
/// `anyOf: [T, {type: null}]` is how 3.1 writes a nullable reference, and what 3.0's
/// `nullable: true` beside a composition becomes.
/// A schema that lists values beside its union is none, because [`narrow_listed`] reads the list
/// against the whole union, `null` included.
/// Neither is one that speaks of members, because what each of the two says of its undeclared ones
/// holds for those the other declares, and a merge holds it only for those nothing declares.
/// It may declare members beside a union, which has none itself.
pub(super) struct Nullable {
    /// The branch that is not `null`.
    pub(super) other: SchemaId,
    /// Whether the schema says nothing else about the value.
    pub(super) alone: bool,
}

impl Nullable {
    pub(super) fn of(resolved: &ResolvedDocument, id: SchemaId) -> Option<Self> {
        let Schema::Object(object) = resolved.schema(id) else {
            return None;
        };
        if object.enumeration.is_some()
            || object.constant.is_some()
            || object.pattern_properties.is_some()
            || limits_undeclared(resolved, object)
        {
            return None;
        }
        let ((Some(branches), None) | (None, Some(branches))) = (&object.any_of, &object.one_of)
        else {
            return None;
        };
        let mut others = branches.iter().filter(|&&id| !is_null(resolved, id));
        let (Some(&other), None) = (others.next(), others.next()) else {
            return None;
        };
        let beside_union = || {
            matches!(resolved.schema(other), Schema::Object(union) if says_only_a_union(union))
                && Self::of(resolved, other).is_none()
        };
        if branches.len() < 2 || (object.properties.is_some() && !beside_union()) {
            return None;
        }
        Some(Self {
            other,
            alone: says_only_a_union(object),
        })
    }
}

/// Whether a schema refuses or types the members it does not declare.
pub(super) fn limits_undeclared(resolved: &ResolvedDocument, object: &SchemaObject) -> bool {
    let rest = object.additional_properties;
    rest.is_some_and(|rest| !matches!(resolved.schema(rest), Schema::Bool(true)))
}

/// Whether the schema at `id` is `null` alone, or refers to one that is.
pub(super) fn is_null(resolved: &ResolvedDocument, id: SchemaId) -> bool {
    matches!(resolved.schema(referred(resolved, id)), Schema::Object(object)
        if super::null::is_named_alone(object))
}

/// Each schema that is written as the branch beside `null`, with the schema that lists both.
///
/// A type is named after the outer one and carries its documentation.
pub(super) fn beside_null(resolved: &ResolvedDocument) -> BTreeMap<SchemaId, SchemaId> {
    let schemas = resolved.schemas().iter();
    let nullable = schemas.filter_map(|(id, _)| Some((Nullable::of(resolved, id)?.other, id)));
    nullable.collect()
}

/// The schema that the one at `id` only refers to, through `$ref` or an `allOf` of one, or `id`
/// itself.
fn referred(resolved: &ResolvedDocument, id: SchemaId) -> SchemaId {
    let mut current = id;
    let mut seen = BTreeSet::new();
    while seen.insert(current)
        && let Some(next) = refers_to(resolved, current)
    {
        current = next;
    }
    current
}

/// The one schema that the one at `id` refers to where it says nothing else about the value.
pub(super) fn refers_to(resolved: &ResolvedDocument, id: SchemaId) -> Option<SchemaId> {
    let Schema::Object(object) = resolved.schema(id) else {
        return None;
    };
    if constrains(object) {
        return None;
    }
    match (resolved.follow(id), object.all_of.as_deref()) {
        (Some(target), None) => Some(target),
        (None, Some([member])) => Some(*member),
        _ => None,
    }
}

/// Whether a schema says nothing about the value beside its `oneOf` or `anyOf`.
pub(super) fn says_only_a_union(object: &SchemaObject) -> bool {
    let union = SchemaObject {
        any_of: object.any_of.clone(),
        one_of: object.one_of.clone(),
        ..annotations(object)
    };
    union == *object
}

/// The branches of the unions a key declares, as they are written.
pub(super) fn branches(resolved: &ResolvedDocument, key: &ShapeKey) -> Vec<SchemaId> {
    let dispatching = key.parts().iter().filter(|part| part.dispatches());
    let objects = dispatching.filter_map(|part| match resolved.schema(part.id) {
        Schema::Object(object) => Some(object),
        Schema::Bool(_) => None,
    });
    let unions = objects.flat_map(|object| object.any_of.iter().chain(&object.one_of));
    unions.flatten().copied().collect()
}

/// The schema that declares each shape that merges several, the earliest where more than one of
/// those that `roots` lead to does.
///
/// Such a shape is none of the schemas it merges, which often are components of their own.
/// The key is the shape's apart from `null`.
pub(super) fn composed(
    resolved: &ResolvedDocument,
    roots: Vec<SchemaId>,
) -> BTreeMap<ShapeKey, SchemaId> {
    let mut reached = BTreeSet::new();
    let mut pending = roots;
    while let Some(id) = pending.pop() {
        if reached.insert(id)
            && let Schema::Object(object) = resolved.schema(id)
        {
            object.applied(|child| pending.push(child));
            pending.extend(resolved.follow(id));
            let mapping = object.discriminator.iter().flat_map(|it| &it.mapping);
            let targets = mapping.flat_map(|mapping| mapping.values());
            pending.extend(targets.filter_map(|target| resolved.discriminator_target(target)));
        }
    }
    let mut composed = BTreeMap::new();
    for id in reached {
        let Schema::Object(object) = resolved.schema(id) else {
            continue;
        };
        let nullable = Nullable::of(resolved, id);
        let merges = object.all_of.is_some() || resolved.follow(id).is_some() || nullable.is_some();
        let refers = refers_to(resolved, id).is_some() || nullable.is_some_and(|it| it.alone);
        if !merges || refers {
            continue;
        }
        let key = key_of(resolved, id).with(Null::Never);
        if key.parts().len() > 1 {
            composed.entry(key).or_insert(id);
        }
    }
    composed
}

/// Whether a schema says anything about the *value*, as opposed to about itself.
///
/// Annotations are excluded deliberately — see the module documentation in
/// [`super`]: a description beside a `$ref` must not fork a type.
pub(super) fn constrains(object: &SchemaObject) -> bool {
    object.types.is_some()
        || object.enumeration.is_some()
        || object.constant.is_some()
        || object.any_of.is_some()
        || object.one_of.is_some()
        || object.not.is_some()
        || object.if_schema.is_some()
        || object.then_schema.is_some()
        || object.else_schema.is_some()
        || object.dependent_schemas.is_some()
        || object.properties.is_some()
        || object.pattern_properties.is_some()
        || object.additional_properties.is_some()
        || object.property_names.is_some()
        || object.items.is_some()
        || object.prefix_items.is_some()
        || object.contains.is_some()
        || object.unevaluated_items.is_some()
        || object.unevaluated_properties.is_some()
        || object.required.is_some()
        || object.dependent_required.is_some()
        || object.multiple_of.is_some()
        || object.min_items.is_some()
        || object.max_items.is_some()
        || object.unique_items == Some(true)
        || object.max_contains.is_some()
        || object.min_contains.is_some()
        || object.max_properties.is_some()
        || object.min_properties.is_some()
        || object.max_length.is_some()
        || object.min_length.is_some()
        || object.pattern.is_some()
        || object.minimum.is_some()
        || object.maximum.is_some()
        || object.exclusive_minimum.is_some()
        || object.exclusive_maximum.is_some()
        // Format-ish keywords decide which type a string becomes, so they constrain.
        || object.format.is_some()
        || object.content_encoding.is_some()
        || object.content_media_type.is_some()
        || object.content_schema.is_some()
        || object.discriminator.is_some()
        // Resolution follows the `$ref` and ignores a `$dynamicRef` beside it, which still
        // constrains the value, so the schema stays in the key for a reader that has to know.
        || (object.reference.is_some() && object.dynamic_reference.is_some())
}

/// A declared discriminator: which property names the variant, and what each name points at.
///
/// The mapping is carried as the document wrote it — a `$ref` string, or the bare component name
/// OpenAPI also allows — because turning it into a schema is resolution's job and reporting what a
/// mapping *said* when it names nothing is the diagnostic's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Discriminated {
    pub(crate) property: String,
    pub(crate) mapping: BTreeMap<String, String>,
}

/// Every part of a key, folded into one statement about the value.
#[derive(Debug, Default)]
pub(crate) struct View {
    pub(crate) types: Option<BTreeSet<TypeName>>,
    /// Whether nothing but `null` is left of what the parts admit together.
    pub(crate) only_null: bool,
    pub(crate) enumeration: Option<Vec<Value>>,
    pub(crate) constant: Option<Value>,
    /// Every declared property, with the key its schemas merge into.
    pub(crate) properties: BTreeMap<String, ShapeKey>,
    /// The schemas that declare each of them, in the order of the key's parts.
    pub(crate) declared: BTreeMap<String, Vec<SchemaId>>,
    /// The members every payload carries, whichever way it travels.
    pub(crate) required: BTreeSet<String>,
    /// The members that only payloads travelling the given way carry, because OpenAPI applies
    /// `required` to a `readOnly` or `writeOnly` member in that direction alone.
    ///
    /// The other payloads may lack them, so they tell no two branches of a union apart.
    pub(crate) required_in: BTreeMap<String, Direction>,
    /// Per-property annotations, read from the position that carries them.
    pub(crate) property_docs: BTreeMap<String, Docs>,
    pub(crate) read_only: BTreeSet<String>,
    pub(crate) write_only: BTreeSet<String>,
    pub(crate) additional: Option<ShapeKey>,
    pub(crate) additional_denied: bool,
    /// The value schema of a `patternProperties` whose patterns all agree, when there is one.
    pub(crate) uniform_pattern: Option<ShapeKey>,
    pub(crate) items: Option<ShapeKey>,
    pub(crate) prefix_items: Option<Vec<ShapeKey>>,
    pub(crate) min_items: Option<u32>,
    pub(crate) max_items: Option<u32>,
    /// Whether some part says the value cannot be negative.
    pub(crate) unsigned: bool,
    /// The least integer every part's `minimum` and `exclusiveMinimum` admit.
    pub(crate) lower: Option<Bound>,
    /// The greatest integer every part's `maximum` and `exclusiveMaximum` admit.
    pub(crate) upper: Option<Bound>,
    /// Set when two parts name different `format`s, of which [`View::format`] holds the first.
    pub(crate) formats_disagree: bool,
    pub(crate) format: Option<String>,
    pub(crate) content_encoding: Option<String>,
    pub(crate) content_media_type: Option<String>,
    pub(crate) union: Option<Vec<ShapeKey>>,
    /// The declared discriminator, when there is one.
    pub(crate) discriminator: Option<Discriminated>,
    /// Set when two parts each declare a union: an intersection of two unions has no faithful
    /// Rust type, and pretending otherwise is the "wild union" failure mode.
    pub(crate) unions_collide: bool,
    pub(crate) docs: Docs,
    /// Keywords progeny holds but does not interpret, named for the diagnostic.
    pub(crate) uninterpreted: Vec<&'static str>,
    /// Set when the parts cannot all hold at once.
    pub(crate) conflict: Option<String>,
    /// Set when a part accepts nothing at all (`false`).
    pub(crate) impossible: bool,
    /// `type` spellings that are not one of the seven, kept for the diagnostic.
    pub(crate) unknown_types: Vec<String>,
}

/// Fold every part of a key into one view.
pub(crate) fn view(resolved: &ResolvedDocument, key: &ShapeKey) -> View {
    let mut view = View::default();
    let mut additional: Vec<SchemaId> = Vec::new();
    let mut items: Vec<SchemaId> = Vec::new();
    let mut patterns: Vec<SchemaId> = Vec::new();

    for &part in key.parts() {
        let object = match resolved.schema(part.id()) {
            Schema::Bool(false) => {
                view.impossible = true;
                continue;
            }
            Schema::Bool(true) => continue,
            Schema::Object(object) => object,
        };
        fold_types(&mut view, object);
        fold_values(&mut view, object);
        match part.reading {
            Reading::Full => {
                fold_discriminator(&mut view, object);
                fold_union(&mut view, object, resolved);
                fold_docs(&mut view, object);
            }
            Reading::BesideNull => {
                fold_discriminator(&mut view, object);
                fold_docs(&mut view, object);
            }
            // An inherited base dispatches to the subtype the value is already, and its title and
            // description say what the base is rather than what the subtype is.
            Reading::InheritedBase => {}
        }
        fold_object(&mut view, object, resolved, &mut additional, &mut patterns);
        fold_array(&mut view, object, resolved, &mut items);
        fold_annotations(&mut view, object);
        note_uninterpreted(&mut view, object);
    }

    for (name, ids) in &view.declared {
        view.properties
            .insert(name.clone(), merged_key(resolved, ids));
    }
    // In JSON Schema the markers are annotations, and `required` holds whatever they say.
    // Both together say that the member never travels, which no document means.
    if resolved.bundle_roots().is_empty() {
        let received = view.read_only.difference(&view.write_only);
        let sent = view.write_only.difference(&view.read_only);
        let one_way = received
            .map(|name| (name, Direction::Received))
            .chain(sent.map(|name| (name, Direction::Sent)));
        for (name, direction) in one_way {
            if view.required.remove(name) {
                view.required_in.insert(name.clone(), direction);
            }
        }
    }
    if !additional.is_empty() {
        view.additional = Some(merged_key(resolved, &additional));
    }
    if !items.is_empty() {
        view.items = Some(merged_key(resolved, &items));
    }
    if let Some((&first, rest)) = patterns.split_first() {
        // Uniform means every pattern names the same value schema; anything else has no single
        // element type and is reported rather than guessed at.
        let first = key_of(resolved, first);
        let uniform = rest.iter().all(|&id| key_of(resolved, id) == first);
        if uniform {
            view.uniform_pattern = Some(first);
        } else {
            view.uninterpreted.push("patternProperties");
        }
    }
    remove_typed_array_bounds(&mut view);
    if key.is_branches() {
        view = branches_only(view);
    } else {
        if let Some(keyword) = presence_rule(resolved, key) {
            view.union = None;
            view.uninterpreted.push(keyword);
        }
        narrow_listed(resolved, key, &mut view);
    }
    take_null_out(&mut view);
    view
}

/// Leave what the schemas admit apart from `null`, which their key holds.
fn take_null_out(view: &mut View) {
    if let Some(types) = &mut view.types {
        // A spelling that is no type still says that there are other values.
        view.only_null |=
            types.remove(&TypeName::Null) && types.is_empty() && view.unknown_types.is_empty();
    }
    if let Some(values) = &mut view.enumeration {
        let listed = values.len();
        values.retain(|value| !value.is_null());
        view.only_null |= values.is_empty() && listed > 0;
    }
    if let Some(branches) = &mut view.union {
        let written = branches.len();
        branches.retain(|branch| branch.null != Null::Only);
        view.only_null |= branches.is_empty() && written > 0;
    }
}

/// The keyword of a union that says only which of a schema's own members are present, as
/// twitter's `CreateUsersBookmarkRequest` writes `anyOf: [{required: [tweet_id]}, {required:
/// [tweet_ids]}]` beside its members.
///
/// The view then drops the union and reads as the struct of those members, with every member the
/// schema does not require on its own optional, and the dropped rule is reported.
/// As branches, each would read every object, and the union would be arbitrary JSON.
///
/// Only a union written in just that way is read so.
/// Its own schema is an `object` that declares every member it requires, and it holds its
/// members, the union, `additionalProperties`, `not` and annotations alone.
/// Each of at least two branches is written inline and requires some of the schema's members, with
/// nothing else but annotations.
/// A `null` the schema admits is admitted by every branch, which an `anyOf` keeps and a `oneOf`
/// of two or more branches refuses, so only an `anyOf` may admit it.
/// An `anyOf` branch the schema's own requirements already satisfy makes the union admit every
/// object, which is no rule of presence, so it leaves the union as it is.
fn presence_rule(resolved: &ResolvedDocument, key: &ShapeKey) -> Option<&'static str> {
    let [part] = key.parts() else {
        return None;
    };
    let Schema::Object(object) = resolved.schema(part.id()) else {
        return None;
    };
    if !part.dispatches() {
        return None;
    }
    let (keyword, written) = match (&object.any_of, &object.one_of) {
        (Some(written), None) => ("anyOf", written),
        (None, Some(written)) => ("oneOf", written),
        _ => return None,
    };
    let declared = object.properties.as_ref()?;
    let plain = SchemaObject {
        types: object.types.clone(),
        properties: object.properties.clone(),
        required: object.required.clone(),
        additional_properties: object.additional_properties,
        not: object.not,
        any_of: object.any_of.clone(),
        one_of: object.one_of.clone(),
        ..annotations(object)
    };
    if plain != **object {
        return None;
    }
    let required: BTreeSet<&String> = object.required.iter().flatten().collect();
    let types: BTreeSet<&TypeName> = object.types.iter().flat_map(|types| types.iter()).collect();
    let object_typed = types == BTreeSet::from([&TypeName::Object])
        || (keyword == "anyOf" && types == BTreeSet::from([&TypeName::Object, &TypeName::Null]));
    if !object_typed
        || written.len() < 2
        || !required.iter().all(|name| declared.contains_key(*name))
    {
        return None;
    }
    for &id in written {
        let Schema::Object(branch) = resolved.schema(id) else {
            return None;
        };
        let plain = SchemaObject {
            required: branch.required.clone(),
            ..annotations(branch)
        };
        let names = branch.required.as_ref().filter(|names| !names.is_empty())?;
        if plain != **branch || !names.iter().all(|name| declared.contains_key(name)) {
            return None;
        }
        if keyword == "anyOf" && names.iter().all(|name| required.contains(name)) {
            return None;
        }
    }
    Some(keyword)
}

/// Read a list of values beside a union as that list, narrowed to what the union admits.
///
/// See [`super::listed`].
/// A schema that also declares members or items is left alone, because the union there may be
/// the one flattened beside those members.
/// What cannot be checked is reported through `uninterpreted`, as a list the generated type does
/// not hold.
fn narrow_listed(resolved: &ResolvedDocument, key: &ShapeKey, view: &mut View) {
    let declares_members = !view.properties.is_empty()
        || view.additional.is_some()
        || view.uniform_pattern.is_some()
        || view.items.is_some()
        || view.prefix_items.is_some();
    if view.unions_collide || view.impossible || view.conflict.is_some() {
        return;
    }
    let Some(branches) = view.union.as_deref() else {
        return;
    };
    let enumeration = view.enumeration.clone();
    let keyword = if enumeration.is_some() {
        "enum"
    } else {
        "const"
    };
    let lists = enumeration.is_some() || view.constant.is_some();
    // The list stays beside a union of members, and the generated type does not hold it.
    if declares_members {
        if lists && !view.uninterpreted.contains(&keyword) {
            view.uninterpreted.push(keyword);
        }
        return;
    }
    // A value has to be in the list and be the constant both, when the schema says both.
    // A value that cannot be told apart from the constant is kept, and the list is not held.
    let mut uncertain = false;
    let listed: Vec<Value> = match (enumeration, &view.constant) {
        (Some(values), Some(constant)) => values
            .iter()
            .filter(|value| {
                if let Some(same) = super::listed::same(value, constant) {
                    same
                } else {
                    uncertain = true;
                    true
                }
            })
            .cloned()
            .collect(),
        (Some(values), None) => values,
        (None, Some(constant)) => vec![constant.clone()],
        (None, None) => {
            if let Some((values, types)) = numbers_admitted(resolved, key, view, branches) {
                (view.union, view.types, view.enumeration) = (None, Some(types), Some(values));
            }
            return;
        }
    };
    // A list that the parts or the constant narrow to nothing admits nothing.
    if listed.is_empty() {
        view.union = None;
        view.discriminator = None;
        view.impossible = true;
        return;
    }
    let exactly_one = key.parts().iter().any(|&part| {
        part.dispatches()
            && matches!(resolved.schema(part.id()), Schema::Object(object) if object.one_of.is_some())
    });
    match super::listed::narrow(
        resolved,
        &listed,
        view.types.as_ref(),
        branches,
        exactly_one,
    ) {
        Narrowed::Values { values, checked } => {
            view.union = None;
            view.discriminator = None;
            // The kept values say which kinds remain, `null` among them or not.
            view.types = Some(super::listed::types_of(
                &values,
                view.types.as_ref(),
                view.unsigned,
            ));
            view.enumeration = Some(values);
            view.constant = None;
            if (!checked || uncertain) && !view.uninterpreted.contains(&keyword) {
                view.uninterpreted.push(keyword);
            }
        }
        // The union reads the list exactly, so the list adds nothing to it, and the union's own
        // `null` branch, if it has one, is the schema's one `null`.
        Narrowed::Held => {
            view.enumeration = None;
            view.constant = None;
            if uncertain && !view.uninterpreted.contains(&keyword) {
                view.uninterpreted.push(keyword);
            }
            if let Some(types) = &mut view.types {
                types.remove(&TypeName::Null);
            }
        }
        Narrowed::Nothing => {
            view.union = None;
            view.discriminator = None;
            view.impossible = true;
        }
        Narrowed::Unchecked => {
            if !view.uninterpreted.contains(&keyword) {
                view.uninterpreted.push(keyword);
            }
        }
    }
}

/// The numbers a union admits, and the type they have, where the union is one numeric enum split
/// across its branches, as `anyOf: [{type: number, enum: [-1]}, {type: number, enum: [0]}]` splits
/// `{type: number, enum: [-1, 0]}`.
///
/// The view then becomes that single schema, which the classifier, a `format` beside the union and
/// an enclosing union all read as one list.
/// As separate branches, each would be the same scalar, so the first would read every number and
/// the rest would go unread.
///
/// Only a union written in just that way is read so, which is what keeps the fold exact.
/// Its own schema holds the union, a `type`, a `format` and annotations alone, and each branch is
/// a numeric list ([`listed_numbers`]).
/// Anything else, such as a bound, `not` or a part merged in, leaves the union as it is.
/// The scalar the branches read as has to agree with the union's own `type` and hold every value
/// the union admits.
fn numbers_admitted(
    resolved: &ResolvedDocument,
    key: &ShapeKey,
    view: &View,
    branches: &[ShapeKey],
) -> Option<(Vec<Value>, BTreeSet<TypeName>)> {
    let [part] = key.parts() else {
        return None;
    };
    let Schema::Object(object) = resolved.schema(part.id()) else {
        return None;
    };
    let plain = SchemaObject {
        any_of: object.any_of.clone(),
        one_of: object.one_of.clone(),
        types: object.types.clone(),
        format: object.format.clone(),
        ..annotations(object)
    };
    if !part.dispatches() || plain != **object {
        return None;
    }
    let (written, exactly_one) = match (&object.any_of, &object.one_of) {
        (Some(written), None) => (written, false),
        (None, Some(written)) => (written, true),
        _ => return None,
    };
    let (listed, kind) = listed_numbers(resolved, written)?;
    if let Some(types) = &object.types {
        let declared: BTreeSet<&TypeName> = types
            .iter()
            .filter(|name| **name != TypeName::Null)
            .collect();
        if declared != BTreeSet::from([&kind]) {
            return None;
        }
    }
    let narrowed = super::listed::narrow(
        resolved,
        &listed,
        view.types.as_ref(),
        branches,
        exactly_one,
    );
    let Narrowed::Values {
        values,
        checked: true,
    } = narrowed
    else {
        return None;
    };
    let numbers = || values.iter().filter(|value| value.is_number());
    let fits = |value: &Value| match kind {
        TypeName::Integer => value.as_i64().is_some(),
        _ => survives_f64(value),
    };
    if numbers().next().is_none() || !numbers().all(fits) {
        return None;
    }
    let mut types = BTreeSet::from([kind]);
    if values.iter().any(Value::is_null) {
        types.insert(TypeName::Null);
    }
    Some((values, types))
}

/// The values a union's written branches list, and the one scalar they read as, where each branch
/// is a numeric `enum` or `const` with a `type` and annotations alone, or is the `null` type, and
/// at least two list numbers.
///
/// A branch's scalar is the classifier's: its declared type, or for a bare list `integer` where
/// every value is whole and `number` otherwise.
/// Branches of different scalars are told apart by them already, and a branch that refers to
/// another schema names a type a fold would erase, so either leaves the union as it is.
fn listed_numbers(
    resolved: &ResolvedDocument,
    written: &[SchemaId],
) -> Option<(Vec<Value>, TypeName)> {
    let mut values = Vec::new();
    let mut shared: Option<TypeName> = None;
    let mut lists = 0_usize;
    for &id in written {
        let Schema::Object(object) = resolved.schema(id) else {
            return None;
        };
        let plain = SchemaObject {
            enumeration: object.enumeration.clone(),
            constant: object.constant.clone(),
            types: object.types.clone(),
            ..annotations(object)
        };
        if plain != **object {
            return None;
        }
        let SchemaObject {
            enumeration,
            constant,
            types,
            ..
        } = plain;
        let types: Vec<&TypeName> = types.iter().flat_map(|types| types.iter()).collect();
        let own = match (enumeration, constant) {
            (Some(listed), None) if !listed.is_empty() => listed,
            (None, Some(constant)) => vec![constant],
            (None, None) if matches!(types.as_slice(), [TypeName::Null]) => {
                values.push(Value::Null);
                continue;
            }
            _ => return None,
        };
        if !own.iter().all(Value::is_number) {
            return None;
        }
        let kind = match types.as_slice() {
            [TypeName::Integer] => TypeName::Integer,
            [] if super::listed::whole(&own) => TypeName::Integer,
            [TypeName::Number] | [] => TypeName::Number,
            _ => return None,
        };
        if *shared.get_or_insert_with(|| kind.clone()) != kind {
            return None;
        }
        lists += 1;
        values.extend(own);
    }
    let kind = shared.filter(|_| lists >= 2)?;
    Some((values, kind))
}

/// A schema with only the annotations of another, which say nothing about the values it admits.
///
/// OpenAPI's `x-` extensions are among them, which carry tooling metadata, and its `example`, which
/// 3.1 keeps beside JSON Schema's `examples`.
/// Other keywords progeny does not know are not, because some validators act on keywords of their
/// own.
pub(super) fn annotations(object: &SchemaObject) -> SchemaObject {
    SchemaObject {
        title: object.title.clone(),
        description: object.description.clone(),
        comment: object.comment.clone(),
        deprecated: object.deprecated,
        examples: object.examples.clone(),
        default: object.default.clone(),
        read_only: object.read_only,
        write_only: object.write_only,
        external_docs: object.external_docs.clone(),
        unknown: object
            .unknown
            .iter()
            .filter(|(keyword, _)| keyword.starts_with("x-") || *keyword == "example")
            .map(|(keyword, value)| (keyword.clone(), value.clone()))
            .collect(),
        ..SchemaObject::default()
    }
}

/// Whether an `f64` holds a number exactly as written: every JSON decoder reads it as the same
/// `f64`, which writes it back as the same number.
///
/// A literal whose digits, trailing zeros included, make a significand up to 2^53 with at most 22
/// of them after the point is read exactly even by a decoder that scales the significand by a
/// power of ten rather than rounding correctly, as `serde_json` does by default.
/// Any other spelling, one with an exponent among them, is not taken on trust.
fn survives_f64(value: &Value) -> bool {
    let Value::Number(number) = value else {
        return false;
    };
    let text = number.to_string();
    let digits = text.trim_start_matches('-');
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let scaled_exactly = !digits.contains(['e', 'E'])
        && fraction.len() <= 22
        && format!("{whole}{fraction}")
            .parse::<u64>()
            .is_ok_and(|significand| significand <= 1 << 53);
    scaled_exactly
        && value
            .as_f64()
            .is_some_and(|float| super::listed::same(value, &Value::from(float)) == Some(true))
}

/// The union a view declares, apart from the members declared beside it.
///
/// Only what decides the union survives: its branches, its discriminator, and the object type
/// that every branch of a flattened union has.
/// Everything else belongs to the struct around it, which reports it once.
fn branches_only(view: View) -> View {
    View {
        types: view.types.map(|types| {
            types
                .into_iter()
                .filter(|name| *name == TypeName::Object)
                .collect()
        }),
        union: view.union,
        discriminator: view.discriminator,
        ..View::default()
    }
}

fn remove_typed_array_bounds(view: &mut View) {
    let fixed = matches!(
        (view.min_items, view.max_items),
        (Some(min), Some(max)) if min == max && min > 0 && min <= MAX_FIXED_ARRAY
    ) && view.items.is_some()
        && view.prefix_items.as_ref().is_none_or(Vec::is_empty)
        && view.types.as_ref().is_none_or(|types| {
            types.contains(&TypeName::Array)
                && types
                    .iter()
                    .all(|name| matches!(name, TypeName::Array | TypeName::Null))
        });
    if fixed {
        view.uninterpreted
            .retain(|keyword| !matches!(*keyword, "minItems" | "maxItems"));
    }
}

fn fold_types(view: &mut View, object: &SchemaObject) {
    // Once the parts have been found irreconcilable there is nothing left to intersect, and
    // continuing would report the same conflict again against an already-empty set.
    if view.conflict.is_some() {
        return;
    }
    let Some(declared) = &object.types else {
        return;
    };
    let mut names = BTreeSet::new();
    for name in declared.iter() {
        if let TypeName::Other(spelling) = name {
            view.unknown_types.push(spelling.clone());
            continue;
        }
        names.insert(name.clone());
    }
    if names.is_empty() {
        return;
    }
    match &mut view.types {
        Some(existing) => {
            let intersection = intersect(existing, &names);
            if intersection.is_empty() {
                view.conflict = Some(format!(
                    "`type` is declared as {} in one branch and {} in another, and no value \
                     satisfies both",
                    render(existing),
                    render(&names)
                ));
            }
            *existing = intersection;
        }
        None => view.types = Some(names),
    }
}

/// The types a value must satisfy when it has to satisfy both of these sets.
///
/// Set intersection, plus the one containment JSON Schema's type names hide: `integer` is a subset
/// of `number`, so `allOf: [{type: number}, {type: integer}]` is an integer rather than a
/// contradiction. Treating the names as opaque would report a conflict where real documents —
/// `github`'s workflow-job payloads among them — say something perfectly consistent.
fn intersect(left: &BTreeSet<TypeName>, right: &BTreeSet<TypeName>) -> BTreeSet<TypeName> {
    let mut both: BTreeSet<TypeName> = left.intersection(right).cloned().collect();
    let narrows = |wide: &BTreeSet<TypeName>, narrow: &BTreeSet<TypeName>| {
        wide.contains(&TypeName::Number) && narrow.contains(&TypeName::Integer)
    };
    if narrows(left, right) || narrows(right, left) {
        both.insert(TypeName::Integer);
    }
    both
}

fn render(names: &BTreeSet<TypeName>) -> String {
    let rendered: Vec<&str> = names.iter().map(TypeName::as_str).collect();
    rendered.join("/")
}

fn fold_values(view: &mut View, object: &SchemaObject) {
    // An empty list, which generators write beside a reference to mean "the values it names", is
    // read as no list at all.
    if let Some(values) = object
        .enumeration
        .as_ref()
        .filter(|values| !values.is_empty())
    {
        match &mut view.enumeration {
            // Numbers by value, so `1` in one part is `1.0` in another.
            // A value that cannot be told apart from one listed in the other part is kept, and
            // the list is not held.
            Some(existing) => {
                let mut uncertain = false;
                existing.retain(|value| {
                    let answers: Vec<Option<bool>> = values
                        .iter()
                        .map(|listed| super::listed::same(listed, value))
                        .collect();
                    if answers.contains(&Some(true)) {
                        return true;
                    }
                    let kept = answers.contains(&None);
                    uncertain |= kept;
                    kept
                });
                if uncertain && !view.uninterpreted.contains(&"enum") {
                    view.uninterpreted.push("enum");
                }
            }
            None => view.enumeration = Some(values.clone()),
        }
    }
    if let Some(value) = &object.constant
        && view.constant.is_none()
    {
        view.constant = Some(value.clone());
    }
    for (bound, exclusive) in [(&object.minimum, false), (&object.exclusive_minimum, true)] {
        if let Some(bound) = bound {
            let at = Bound::lower(bound, exclusive);
            view.lower = Some(view.lower.map_or(at, |was| was.tighter(at, i128::max)));
        }
    }
    for (bound, exclusive) in [(&object.maximum, false), (&object.exclusive_maximum, true)] {
        if let Some(bound) = bound {
            let at = Bound::upper(bound, exclusive);
            view.upper = Some(view.upper.map_or(at, |was| was.tighter(at, i128::min)));
        }
    }
    if object.minimum.as_ref().is_some_and(non_negative)
        || object.exclusive_minimum.as_ref().is_some_and(non_negative)
    {
        view.unsigned = true;
    }
}

/// Fold the discriminator that tags a schema's union, or the subtypes its mapping names.
fn fold_discriminator(view: &mut View, object: &SchemaObject) {
    if let Some(discriminator) = &object.discriminator
        && view.discriminator.is_none()
        && let Some(property) = discriminator.property_name.clone()
    {
        view.discriminator = Some(Discriminated {
            property,
            mapping: discriminator.mapping.clone().unwrap_or_default(),
        });
    }
}

/// Fold the union a schema declares.
fn fold_union(view: &mut View, object: &SchemaObject, resolved: &ResolvedDocument) {
    for branches in [&object.one_of, &object.any_of] {
        let Some(branches) = branches else {
            continue;
        };
        if view.union.is_some() {
            view.unions_collide = true;
            continue;
        }
        view.union = Some(branches.iter().map(|&id| key_of(resolved, id)).collect());
    }
}

/// An integer bound: the least or greatest integer a numeric bound admits, or `Unknown` for a
/// bound past `i128`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Bound {
    At(i128),
    Unknown,
}

impl Bound {
    /// The least integer `minimum: bound` admits, or `exclusiveMinimum: bound` where `exclusive`.
    fn lower(bound: &Number, exclusive: bool) -> Self {
        match rounded(bound) {
            Some((floor, _)) if exclusive => floor.checked_add(1).map_or(Self::Unknown, Self::At),
            Some((_, ceil)) => Self::At(ceil),
            None => Self::Unknown,
        }
    }

    /// The greatest integer `maximum: bound` admits, or `exclusiveMaximum: bound` where
    /// `exclusive`.
    fn upper(bound: &Number, exclusive: bool) -> Self {
        match rounded(bound) {
            Some((_, ceil)) if exclusive => ceil.checked_sub(1).map_or(Self::Unknown, Self::At),
            Some((floor, _)) => Self::At(floor),
            None => Self::Unknown,
        }
    }

    /// The tighter of two bounds, by `pick`, and `Unknown` where either is.
    fn tighter(self, other: Self, pick: fn(i128, i128) -> i128) -> Self {
        match (self, other) {
            (Self::At(left), Self::At(right)) => Self::At(pick(left, right)),
            _ => Self::Unknown,
        }
    }
}

/// A number rounded down and up to integers, read exactly from its text, exponent included, or
/// `None` for one too large for `i128`.
///
/// A number between zero and one too small to scale, such as `1e-400`, rounds to `0` and `1`.
pub(crate) fn rounded(bound: &Number) -> Option<(i128, i128)> {
    let text = bound.to_string();
    let (negative, magnitude) = text
        .strip_prefix('-')
        .map_or((false, text.as_str()), |rest| (true, rest));
    let (mantissa, exponent) = match magnitude.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, exponent.parse::<i32>().ok()?),
        None => (magnitude, 0),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    // Trailing zeros of the fraction say nothing, and would only make the digits overflow.
    let fraction = fraction.trim_end_matches('0');
    let digits = format!("{whole}{fraction}");
    let digits = digits.trim_start_matches('0');
    if digits.is_empty() {
        return Some((0, 0));
    }
    // The value is `digits` times ten to `shift`, with the digits' trailing zeros moved into the
    // shift, so a long spelling of a small number still parses.
    let significant = digits.trim_end_matches('0');
    let zeros = i32::try_from(digits.len() - significant.len()).ok()?;
    let shift = exponent
        .checked_sub(i32::try_from(fraction.len()).ok()?)?
        .checked_add(zeros)?;
    let digits: i128 = significant.parse().ok()?;
    let (floor, ceil) = if shift >= 0 {
        let scaled = digits.checked_mul(10_i128.checked_pow(u32::try_from(shift).ok()?)?)?;
        (scaled, scaled)
    } else {
        match u32::try_from(-i64::from(shift))
            .ok()
            .and_then(|places| 10_i128.checked_pow(places))
        {
            Some(divisor) if digits % divisor == 0 => (digits / divisor, digits / divisor),
            Some(divisor) => (digits / divisor, (digits / divisor).checked_add(1)?),
            None => (0, 1),
        }
    };
    Some(if negative {
        (-ceil, -floor)
    } else {
        (floor, ceil)
    })
}

/// A number's exact value, where it is a whole number an `i128` holds, however it is spelled:
/// `-1`, `-1.0` and `-1e0` are all `-1`.
pub(crate) fn integer_value(number: &Number) -> Option<i128> {
    rounded(number).and_then(|(floor, ceil)| (floor == ceil).then_some(floor))
}

/// Whether a bound says the value cannot be negative.
///
/// `-0` and a bound too large for `f64` both answer "no", which is the safe direction: a signed
/// integer holds every value an unsigned one does.
fn non_negative(bound: &Number) -> bool {
    bound.as_f64().is_some_and(|value| value >= 0.0)
}

fn fold_object(
    view: &mut View,
    object: &SchemaObject,
    resolved: &ResolvedDocument,
    additional: &mut Vec<SchemaId>,
    patterns: &mut Vec<SchemaId>,
) {
    for (name, &id) in object.properties.iter().flatten() {
        view.declared.entry(name.clone()).or_default().push(id);
        property_annotations(view, resolved, name, id);
    }
    for name in object.required.iter().flatten() {
        view.required.insert(name.clone());
    }
    if let Some(id) = object.additional_properties {
        match resolved.schema(id) {
            Schema::Bool(false) => view.additional_denied = true,
            // `true` is what an absent `additionalProperties` already means.
            Schema::Bool(true) => {}
            Schema::Object(_) => additional.push(id),
        }
    }
    for (_, &id) in object.pattern_properties.iter().flatten() {
        patterns.push(id);
    }
}

fn fold_array(
    view: &mut View,
    object: &SchemaObject,
    resolved: &ResolvedDocument,
    items: &mut Vec<SchemaId>,
) {
    if let Some(id) = object.items {
        items.push(id);
    }
    if let Some(prefix) = &object.prefix_items
        && view.prefix_items.is_none()
    {
        view.prefix_items = Some(prefix.iter().map(|&id| key_of(resolved, id)).collect());
    }
    if let Some(count) = object.min_items.as_ref().and_then(as_count) {
        view.min_items = Some(view.min_items.map_or(count, |seen| seen.max(count)));
    }
    if let Some(count) = object.max_items.as_ref().and_then(as_count) {
        view.max_items = Some(view.max_items.map_or(count, |seen| seen.min(count)));
    }
}

fn as_count(number: &Number) -> Option<u32> {
    u32::try_from(number.as_u64()?).ok()
}

fn fold_docs(view: &mut View, object: &SchemaObject) {
    if view.docs.title.is_none() {
        view.docs.title.clone_from(&object.title);
    }
    if view.docs.description.is_none() {
        view.docs.description.clone_from(&object.description);
    }
    view.docs.deprecated |= object.deprecated.unwrap_or(false);
}

fn fold_annotations(view: &mut View, object: &SchemaObject) {
    if let (Some(held), Some(other)) = (&view.format, &object.format)
        && held != other
    {
        view.formats_disagree = true;
    }
    for (slot, value) in [
        (&mut view.format, &object.format),
        (&mut view.content_encoding, &object.content_encoding),
        (&mut view.content_media_type, &object.content_media_type),
    ] {
        if slot.is_none() {
            slot.clone_from(value);
        }
    }
}

/// Note the keywords progeny holds losslessly but does not turn into a type.
///
/// Every one of these narrows which values are *valid* without changing which values are
/// *representable*, so ignoring them yields a type that accepts a superset of what the document
/// allows — the same direction as tolerating unknown fields, and the only sound direction
/// available. The diagnostic is what keeps it from being silent.
fn note_uninterpreted(view: &mut View, object: &SchemaObject) {
    for (keyword, present) in [
        ("not", object.not.is_some()),
        ("if", object.if_schema.is_some()),
        ("then", object.then_schema.is_some()),
        ("else", object.else_schema.is_some()),
        ("dependentSchemas", object.dependent_schemas.is_some()),
        ("dependentRequired", object.dependent_required.is_some()),
        ("propertyNames", object.property_names.is_some()),
        ("contains", object.contains.is_some()),
        ("unevaluatedItems", object.unevaluated_items.is_some()),
        (
            "unevaluatedProperties",
            object.unevaluated_properties.is_some(),
        ),
        ("multipleOf", object.multiple_of.is_some()),
        ("maximum", object.maximum.is_some()),
        ("exclusiveMaximum", object.exclusive_maximum.is_some()),
        ("minimum", object.minimum.is_some()),
        ("exclusiveMinimum", object.exclusive_minimum.is_some()),
        ("maxLength", object.max_length.is_some()),
        ("minLength", object.min_length.is_some()),
        ("pattern", object.pattern.is_some()),
        ("maxItems", object.max_items.is_some()),
        ("minItems", object.min_items.is_some()),
        ("uniqueItems", object.unique_items == Some(true)),
        ("maxContains", object.max_contains.is_some()),
        ("minContains", object.min_contains.is_some()),
        ("maxProperties", object.max_properties.is_some()),
        ("minProperties", object.min_properties.is_some()),
    ] {
        if present && !view.uninterpreted.contains(&keyword) {
            view.uninterpreted.push(keyword);
        }
    }
}

/// Read a property's own annotations, which stay with the field rather than with its type.
///
/// Read from the schema *at the property position* rather than from the type it resolves to, which
/// is what makes `{$ref: Pet, description: "the owner's pet"}` document the field without forking
/// `Pet` into a second type.
fn property_annotations(view: &mut View, resolved: &ResolvedDocument, name: &str, id: SchemaId) {
    let Schema::Object(property) = resolved.schema(id) else {
        return;
    };
    let docs = Docs {
        title: property.title.clone(),
        description: property.description.clone(),
        deprecated: property.deprecated.unwrap_or(false),
    };
    if !docs.is_empty() {
        view.property_docs.entry(name.to_owned()).or_insert(docs);
    }
    let (read_only, write_only) = access(resolved, id);
    if read_only {
        view.read_only.insert(name.to_owned());
    }
    if write_only {
        view.write_only.insert(name.to_owned());
    }
}

/// Whether the schema of a property marks it `readOnly` and whether it marks it `writeOnly`.
///
/// JSON Schema collects an annotation from each schema that applies to the value, and reads one of
/// these two as set where any of them sets it: the schema itself, what it refers to, the members
/// of its `allOf` and what it admits beside `null`.
fn access(resolved: &ResolvedDocument, id: SchemaId) -> (bool, bool) {
    let (mut read_only, mut write_only) = (false, false);
    let mut pending = vec![id];
    let mut seen = BTreeSet::new();
    while let Some(id) = pending.pop() {
        let Schema::Object(schema) = resolved.schema(id) else {
            continue;
        };
        if seen.insert(id) {
            read_only |= schema.read_only == Some(true);
            write_only |= schema.write_only == Some(true);
            pending.extend(resolved.follow(id));
            pending.extend(schema.all_of.iter().flatten());
            for branches in [&schema.any_of, &schema.one_of].into_iter().flatten() {
                if let [first, second] = *branches.as_slice() {
                    let null = |id| is_null(resolved, id);
                    match (null(first), null(second)) {
                        (false, true) => pending.push(first),
                        (true, false) => pending.push(second),
                        (true, true) | (false, false) => {}
                    }
                }
            }
        }
    }
    (read_only, write_only)
}

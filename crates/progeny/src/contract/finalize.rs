//! The last phase: cycles broken, derives ruled on, serde strategy decided, records frozen.
//!
//! Nothing runs after this. That is the point: the two historical bugs both needed a phase that
//! could change a serde-relevant fact *after* eligibility had been computed, and there is no such
//! phase here — [`run`] consumes the provisional contracts and the caller's configuration together
//! and returns records with private fields.

use std::collections::{BTreeMap, BTreeSet};

use super::dedup::references_mut;
use super::lower::Provisional;
use super::{
    ContractKind, Contracts, DeserStrategy, Form, Format, Presence, SkipRule, TypeContract,
    TypeIndex, TypeRef,
};
use crate::config::{Config, Derive, MapKind, SerdeImpl, UnknownFields};
use crate::diag::{Action, BreakageClass, Ctx, Diagnostic, RejectError, RejectKind};
use crate::schema::cycles::Sccs;

/// The derives every generated type gets, whatever the caller asks for.
///
/// Two, deliberately. Each derive is function bodies the consumer compiles, and compile cost is a
/// property of the product rather than of progeny; anything beyond `Clone` and `Debug` is something
/// a caller can ask for by name.
pub(crate) const BASE: [Derive; 2] = [Derive::Clone, Derive::Debug];

/// Whether `contract` is the generator's lenient read form of a type a caller builds.
///
/// The configuration names the type a caller builds, so a named derive its read form cannot take,
/// such as `Copy` beside the map that keeps undeclared members, is reported and left off there,
/// while the type a request sends still has to take it.
/// That read form is a read twin, or a type only responses reach whose multipart form a request
/// sends.
fn is_read_form(
    contract: &Provisional,
    index: usize,
    multipart: &BTreeMap<TypeIndex, TypeIndex>,
) -> bool {
    let here = TypeIndex(u32::try_from(index).unwrap_or(u32::MAX));
    match contract.form {
        Form::Lenient { strict: Some(_) } => true,
        Form::Lenient { strict: None } => multipart.values().any(|&ordinary| ordinary == here),
        Form::Strict { .. } | Form::Shared => false,
    }
}

/// Freeze the provisional contracts.
///
/// # Errors
///
/// Returns a rejection when the caller asked, by name, for a derive a type cannot have. A
/// crate-wide request is a preference and gets skipped with a diagnostic; a named one is a stated
/// intent that cannot be honoured, and quietly ignoring it would be the forbidden failure mode
/// applied to the configuration instead of to the document.
///
/// `multipart` maps each multipart form to its ordinary type.
pub(super) fn run(
    mut types: Vec<Provisional>,
    config: &Config,
    multipart: &BTreeMap<TypeIndex, TypeIndex>,
    ctx: &mut Ctx,
) -> Result<Contracts, RejectError> {
    super::cycle::normalize(&mut types, ctx);
    promote_recursive_aliases(&mut types);
    box_enum_payloads(&mut types);
    break_cycles(&mut types);
    reopen_nullable_members(&mut types);

    let mut extensions = super::select::run(&types, config)?;
    let mut derives = asked_derives(&types, config, multipart, ctx)?;
    derive_what_types_hold(&types, &mut derives);
    let mut frozen = Vec::with_capacity(types.len());
    for ((index, contract), derives) in types.iter().enumerate().zip(derives) {
        let attributes_read = extensions
            .attributes_read
            .get(index)
            .copied()
            .unwrap_or(false);
        frozen.push(TypeContract {
            rust_name: contract.rust_name.clone(),
            docs: contract.docs.clone(),
            deser: decide(
                &contract.kind,
                contract.unknown_fields,
                config,
                attributes_read,
            ),
            kind: contract.kind.clone(),
            unknown_fields: contract.unknown_fields,
            derives: derives.into_iter().collect(),
            extra_derives: extensions
                .derives
                .get_mut(index)
                .map(std::mem::take)
                .unwrap_or_default(),
            json_schema: extensions.json_schema.get(index).cloned().flatten(),
            form: contract.form,
            origin: contract.origin.clone(),
        });
    }
    Ok(Contracts {
        types: frozen,
        by_shape: BTreeMap::new(),
        multipart: BTreeMap::new(),
        collapses: Vec::new(),
        twins: BTreeMap::new(),
    })
}

/// What each type derives because every type does or because the configuration asks for it, with
/// what those derives need on the same type.
///
/// # Errors
///
/// Returns a rejection for a named request that the type cannot honour.
fn asked_derives(
    types: &[Provisional],
    config: &Config,
    multipart: &BTreeMap<TypeIndex, TypeIndex>,
    ctx: &mut Ctx,
) -> Result<Vec<BTreeSet<Derive>>, RejectError> {
    let supported = supported_derives(types, config);
    let mut all = Vec::with_capacity(types.len());
    for ((index, contract), available) in types.iter().enumerate().zip(supported) {
        let mut derives = BTreeSet::from(BASE);
        // A struct a response decodes into always has a `Default`: every member of a read form
        // is optional, and a shared struct is shared because nothing in it is required, so there
        // is always one, and it is what lets a server or a test build a response value out of
        // only the members it means to set. Always derivable — an `Option` defaults whatever it
        // holds — so no configuration can ask for something this cannot honour.
        if matches!(contract.form, Form::Lenient { .. } | Form::Shared)
            && matches!(contract.kind, ContractKind::Struct { .. })
            && available.contains(&Derive::Default)
        {
            derives.insert(Derive::Default);
        }
        let origin = contract.origin.to_string();
        let named = config.named_derives(contract.component.as_deref(), &origin);
        let requested: BTreeSet<Derive> = named
            .into_iter()
            .flatten()
            .chain(&config.derives)
            .copied()
            .collect();
        for derive in requested {
            if available.contains(&derive) {
                derives.insert(derive);
                derives.extend(derive.needs());
            }
            // A request the type already meets, such as one of the base derives, is satisfied.
            if derives.contains(&derive) {
                continue;
            }
            let detail = if named.is_none_or(|named| !named.contains(&derive)) {
                format!(
                    "the configuration asks every type to derive `{}`; this one cannot, so it was \
                     left off",
                    derive.name()
                )
            } else if is_read_form(contract, index, multipart) {
                format!(
                    "the configuration asks for `{}` by name; this read form of the type cannot \
                     take it, so it was left off here and kept on the form a request sends",
                    derive.name()
                )
            } else {
                return Err(RejectError::new(
                    RejectKind::UnsatisfiableConfig,
                    format!(
                        "`{}` cannot derive `{}`, and the configuration asks for it by name",
                        contract.rust_name,
                        derive.name()
                    ),
                )
                .at(contract.origin.clone()));
            };
            ctx.report(Diagnostic::new(
                BreakageClass::UnsatisfiableDerive,
                Action::Warn,
                contract.origin.clone(),
                detail,
            ));
        }
        all.push(derives);
    }
    Ok(all)
}

/// Give each type a type holds the derives that the outer one does not compile without.
///
/// They can all take them, because a type supports a derive only where what it holds does.
fn derive_what_types_hold(types: &[Provisional], derives: &mut [BTreeSet<Derive>]) {
    let mut pending: Vec<(usize, Derive)> = Vec::new();
    for (index, derives) in derives.iter().enumerate() {
        // Every type has the base ones.
        let added = derives.iter().filter(|derive| !BASE.contains(derive));
        pending.extend(added.map(|&derive| (index, derive)));
    }
    while let Some((index, derive)) = pending.pop() {
        let Some(contract) = types.get(index) else {
            continue;
        };
        let mut held = Vec::new();
        for ty in contract.kind.references() {
            needing(derive, ty, &mut held);
        }
        for index in held.into_iter().map(TypeIndex::index) {
            if derives
                .get_mut(index)
                .is_some_and(|inner| inner.insert(derive))
            {
                pending.push((index, derive));
            }
        }
    }
}

/// The named types that need `derive` for `ty` to have it.
fn needing(derive: Derive, ty: &TypeRef, out: &mut Vec<TypeIndex>) {
    match ty {
        TypeRef::Named(index) => out.push(*index),
        // Each has a `Default` whatever it holds: the empty or absent one.
        TypeRef::Vec(_) | TypeRef::Map(_) | TypeRef::Option(_) | TypeRef::Presence(_)
            if derive == Derive::Default => {}
        TypeRef::Vec(inner)
        | TypeRef::Map(inner)
        | TypeRef::Option(inner)
        | TypeRef::Presence(inner)
        | TypeRef::Boxed(inner)
        | TypeRef::Array(inner, _) => needing(derive, inner, out),
        TypeRef::Tuple(items) => {
            for item in items {
                needing(derive, item, out);
            }
        }
        TypeRef::Unit
        | TypeRef::Bool
        | TypeRef::Integer(_)
        | TypeRef::F64
        | TypeRef::String
        | TypeRef::Format(_)
        | TypeRef::Upload
        | TypeRef::Value => {}
    }
}

/// **The eligibility function.** Exhaustive, with no wildcard arm.
///
/// Adding a variant to [`ContractKind`] or [`UnknownFields`] breaks this function's compilation
/// until someone rules on it, which is the mechanism behind "a new serde option fails to compile
/// until it has been ruled on". The rulings themselves come from measurement (`04-render.md`): a
/// struct's derive expands to 9 function bodies and a fieldless enum's to 8 and climbing, while an
/// untagged enum's expands to 1 — so converting a union would *cost* compile time rather than save
/// it, and unions stay derived on purpose.
///
/// `attributes_read` is a caller's ruling that some derive on this type reads `#[serde(...)]`
/// attributes. Such a type takes the escape hatch's ruling, the one strategy where the attributes
/// are the wire contract; the two kinds the hatch still writes by hand were refused before this
/// ran, in [`super::select`].
fn decide(
    kind: &ContractKind,
    unknown_fields: UnknownFields,
    config: &Config,
    attributes_read: bool,
) -> DeserStrategy {
    let serde_impl = if attributes_read {
        SerdeImpl::DeriveAlways
    } else {
        config.serde_impl
    };
    match serde_impl {
        // The escape hatch. Every corpus document is generated both ways from stage 8 on, because
        // an escape hatch nobody runs is not one — the first corpus run in the other mode failed on
        // all eight tier documents. One kind is exempt from it: a carried-tag enum has no derive
        // encoding at all — see [`DeserStrategy::HandWrittenCarriedTag`] — so it takes the
        // hand-written path under both configurations, and the differential harness compares two
        // renderings that are identical there by construction.
        SerdeImpl::DeriveAlways => match kind {
            ContractKind::CarriedTagEnum { .. } => DeserStrategy::HandWrittenCarriedTag,
            // The second exemption. A string enum is open: a string the description does not
            // list is kept verbatim in the fallback variant and written back unchanged. serde's
            // enum repertoire has no encoding for that — `#[serde(other)]` drops the value and
            // `untagged` needs a second type — and reading and writing the enum *as a string*
            // needs no self-describing format, so the hatch concedes nothing by taking it.
            ContractKind::StringEnum { .. } => DeserStrategy::HandWrittenFieldless,
            // The third, for the reason [`DeserStrategy::HandWrittenKeyed`] gives.
            ContractKind::KeyedEnum { .. } => DeserStrategy::HandWrittenKeyed,
            ContractKind::Struct { .. }
            | ContractKind::Enum { .. }
            | ContractKind::TaggedEnum { .. }
            | ContractKind::Newtype { .. }
            | ContractKind::Tuple { .. }
            | ContractKind::Alias { .. } => DeserStrategy::Derive,
        },
        SerdeImpl::HandWrittenWhereEligible => match kind {
            ContractKind::StringEnum { .. } => DeserStrategy::HandWrittenFieldless,
            // The one flattened member a struct can have is its capture map or the union beside
            // its members, and the buffer is the natural place to fill either from: once the
            // declared names are taken, what is left is exactly what that member holds.
            ContractKind::Struct { .. } => DeserStrategy::HandWrittenBuffered {
                unknown: unknown_fields,
            },
            // Data-carrying enums, wrappers, tuples and aliases: all derived in v1. A tagged
            // union could not take the buffered path even if the measurement changed: consuming
            // the tag means one member is gone before assignment starts, a notion the buffered
            // deserializer does not have.
            ContractKind::KeyedEnum { .. } => DeserStrategy::HandWrittenKeyed,
            ContractKind::Enum { .. }
            | ContractKind::TaggedEnum { .. }
            | ContractKind::Newtype { .. }
            | ContractKind::Tuple { .. }
            | ContractKind::Alias { .. } => DeserStrategy::Derive,
            ContractKind::CarriedTagEnum { .. } => DeserStrategy::HandWrittenCarriedTag,
        },
    }
}

/// Give an `Option` to every nullable member whose type does not spell one.
///
/// A required member that may be `null` is read and written as an `Option`, `None` for the
/// `null`, and is kept as it is in a read form rather than made optional.
/// One that is required in the other direction only is an `Option` as well, `None` for both.
/// Lowering spells its type as the nullable shape it names, which is an `Option` itself or an
/// alias of one; two passes can take that `Option` away afterwards.
/// A cycle of wrappers whose only way out is `null` becomes `()`, and a recursive alias becomes a
/// newtype around its `Option`.
/// Both still read `null`, but not as the `Option` a nullable member is read into, so the member
/// names an `Option` of its type instead, which reads and writes the same `null`.
/// It runs once every pass that retypes a contract has, so it judges the types as rendered, and
/// on both halves of a twin alike, so the conversion between them stays a field-by-field one.
fn reopen_nullable_members(types: &mut [Provisional]) {
    let mut closed = Vec::new();
    for (owner, contract) in types.iter().enumerate() {
        let ContractKind::Struct { fields } = &contract.kind else {
            continue;
        };
        for (position, field) in fields.iter().enumerate() {
            let an_option = match field.presence {
                Presence::Nullable => true,
                Presence::OptionalNullable => field.skip_serializing_if == SkipRule::WhenNone,
                Presence::Required | Presence::Optional => false,
            };
            if an_option && !matches!(unaliased(types, &field.ty), TypeRef::Option(_)) {
                closed.push((owner, position));
            }
        }
    }
    for (owner, position) in closed {
        if let Some(Provisional {
            kind: ContractKind::Struct { fields },
            ..
        }) = types.get_mut(owner)
            && let Some(field) = fields.get_mut(position)
        {
            field.ty = TypeRef::Option(Box::new(std::mem::replace(&mut field.ty, TypeRef::Unit)));
        }
    }
}

/// The type a reference spells once every alias it names is replaced by what it names.
fn unaliased<'a>(types: &'a [Provisional], ty: &'a TypeRef) -> &'a TypeRef {
    let mut current = ty;
    let mut followed = BTreeSet::new();
    while let TypeRef::Named(index) = current
        && followed.insert(*index)
        && let Some(ContractKind::Alias { target }) =
            types.get(index.index()).map(|contract| &contract.kind)
    {
        current = target;
    }
    current
}

/// A type alias cannot be recursive at all in Rust — not even through a `Vec`, which would be fine
/// for a struct. An alias caught in a cycle of aliases becomes a newtype, which is the same wire
/// format with a name Rust can expand.
fn promote_recursive_aliases(types: &mut [Provisional]) {
    let mut edges = Vec::new();
    for (index, contract) in types.iter().enumerate() {
        let ContractKind::Alias { target } = &contract.kind else {
            continue;
        };
        let mut reached = Vec::new();
        target.reaches(false, &mut reached);
        for (to, _) in reached {
            let is_alias = types
                .get(to.index())
                .is_some_and(|it| matches!(it.kind, ContractKind::Alias { .. }));
            if is_alias && let Ok(from) = u32::try_from(index) {
                edges.push((from, to.raw()));
            }
        }
    }
    let cycles = Sccs::of(types.len(), &edges);
    for (index, contract) in types.iter_mut().enumerate() {
        if !cycles.recursive(index) {
            continue;
        }
        if let ContractKind::Alias { target } = &contract.kind {
            contract.kind = ContractKind::Newtype {
                inner: target.clone(),
            };
        }
    }
}

/// Put every enum payload that holds a value behind a `Box`.
///
/// An enum is as large as its largest variant, so an unboxed payload makes every value of the
/// enum as large as that payload, and makes the enum's size and API change with the payload's
/// configured representation.
/// Boxing each one uniformly keeps the enum small whatever its variants hold.
/// It runs before [`break_cycles`], which then sees these payloads as the indirections they are
/// and boxes no struct member on a cycle that already passes through one.
fn box_enum_payloads(types: &mut [Provisional]) {
    for contract in types {
        match contract.kind {
            ContractKind::Enum { .. }
            | ContractKind::TaggedEnum { .. }
            | ContractKind::CarriedTagEnum { .. }
            | ContractKind::KeyedEnum { .. } => {}
            ContractKind::Struct { .. }
            | ContractKind::StringEnum { .. }
            | ContractKind::Newtype { .. }
            | ContractKind::Tuple { .. }
            | ContractKind::Alias { .. } => continue,
        }
        // A unit payload is a variant without a value, which has nothing to box.
        for ty in references_mut(&mut contract.kind) {
            if *ty != TypeRef::Unit {
                *ty = TypeRef::Boxed(Box::new(std::mem::replace(ty, TypeRef::Unit)));
            }
        }
    }
}

/// Put a `Box` on every reference that closes a cycle without already indirecting.
///
/// The graph that matters is the *type* graph, not the schema graph: merging and deduplication both
/// reshape it, so a decision taken from the schema graph would over-approximate and emit boxes
/// nothing needs. Edges are chosen in a fixed order — by the names involved — so the same document
/// always boxes the same field, which is what makes checked-in output reviewable. rustc's E0072 is
/// the backstop: a miss is loud, never silently wrong.
fn break_cycles(types: &mut [Provisional]) {
    // Each round boxes at least one edge and never adds one, so the number of unboxed direct edges
    // strictly decreases; the bound is the belt-and-braces guard.
    for _ in 0..types.len().saturating_add(1) {
        let mut edges = Vec::new();
        for (index, contract) in types.iter().enumerate() {
            let Ok(from) = u32::try_from(index) else {
                continue;
            };
            for ty in contract.kind.references() {
                let mut reached = Vec::new();
                ty.reaches(false, &mut reached);
                for (to, indirect) in reached {
                    if !indirect {
                        edges.push((from, to.raw()));
                    }
                }
            }
        }
        let cycles = Sccs::of(types.len(), &edges);
        let Some((from, to)) = smallest_closing_edge(types, &edges, &cycles) else {
            return;
        };
        if let Some(contract) = types.get_mut(from as usize) {
            for ty in references_mut(&mut contract.kind) {
                if box_target(ty, TypeIndex(to)) {
                    break;
                }
            }
        }
    }
}

/// The edge to break, chosen so the choice is reproducible.
///
/// Preference order: an edge out of something other than an alias first (an alias can hold a `Box`,
/// but a struct field reads better with one), then by the two type names.
fn smallest_closing_edge(
    types: &[Provisional],
    edges: &[(u32, u32)],
    cycles: &Sccs,
) -> Option<(u32, u32)> {
    let mut closing: Vec<(bool, String, String, u32, u32)> = edges
        .iter()
        .filter(|&&(from, to)| {
            cycles.together(from as usize, to as usize) && cycles.recursive(from as usize)
        })
        .map(|&(from, to)| {
            let alias = types
                .get(from as usize)
                .is_some_and(|it| matches!(it.kind, ContractKind::Alias { .. }));
            let name_of = |index: u32| {
                types
                    .get(index as usize)
                    .map_or_else(String::new, |it| it.rust_name.to_string())
            };
            (alias, name_of(from), name_of(to), from, to)
        })
        .collect();
    closing.sort();
    closing.first().map(|&(_, _, _, from, to)| (from, to))
}

/// Wrap the first direct reference to `target` in a `Box`.
fn box_target(ty: &mut TypeRef, target: TypeIndex) -> bool {
    match ty {
        TypeRef::Named(index) if *index == target => {
            *ty = TypeRef::Boxed(Box::new(TypeRef::Named(target)));
            true
        }
        TypeRef::Option(inner) | TypeRef::Presence(inner) | TypeRef::Array(inner, _) => {
            box_target(inner, target)
        }
        TypeRef::Tuple(items) => items.iter_mut().any(|item| box_target(item, target)),
        // Already indirect, so nothing here closes a cycle.
        _ => false,
    }
}

/// Which of the optional derives each type can actually have.
///
/// A fixed point, because support is contagious: a struct can be `Eq` only if every type it holds
/// can be, and that includes types that hold it back. Every round can only remove support, so it
/// settles.
fn supported_derives(types: &[Provisional], config: &Config) -> Vec<BTreeSet<Derive>> {
    let optional = [
        Derive::PartialEq,
        Derive::Eq,
        Derive::Hash,
        Derive::PartialOrd,
        Derive::Ord,
        Derive::Default,
        Derive::Copy,
    ];
    let mut supported: Vec<BTreeSet<Derive>> = types
        .iter()
        .map(|_| optional.iter().copied().collect())
        .collect();

    for _ in 0..=types.len() {
        let mut changed = false;
        for (index, contract) in types.iter().enumerate() {
            let mut still = BTreeSet::new();
            for &derive in &optional {
                if holds(derive, contract, &supported, config) {
                    still.insert(derive);
                }
            }
            if let Some(slot) = supported.get_mut(index)
                && *slot != still
            {
                *slot = still;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    supported
}

/// Whether one type can have one derive, given what its neighbours can have.
fn holds(
    derive: Derive,
    contract: &Provisional,
    supported: &[BTreeSet<Derive>],
    config: &Config,
) -> bool {
    if derive == Derive::Default {
        return defaults(contract, supported, config);
    }
    // The fallback variants hold what no reference lists: a `String` in a string enum, a
    // `serde_json::Value` in a union. Both are judged as the types they are.
    let fallback = match &contract.kind {
        ContractKind::StringEnum { .. } => Some(TypeRef::String),
        ContractKind::Enum { .. }
        | ContractKind::TaggedEnum { .. }
        | ContractKind::CarriedTagEnum { .. }
        | ContractKind::KeyedEnum { .. } => Some(TypeRef::Value),
        ContractKind::Struct { .. }
        | ContractKind::Newtype { .. }
        | ContractKind::Tuple { .. }
        | ContractKind::Alias { .. } => None,
    };
    contract
        .kind
        .references()
        .into_iter()
        .chain(fallback.as_ref())
        .all(|ty| carries(derive, ty, supported, config))
}

/// Whether a type reference is compatible with a derive.
fn carries(derive: Derive, ty: &TypeRef, supported: &[BTreeSet<Derive>], config: &Config) -> bool {
    match ty {
        TypeRef::Named(index) => supported
            .get(index.index())
            .is_some_and(|set| set.contains(&derive)),
        // `serde_json::Value` orders nothing, but it is `Eq` and `Hash`: its number type
        // compares floats by their bits, which is what the crate promises.
        TypeRef::Value => matches!(
            derive,
            Derive::PartialEq | Derive::Eq | Derive::Hash | Derive::Default
        ),
        TypeRef::F64 => !matches!(derive, Derive::Eq | Derive::Ord | Derive::Hash),
        // A `String`, and `support::Upload` (a `Vec<u8>` plus options): everything but `Copy`.
        TypeRef::String | TypeRef::Upload => derive != Derive::Copy,
        TypeRef::Format(format) => format_carries(derive, *format, config),
        // A `Vec`, a map and an `Option` have a `Default` whatever they hold: the empty one.
        TypeRef::Vec(inner) => {
            derive != Derive::Copy
                && (derive == Derive::Default || carries(derive, inner, supported, config))
        }
        TypeRef::Map(inner) => {
            if derive == Derive::Copy {
                return false;
            }
            // Only `BTreeMap` is ordered and hashable; the other two are the caller's choice and
            // they take these derives away from every type that holds one.
            if matches!(derive, Derive::Ord | Derive::PartialOrd | Derive::Hash)
                && config.map != MapKind::BTreeMap
            {
                return false;
            }
            derive == Derive::Default || carries(derive, inner, supported, config)
        }
        // An `Option` and a `Presence` default to their absent state whatever they hold.
        TypeRef::Option(inner) | TypeRef::Presence(inner) => {
            derive == Derive::Default || carries(derive, inner, supported, config)
        }
        TypeRef::Array(inner, _) => carries(derive, inner, supported, config),
        TypeRef::Boxed(inner) => {
            derive != Derive::Copy && carries(derive, inner, supported, config)
        }
        TypeRef::Tuple(items) => items
            .iter()
            .all(|item| carries(derive, item, supported, config)),
        TypeRef::Unit | TypeRef::Bool | TypeRef::Integer(_) => true,
    }
}

fn format_carries(derive: Derive, format: Format, config: &Config) -> bool {
    if derive != Derive::Default {
        return derive != Derive::Copy;
    }
    match format {
        Format::DateTime | Format::Date | Format::Time => matches!(
            config.formats.date_time,
            crate::config::DateTimeCrate::String
        ),
        Format::Uuid => matches!(config.formats.uuid, crate::config::UuidCrate::String),
        Format::Base64 | Format::Binary => true,
        Format::Ip | Format::Ipv4 | Format::Ipv6 => false,
    }
}

/// Whether a type can have a `Default`.
///
/// An enum cannot: nothing in the document says which variant is the default one, and picking the
/// first would be progeny inventing a fact.
fn defaults(contract: &Provisional, supported: &[BTreeSet<Derive>], config: &Config) -> bool {
    match &contract.kind {
        ContractKind::Enum { .. }
        | ContractKind::TaggedEnum { .. }
        | ContractKind::CarriedTagEnum { .. }
        | ContractKind::KeyedEnum { .. }
        | ContractKind::StringEnum { .. } => false,
        ContractKind::Struct { fields } => fields
            .iter()
            .all(|field| carries(Derive::Default, &field.ty, supported, config)),
        ContractKind::Newtype { inner } | ContractKind::Alias { target: inner } => {
            carries(Derive::Default, inner, supported, config)
        }
        ContractKind::Tuple { items } => items
            .iter()
            .all(|item| carries(Derive::Default, item, supported, config)),
    }
}

#[cfg(test)]
mod tests {
    use color_eyre::eyre;
    use serde_json::json;

    use super::decide;
    use crate::config::{Config, SerdeImpl, UnknownFields};
    use crate::contract::tests::{contracts_of, named, with_schemas};
    use crate::contract::{
        ContractKind, DeserStrategy, Presence, StringVariant, TypeRef, name::RustIdent,
    };

    /// A required member typed by an alias of a nullable list of itself is nullable, and the
    /// alias is recursive, so it becomes a newtype around its `Option`.
    /// The member names an `Option` of the newtype, which is what a nullable member is read
    /// into, and its read twin keeps it so.
    #[test_util::test]
    fn a_nullable_member_whose_alias_became_a_newtype_names_an_option_of_it() {
        let document = with_schemas(json!({
            "C": {"oneOf": [{"$ref": "#/components/schemas/D"}]},
            "D": {"type": ["array", "null"], "items": {"$ref": "#/components/schemas/C"}},
            "Holder": {"type": "object", "required": ["a", "label"], "properties": {
                "a": {"$ref": "#/components/schemas/C"},
                "label": {"type": "string"},
            }},
        }));
        let (contracts, _) = contracts_of(document, &Config::default())?;
        assert!(
            matches!(named(&contracts, "C")?.kind(), ContractKind::Newtype { .. }),
            "{:?}",
            named(&contracts, "C")?.kind()
        );
        let ContractKind::Struct { fields } = named(&contracts, "Holder")?.kind() else {
            eyre::bail!("`Holder` is a struct");
        };
        let member = fields
            .iter()
            .find(|field| field.wire_name == "a")
            .ok_or_else(|| eyre::eyre!("the `a` member"))?;
        assert_eq!(member.presence, Presence::Nullable);
        assert!(
            matches!(&member.ty, TypeRef::Option(inner) if matches!(**inner, TypeRef::Named(_))),
            "{:?}",
            member.ty
        );
    }

    fn hand_written() -> Config {
        Config {
            serde_impl: SerdeImpl::HandWrittenWhereEligible,
            ..Config::default()
        }
    }

    /// The escape hatch, asked for by name.
    ///
    /// It used to ask `Config::default()` and pass because the default *was* the derive. That made
    /// it a test of the default rather than of the hatch, and it broke the moment the default
    /// became the hand-written path — correctly, but for the wrong reason. A caller reaching for
    /// the hatch names it, so this does too.
    #[test]
    fn the_escape_hatch_derives_everything_that_has_a_derive_encoding() {
        let escape = Config {
            serde_impl: SerdeImpl::DeriveAlways,
            ..Config::default()
        };
        assert_eq!(
            decide(
                &ContractKind::Struct { fields: Vec::new() },
                UnknownFields::Ignore,
                &escape,
                false
            ),
            DeserStrategy::Derive,
        );
        // An open string enum has no derive encoding, so it stays hand-written under the hatch
        // — and reads and writes a plain string, which every format has.
        assert_eq!(
            decide(
                &ContractKind::StringEnum {
                    variants: Vec::new(),
                    fallback: RustIdent::variant("Unknown"),
                    any_other: false,
                },
                UnknownFields::Ignore,
                &escape,
                false
            ),
            DeserStrategy::HandWrittenFieldless,
        );
    }

    /// And the default is the fast one, which is the whole point of stage 8.
    ///
    /// Pinned because it is a product decision rather than an implementation detail: a compile-time
    /// saving nobody gets without setting a flag is not a saving. If this ever flips back it should
    /// be somebody's decision, announced by a failing test, rather than a quiet edit to a `#[default]`.
    #[test]
    fn the_default_is_the_hand_written_path() {
        assert_eq!(
            decide(
                &ContractKind::Struct { fields: Vec::new() },
                UnknownFields::Ignore,
                &Config::default(),
                false
            ),
            DeserStrategy::HandWrittenBuffered {
                unknown: UnknownFields::Ignore
            }
        );
    }

    #[test]
    fn the_two_paths_measurement_justifies_are_the_two_that_are_taken() {
        let plain = ContractKind::Struct { fields: Vec::new() };
        assert_eq!(
            decide(&plain, UnknownFields::Ignore, &hand_written(), false),
            DeserStrategy::HandWrittenBuffered {
                unknown: UnknownFields::Ignore
            }
        );
        let strings = ContractKind::StringEnum {
            variants: vec![StringVariant {
                rust_name: RustIdent::variant("a"),
                wire_name: "a".to_owned(),
            }],
            fallback: RustIdent::variant("Unknown"),
            any_other: false,
        };
        assert_eq!(
            decide(&strings, UnknownFields::Ignore, &hand_written(), false),
            DeserStrategy::HandWrittenFieldless
        );
    }

    /// Capturing is a buffered-path policy like the other two: the leftovers the buffer holds
    /// once the declared names are taken are the capture map.
    #[test]
    fn capturing_unknown_members_stays_on_the_buffered_path() {
        let kind = ContractKind::Struct { fields: Vec::new() };
        assert_eq!(
            decide(&kind, UnknownFields::Capture, &hand_written(), false),
            DeserStrategy::HandWrittenBuffered {
                unknown: UnknownFields::Capture
            }
        );
    }

    #[test]
    fn a_union_stays_derived_because_converting_it_would_cost_compile_time() {
        for kind in [
            ContractKind::Enum {
                variants: Vec::new(),
                fallback: RustIdent::variant("Unknown"),
            },
            ContractKind::TaggedEnum {
                tag: "kind".to_owned(),
                variants: Vec::new(),
                fallback: RustIdent::variant("Unknown"),
            },
        ] {
            assert_eq!(
                decide(&kind, UnknownFields::Ignore, &hand_written(), false),
                DeserStrategy::Derive,
                "{kind:?} took a hand-written path"
            );
        }
    }
}

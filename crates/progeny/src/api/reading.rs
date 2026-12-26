//! How a generated server reads a value that arrived as text: the plan for each position.
//!
//! A URL, a form body and a multipart body carry no types.
//! Whether a piece of text is the value itself or the spelling of a number, a boolean or a
//! compound is a fact about the type at that position *and* about how the client wrote it, so the
//! plan is decided here, from both, and shipped to the server's `support::Reading` as data.
//!
//! The plan is exact at the leaves: a position typed as a string keeps its text whatever its
//! siblings need.
//! It follows the type's structure only as deep as the wire does.
//! A parameter, and each member of a form or multipart body, arrives with its own compound level
//! rebuilt from the wire — an array split or repeated, an object rebuilt from `deepObject` or a
//! flat `form` spelling — and every compound below that level was written as one JSON text, which
//! is read once as [`Reading::Spelled`].
//! The exception is an object within a `deepObject`, whose members go on in brackets.
//! Its type has one plan, which every position of the type shares.
//!
//! Aliases, newtypes and flattened unions add no level, so the plan follows them by name, and a
//! name it meets again on the same path is a cycle, which reads as [`Reading::Spelled`].

use std::collections::{BTreeMap, BTreeSet};

use crate::api::{FormSpec, PartKind, PartSpec, Style};
use crate::contract::{
    Capture, ContractKind, Contracts, FieldContract, TypeContract, TypeIndex, TypeRef,
};

/// Which compounds the wire spells out, so that they arrive rebuilt rather than as JSON text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Levels {
    /// So many within each other, lists and objects alike.
    Counted(u8),
    /// Every object, and no list: the brackets of a `deepObject`.
    ///
    /// The brackets end after some levels, and an object below them arrives as its JSON text, which
    /// a position that expects an object reads as well.
    Brackets,
}

/// The compound levels a parameter rebuilds from the wire: its own.
const PARAMETER_LEVELS: Levels = Levels::Counted(1);

/// The compound levels a form or multipart body rebuilds from the wire: the body's own object,
/// and each declared member's own level.
const BODY_LEVELS: Levels = Levels::Counted(2);

/// What is left of [`BODY_LEVELS`] for a member.
const MEMBER_LEVELS: Levels = Levels::Counted(1);

impl Levels {
    /// What is left within a list, when one arrives as a list.
    fn in_list(self) -> Option<Self> {
        match self {
            Self::Counted(levels) => levels.checked_sub(1).map(Self::Counted),
            Self::Brackets => None,
        }
    }

    /// What is left within an object, when one arrives as an object.
    fn in_object(self) -> Option<Self> {
        match self {
            Self::Counted(levels) => levels.checked_sub(1).map(Self::Counted),
            Self::Brackets => Some(self),
        }
    }
}

/// How the generated server reads one position's text back into the value the description types.
///
/// The model of `support::Reading`, which the server renderer writes out as tokens position by
/// position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Reading {
    /// The value as it arrived: a string leaf, a multipart file or JSON part, a JSON-content
    /// parameter.
    Keep,
    /// The JSON value the text spells, where the type cannot say whether the text is a string, or
    /// where the client wrote a whole compound as one JSON text.
    Spelled,
    /// An array whose elements each read by the row.
    Items(Box<Reading>),
    /// An array read position by position.
    Tuple(Vec<Reading>),
    /// An object whose members each read by the row that names them, and by `others` where no row
    /// does.
    Object {
        members: Vec<MemberReading>,
        others: Box<Reading>,
    },
    /// A compound that arrives either as one JSON text of the whole value, which is parsed once and
    /// read no further, or already rebuilt, which reads by the row.
    Whole(Box<Reading>),
    /// The plan of an object type within the brackets of a `deepObject`, which [`shared`] holds.
    ///
    /// By name, because a type can hold itself, and hold another in more ways than fit in a file.
    Shared(TypeIndex),
}

impl Reading {
    /// Adds the types that this plan leaves to [`shared`].
    fn collect_shared(&self, names: &mut Vec<TypeIndex>) {
        match self {
            Self::Keep | Self::Spelled => {}
            Self::Items(row) | Self::Whole(row) => row.collect_shared(names),
            Self::Tuple(rows) => rows.iter().for_each(|row| row.collect_shared(names)),
            Self::Object { members, others } => {
                for member in members {
                    member.reading.collect_shared(names);
                }
                others.collect_shared(names);
            }
            Self::Shared(index) => names.push(*index),
        }
    }
}

/// One named member's row in a [`Reading::Object`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MemberReading {
    /// The member's exact name on the wire.
    pub(crate) wire_name: String,
    pub(crate) reading: Reading,
}

/// The plan for a parameter of type `ty` that the style rows read from text.
///
/// A parameter declared with a JSON `content` is not one of these: its text is parsed as JSON
/// before the plan runs, so it reads [`Reading::Keep`].
pub(crate) fn parameter(ty: &TypeRef, style: Style, contracts: &Contracts) -> Reading {
    let levels = if style == Style::DeepObject {
        Levels::Brackets
    } else {
        PARAMETER_LEVELS
    };
    Plan { contracts }.of(ty, levels)
}

/// The plans of the types that `readings` name, and of those that these name in turn.
pub(crate) fn shared<'a>(
    readings: impl IntoIterator<Item = &'a Reading>,
    contracts: &Contracts,
) -> BTreeMap<TypeIndex, Reading> {
    let mut left = Vec::new();
    for reading in readings {
        reading.collect_shared(&mut left);
    }
    let mut shared = BTreeMap::new();
    while let Some(index) = left.pop() {
        if shared.contains_key(&index) {
            continue;
        }
        let ty = TypeRef::Named(index);
        let plan = contracts
            .underlying(&ty)
            .map_or(Reading::Spelled, |(_, ty)| {
                Plan { contracts }.written_out(ty, Levels::Brackets)
            });
        plan.collect_shared(&mut left);
        shared.insert(index, plan);
    }
    shared
}

/// The plan for an `application/x-www-form-urlencoded` body of type `ty`.
///
/// A captured member has no row in the form table, and the client writes it as the query rule's
/// default — one raw occurrence per element of a list, the JSON text of an object — so it reads by
/// its value type at a member's level, exactly as a declared member does.
/// A declared member whose row in `specs` is a `deepObject` reads like such a parameter.
pub(crate) fn form(ty: &TypeRef, specs: &[FormSpec], contracts: &Contracts) -> Reading {
    Plan { contracts }.body(ty, specs, Arrival::Rebuilt(MEMBER_LEVELS))
}

/// The plan for a `multipart/form-data` body of type `ty`, whose declared members' parts are
/// `parts`.
///
/// A file part arrives as the object an `Upload` reads and a JSON part as the value its JSON
/// spells, so both keep what the parser built.
/// A text part that [keeps its text](PartSpec::keeps_text) keeps it in each of its parts.
/// A captured member has no row in the part table, so it reads as one JSON part of the whole value
/// or as repeated parts of a sequence, whichever arrived.
pub(crate) fn multipart(ty: &TypeRef, parts: &[PartSpec], contracts: &Contracts) -> Reading {
    let mut reading = Plan { contracts }.body(ty, &[], Arrival::Whole);
    if let Reading::Object { members, .. } = &mut reading {
        for member in members {
            let Some(part) = parts.iter().find(|part| part.wire_name == member.wire_name) else {
                continue;
            };
            match part.kind {
                PartKind::File | PartKind::Json => member.reading = Reading::Keep,
                PartKind::Text if part.keeps_text && part.repeated => {
                    member.reading = Reading::Items(Box::new(Reading::Keep));
                }
                PartKind::Text if part.keeps_text => member.reading = Reading::Keep,
                PartKind::Text => {}
            }
        }
    }
    reading
}

/// How a member that no row describes reaches the reader.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Arrival {
    /// Rebuilt from the wire like a declared member, with these compound levels left to read
    /// structurally.
    Rebuilt(Levels),
    /// As a multipart member without a row.
    ///
    /// The client writes a compound one as a single JSON part of the whole value, and a foreign
    /// client may send a sequence as repeated parts instead, which the parser rebuilds into an
    /// array of part texts.
    /// The member reads as [`Reading::Whole`] over the plan of one rebuilt level, so either
    /// spelling reads back, and a scalar keeps its exact leaf reading.
    Whole,
}

/// The rows an object position reads its members by, before it becomes a [`Reading::Object`].
#[derive(Debug, Default)]
struct Rows {
    members: Vec<MemberReading>,
    /// The reading of a member no row names, when something captures such members.
    others: Option<Reading>,
}

impl Rows {
    /// The rows of a branch the plan reached again on its own path, which can read anything.
    fn cyclic() -> Self {
        Self {
            members: Vec::new(),
            others: Some(Reading::Spelled),
        }
    }

    fn named(&self, wire_name: &str) -> Option<&Reading> {
        self.members
            .iter()
            .find(|member| member.wire_name == wire_name)
            .map(|member| &member.reading)
    }

    fn into_reading(self) -> Reading {
        Reading::Object {
            members: self.members,
            others: Box::new(self.others.unwrap_or(Reading::Spelled)),
        }
    }
}

struct Plan<'a> {
    contracts: &'a Contracts,
}

impl Plan<'_> {
    fn kind(&self, index: TypeIndex) -> Option<&ContractKind> {
        self.contracts.get(index).map(TypeContract::kind)
    }

    /// A body's plan: its own object's rows, with captured members read by `captured`.
    fn body(&self, ty: &TypeRef, specs: &[FormSpec], captured: Arrival) -> Reading {
        let in_brackets: BTreeSet<&str> = specs
            .iter()
            .filter(|spec| spec.style == Style::DeepObject)
            .map(|spec| spec.wire_name.as_str())
            .collect();
        let declared = |field: &FieldContract| {
            Arrival::Rebuilt(if in_brackets.contains(field.wire_name.as_str()) {
                Levels::Brackets
            } else {
                MEMBER_LEVELS
            })
        };
        match self.contracts.underlying(ty) {
            Some((_, TypeRef::Map(element))) => Reading::Object {
                members: Vec::new(),
                others: Box::new(self.arrived(element, captured)),
            },
            Some((_, TypeRef::Named(index)))
                if let Some(ContractKind::Struct { fields }) = self.kind(*index) =>
            {
                self.struct_rows(fields, declared, captured, &[*index])
                    .into_reading()
            }
            Some((_, ty)) => self.written_out(ty, BODY_LEVELS),
            None => Reading::Spelled,
        }
    }

    /// The plan for a member that reaches the reader by `arrival`.
    fn arrived(&self, ty: &TypeRef, arrival: Arrival) -> Reading {
        match arrival {
            Arrival::Rebuilt(levels) => self.of(ty, levels),
            Arrival::Whole => match self.of(ty, MEMBER_LEVELS) {
                compound @ (Reading::Items(_) | Reading::Tuple(_) | Reading::Object { .. }) => {
                    Reading::Whole(Box::new(compound))
                }
                // A leaf at any level, except that a list a union holds is part of the one text.
                _ => self.of(ty, Levels::Counted(0)),
            },
        }
    }

    /// The plan for a value of type `ty` at a position with `levels` left to read structurally.
    fn of(&self, ty: &TypeRef, levels: Levels) -> Reading {
        let Some((name, ty)) = self.contracts.underlying(ty) else {
            return Reading::Spelled;
        };
        let is_object = match ty {
            TypeRef::Map(_) => true,
            TypeRef::Named(index) => matches!(self.kind(*index), Some(ContractKind::Struct { .. })),
            _ => false,
        };
        match (levels, name) {
            (Levels::Brackets, Some(name)) if is_object => Reading::Shared(name),
            _ => self.written_out(ty, levels),
        }
    }

    /// The plan for a value of the [underlying](Contracts::underlying) type `ty`, which is not left
    /// to [`shared`].
    fn written_out(&self, ty: &TypeRef, levels: Levels) -> Reading {
        match ty {
            // Leaves, exact at any depth
            TypeRef::String | TypeRef::Format(_) | TypeRef::Upload => Reading::Keep,
            // Compounds, each consuming one level
            TypeRef::Vec(element) | TypeRef::Array(element, _) => {
                compound(levels.in_list(), |inner| {
                    Reading::Items(Box::new(self.of(element, inner)))
                })
            }
            TypeRef::Tuple(items) => self.tuple(items, levels),
            TypeRef::Map(element) => compound(levels.in_object(), |inner| Reading::Object {
                members: Vec::new(),
                others: Box::new(self.of(element, inner)),
            }),
            TypeRef::Named(index) => match self.kind(*index) {
                Some(ContractKind::StringEnum { .. }) => Reading::Keep,
                Some(ContractKind::Tuple { items }) => self.tuple(items, levels),
                Some(ContractKind::Struct { fields }) => compound(levels.in_object(), |inner| {
                    self.struct_rows(
                        fields,
                        |_| Arrival::Rebuilt(inner),
                        Arrival::Rebuilt(inner),
                        &[*index],
                    )
                    .into_reading()
                }),
                Some(ContractKind::Enum { .. }) if self.keeps_text(ty, levels) => Reading::Keep,
                // The text could be that of any branch, so a union is the ambiguous leaf.
                _ => Reading::Spelled,
            },
            _ => Reading::Spelled,
        }
    }

    /// Whether every branch of `union` is text, on its own or in a list that arrives rebuilt, so
    /// that the text is the value whichever branch it is.
    fn keeps_text(&self, union: &TypeRef, levels: Levels) -> bool {
        let mut seen = BTreeSet::new();
        let mut rest = vec![(union, levels.in_list().is_some())];
        while let Some((ty, rebuilds_lists)) = rest.pop() {
            match ty {
                TypeRef::Option(inner) | TypeRef::Presence(inner) | TypeRef::Boxed(inner) => {
                    rest.push((inner, rebuilds_lists));
                }
                TypeRef::String | TypeRef::Format(_) => {}
                TypeRef::Vec(element) | TypeRef::Array(element, _) if rebuilds_lists => {
                    rest.push((element, false));
                }
                TypeRef::Tuple(items) if rebuilds_lists => {
                    rest.extend(items.iter().map(|item| (item, false)));
                }
                TypeRef::Named(index) if !seen.insert((*index, rebuilds_lists)) => {}
                TypeRef::Named(index) => match self.kind(*index) {
                    Some(ContractKind::StringEnum { .. }) => {}
                    Some(ContractKind::Tuple { items }) if rebuilds_lists => {
                        rest.extend(items.iter().map(|item| (item, false)));
                    }
                    Some(
                        kind @ (ContractKind::Alias { .. }
                        | ContractKind::Newtype { .. }
                        | ContractKind::Enum { .. }),
                    ) => rest.extend(kind.references().into_iter().map(|ty| (ty, rebuilds_lists))),
                    _ => return false,
                },
                _ => return false,
            }
        }
        true
    }

    fn tuple(&self, items: &[TypeRef], levels: Levels) -> Reading {
        compound(levels.in_list(), |inner| {
            Reading::Tuple(items.iter().map(|item| self.of(item, inner)).collect())
        })
    }

    /// A struct's rows: its declared members read by `declared`, and what its capture holds by
    /// `captured`.
    ///
    /// `path` holds the struct and the names that led to it through flattened unions, which add no
    /// level and so are where a cycle can hide.
    fn struct_rows(
        &self,
        fields: &[FieldContract],
        declared: impl Fn(&FieldContract) -> Arrival,
        captured: Arrival,
        path: &[TypeIndex],
    ) -> Rows {
        let mut rows = Rows {
            members: fields
                .iter()
                .filter(|field| !field.is_capture())
                .map(|field| MemberReading {
                    wire_name: field.wire_name.clone(),
                    reading: self.arrived(&field.ty, declared(field)),
                })
                .collect(),
            others: None,
        };
        let Some(capture) = fields.iter().find(|field| field.is_capture()) else {
            return rows;
        };
        match capture.capture {
            // A map of what the description declared, or of arbitrary JSON where it declared
            // nothing: either way, the map's value type.
            Some(Capture::Declared | Capture::Undeclared) | None => {
                rows.others = Some(match strip(&capture.ty) {
                    TypeRef::Map(element) => self.arrived(element, captured),
                    _ => Reading::Spelled,
                });
            }
            Some(Capture::Union) => {
                let union = self.union_rows(&capture.ty, captured, path);
                for member in union.members {
                    if rows.named(&member.wire_name).is_none() {
                        rows.members.push(member);
                    }
                }
                rows.others = union.others;
            }
        }
        rows
    }

    /// The rows a union flattened beside a struct's members reads the remaining members by.
    ///
    /// Each branch reads a member by its own row for it, or else by its own capture.
    /// A member gets a row only where every branch that reads it at all reads it the same way,
    /// because which branch the payload is cannot be known before it is read.
    /// The others are the branches' captures where those agree, and [`Reading::Spelled`] where
    /// they do not.
    /// A union that dispatches on a tag member matches the tag's text, so that member keeps it
    /// whatever its branches declare.
    fn union_rows(&self, ty: &TypeRef, arrival: Arrival, path: &[TypeIndex]) -> Rows {
        let TypeRef::Named(index) = strip(ty) else {
            return Rows::default();
        };
        if path.contains(index) {
            return Rows::cyclic();
        }
        let path = extended(path, *index);
        let (branches, tag): (Vec<&TypeRef>, Option<&str>) = match self.kind(*index) {
            Some(ContractKind::Enum { variants, .. }) => {
                (variants.iter().map(|variant| &variant.ty).collect(), None)
            }
            Some(ContractKind::TaggedEnum { tag, variants, .. }) => (
                variants.iter().map(|variant| &variant.ty).collect(),
                Some(tag.as_str()),
            ),
            // A payload without the tag is one of the branches no tag names.
            Some(ContractKind::CarriedTagEnum {
                tag,
                variants,
                kinds,
                ..
            }) => (
                variants
                    .iter()
                    .map(|variant| &variant.ty)
                    .chain(kinds.iter().map(|kind| &kind.ty))
                    .collect(),
                Some(tag.as_str()),
            ),
            Some(ContractKind::Alias { target: inner } | ContractKind::Newtype { inner }) => {
                return self.union_rows(inner, arrival, &path);
            }
            _ => return Rows::default(),
        };
        let branches: Vec<Rows> = branches
            .into_iter()
            .filter_map(|branch| self.branch_rows(branch, arrival, &path))
            .collect();

        let mut names: Vec<&str> = Vec::new();
        for branch in &branches {
            for member in &branch.members {
                if !names.contains(&member.wire_name.as_str()) {
                    names.push(&member.wire_name);
                }
            }
        }
        let mut members: Vec<MemberReading> = names
            .into_iter()
            .filter(|name| Some(*name) != tag)
            .filter_map(|name| {
                let reading = agreed(
                    branches
                        .iter()
                        .filter_map(|branch| branch.named(name).or(branch.others.as_ref())),
                )?;
                Some(MemberReading {
                    wire_name: name.to_owned(),
                    reading,
                })
            })
            .collect();
        if let Some(tag) = tag {
            members.push(MemberReading {
                wire_name: tag.to_owned(),
                reading: Reading::Keep,
            });
        }
        let captures: Vec<&Reading> = branches
            .iter()
            .filter_map(|branch| branch.others.as_ref())
            .collect();
        let others = if captures.is_empty() {
            None
        } else {
            Some(agreed(captures).unwrap_or(Reading::Spelled))
        };
        Rows { members, others }
    }

    /// The rows one branch of a flattened union reads an object by, when it reads objects at all.
    fn branch_rows(&self, ty: &TypeRef, arrival: Arrival, path: &[TypeIndex]) -> Option<Rows> {
        match strip(ty) {
            TypeRef::Map(element) => Some(Rows {
                members: Vec::new(),
                others: Some(self.arrived(element, arrival)),
            }),
            TypeRef::Value => Some(Rows {
                members: Vec::new(),
                others: Some(Reading::Spelled),
            }),
            TypeRef::Named(index) => {
                if path.contains(index) {
                    return Some(Rows::cyclic());
                }
                match self.kind(*index)? {
                    ContractKind::Struct { fields } => Some(self.struct_rows(
                        fields,
                        |_| arrival,
                        arrival,
                        &extended(path, *index),
                    )),
                    ContractKind::Alias { target: inner } | ContractKind::Newtype { inner } => {
                        self.branch_rows(inner, arrival, &extended(path, *index))
                    }
                    ContractKind::Enum { .. }
                    | ContractKind::TaggedEnum { .. }
                    | ContractKind::CarriedTagEnum { .. } => {
                        Some(self.union_rows(strip(ty), arrival, path))
                    }
                    ContractKind::StringEnum { .. }
                    | ContractKind::KeyedEnum { .. }
                    | ContractKind::Tuple { .. } => None,
                }
            }
            // A branch that is not an object never reads the members.
            _ => None,
        }
    }
}

/// `path` with one more name on it.
fn extended(path: &[TypeIndex], index: TypeIndex) -> Vec<TypeIndex> {
    let mut extended = path.to_vec();
    extended.push(index);
    extended
}

/// A compound's plan with what is left `within` it, and [`Reading::Spelled`] once the client wrote
/// it as one JSON text.
fn compound(within: Option<Levels>, build: impl FnOnce(Levels) -> Reading) -> Reading {
    within.map_or(Reading::Spelled, build)
}

/// The one reading every candidate agrees on, if there are candidates and they all agree.
fn agreed<'a>(candidates: impl IntoIterator<Item = &'a Reading>) -> Option<Reading> {
    let mut candidates = candidates.into_iter();
    let first = candidates.next()?;
    candidates
        .all(|candidate| candidate == first)
        .then(|| first.clone())
}

/// A type without the wrappers that say nothing about the wire.
fn strip(ty: &TypeRef) -> &TypeRef {
    match ty {
        TypeRef::Option(inner) | TypeRef::Presence(inner) | TypeRef::Boxed(inner) => strip(inner),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use color_eyre::eyre::{self, OptionExt as _};
    use serde_json::{Value, json};

    use super::{MemberReading, Reading};
    use crate::api::BodyContract;
    use crate::api::tests::{model_and_contracts, model_of, with_paths};
    use crate::config::Config;

    fn row(wire_name: &str, reading: Reading) -> MemberReading {
        MemberReading {
            wire_name: wire_name.to_owned(),
            reading,
        }
    }

    fn object(members: Vec<MemberReading>, others: Reading) -> Reading {
        Reading::Object {
            members,
            others: Box::new(others),
        }
    }

    /// The plan of the one body an operation over `schema` posts as `media_type`.
    fn body_reading(media_type: &str, schema: &Value) -> eyre::Result<Reading> {
        body_reading_in(media_type, schema, &json!({}))
    }

    /// The same, in a document whose component schemas are `schemas`.
    fn body_reading_in(media_type: &str, schema: &Value, schemas: &Value) -> eyre::Result<Reading> {
        let mut document = with_paths(json!({
            "/submit": {
                "post": {
                    "operationId": "submit",
                    "requestBody": {"required": true, "content": {media_type: {"schema": schema}}},
                    "responses": {"201": {"description": "made"}},
                },
            },
        }));
        document["components"] = json!({ "schemas": schemas });
        let (model, _) = model_of(document)?;
        let operation = model
            .operations()
            .first()
            .ok_or_eyre("the document declares one operation")?;
        match &operation.body {
            Some(BodyContract::Form { reading, .. } | BodyContract::Multipart { reading, .. }) => {
                Ok(reading.clone())
            }
            other => eyre::bail!("the body is not form or multipart: {other:?}"),
        }
    }

    /// The plan of the one query parameter `p` of an operation.
    fn parameter_reading(parameter: &Value) -> eyre::Result<Reading> {
        parameter_reading_in(parameter, &json!({}))
    }

    /// The same, in a document whose component schemas are `schemas`, and with the shared plan in
    /// place of its name.
    fn parameter_reading_in(parameter: &Value, schemas: &Value) -> eyre::Result<Reading> {
        let mut document = with_paths(json!({
            "/search": {
                "get": {
                    "operationId": "search",
                    "parameters": [parameter.clone()],
                    "responses": {"200": {"description": "ok"}},
                },
            },
        }));
        document["components"] = json!({ "schemas": schemas });
        let (model, contracts, _) = model_and_contracts(document, &Config::default())?;
        let operation = model
            .operations()
            .first()
            .ok_or_eyre("the document declares one operation")?;
        let param = operation
            .params
            .first()
            .ok_or_eyre("the operation declares one parameter")?;
        match &param.reading {
            Reading::Shared(index) => super::shared([&param.reading], &contracts)
                .remove(index)
                .ok_or_eyre("a type within brackets has a plan"),
            reading => Ok(reading.clone()),
        }
    }

    /// A member captured by `additionalProperties` reads by the capture's value type, in a form
    /// body and in a `deepObject` parameter alike (#119).
    #[test_util::test]
    fn a_captured_member_reads_by_its_value_type() {
        let strings = json!({
            "type": "object",
            "properties": {"count": {"type": "integer"}},
            "additionalProperties": {"type": "string"},
        });
        let expected = object(vec![row("count", Reading::Spelled)], Reading::Keep);
        assert_eq!(
            body_reading("application/x-www-form-urlencoded", &strings)?,
            expected
        );
        assert_eq!(
            parameter_reading(&json!({
                "name": "p", "in": "query", "style": "deepObject", "explode": true,
                "schema": strings,
            }))?,
            expected
        );

        // A captured integer is still re-read as the number it spells.
        let integers = json!({
            "type": "object",
            "properties": {"count": {"type": "integer"}},
            "additionalProperties": {"type": "integer"},
        });
        assert_eq!(
            body_reading("application/x-www-form-urlencoded", &integers)?,
            object(vec![row("count", Reading::Spelled)], Reading::Spelled)
        );
    }

    /// An object member of a form body reads its own members exactly, which is what lets a flat
    /// `form` spelling keep a string member's text (#120).
    #[test_util::test]
    fn an_object_member_of_a_form_body_reads_its_own_members() {
        let schema = json!({
            "type": "object",
            "properties": {"payload": {
                "type": "object",
                "properties": {"label": {"type": "string"}, "count": {"type": "integer"}},
            }},
        });
        assert_eq!(
            body_reading("application/x-www-form-urlencoded", &schema)?,
            object(
                vec![row(
                    "payload",
                    object(
                        vec![row("count", Reading::Spelled), row("label", Reading::Keep)],
                        Reading::Spelled,
                    ),
                )],
                Reading::Spelled,
            )
        );
    }

    /// A captured list reads as raw occurrences in a form body, where the client writes one pair
    /// per element.
    /// In a multipart body the client writes it as one JSON part and a foreign client may repeat
    /// the part instead, so it reads as a whole JSON text or else element by element.
    #[test_util::test]
    fn a_captured_list_reads_by_how_the_client_wrote_it() {
        let schema = json!({
            "type": "object",
            "properties": {"name": {"type": "string"}},
            "additionalProperties": {"type": "array", "items": {"type": "string"}},
        });
        assert_eq!(
            body_reading("application/x-www-form-urlencoded", &schema)?,
            object(
                vec![row("name", Reading::Keep)],
                Reading::Items(Box::new(Reading::Keep)),
            )
        );
        assert_eq!(
            body_reading("multipart/form-data", &schema)?,
            object(
                vec![row("name", Reading::Keep)],
                Reading::Whole(Box::new(Reading::Items(Box::new(Reading::Keep)))),
            )
        );

        // A captured scalar keeps its exact leaf reading in a multipart body.
        let scalars = json!({
            "type": "object",
            "additionalProperties": {"type": "string"},
        });
        assert_eq!(
            body_reading("multipart/form-data", &scalars)?,
            object(Vec::new(), Reading::Keep)
        );
    }

    /// A parameter declared with a JSON `content` arrives parsed, so the plan keeps it whatever
    /// its type: re-reading the document's string `"1"` would change it.
    #[test_util::test]
    fn a_json_content_parameter_is_kept() {
        let reading = parameter_reading(&json!({
            "name": "p", "in": "query",
            "content": {"application/json": {"schema": {
                "type": "object",
                "properties": {"payload": {
                    "type": "object",
                    "properties": {"labels": {"type": "array", "items": {}}},
                }},
            }}},
        }))?;
        assert_eq!(reading, Reading::Keep);
    }

    /// A tuple parameter reads position by position, and only its own level is structural: an
    /// element that is itself a compound was written as one JSON text.
    #[test_util::test]
    fn a_tuple_parameter_reads_position_by_position() {
        let reading = parameter_reading(&json!({
            "name": "p", "in": "query",
            "schema": {
                "type": "array",
                "prefixItems": [
                    {"type": "string"},
                    {"type": "integer"},
                    {"type": "array", "items": {"type": "string"}},
                ],
                "items": false,
            },
        }))?;
        assert_eq!(
            reading,
            Reading::Tuple(vec![Reading::Keep, Reading::Spelled, Reading::Spelled])
        );
    }

    /// A union flattened beside a struct's members gives a member a row only where every branch
    /// reads it the same way: here one branch declares `label` a string and the other captures it
    /// as an integer, so neither reading can be chosen before the payload is.
    #[test_util::test]
    fn a_flattened_union_rows_only_what_its_branches_agree_on() {
        let schema = json!({
            "type": "object",
            "properties": {"count": {"type": "integer"}},
            "oneOf": [
                {"type": "object", "required": ["label", "note"],
                 "properties": {"label": {"type": "string"}, "note": {"type": "string"}}},
                {"type": "object", "required": ["note"],
                 "properties": {"note": {"type": "string"}},
                 "additionalProperties": {"type": "integer"}},
            ],
        });
        let Reading::Object { members, others } =
            body_reading("application/x-www-form-urlencoded", &schema)?
        else {
            eyre::bail!("the body reads as an object");
        };
        let named: Vec<(&str, &Reading)> = members
            .iter()
            .map(|member| (member.wire_name.as_str(), &member.reading))
            .collect();
        // Both branches declare `note` a string; only the first declares `label`.
        assert_eq!(
            named,
            [("count", &Reading::Spelled), ("note", &Reading::Keep)]
        );
        // The second branch alone captures, so the others read as its integers.
        assert_eq!(*others, Reading::Spelled);
    }

    /// A chain of names that each stand for the one before resolves exactly however long it is,
    /// so a string at its end keeps its text.
    #[test_util::test]
    fn a_long_chain_of_names_resolves_to_its_end() {
        let mut schemas = serde_json::Map::new();
        schemas.insert("T0".to_owned(), json!({"type": "string"}));
        for link in 1..=40 {
            schemas.insert(
                format!("T{link}"),
                json!({"oneOf": [{"$ref": format!("#/components/schemas/T{}", link - 1)}]}),
            );
        }
        let reading = parameter_reading_in(
            &json!({"name": "p", "in": "query", "schema": {"$ref": "#/components/schemas/T40"}}),
            &Value::Object(schemas),
        )?;
        assert_eq!(reading, Reading::Keep);
    }

    /// A type that contains itself is a real cycle, and the plan ends it where the wire does: each
    /// level the type contains itself at is one compound level, so a body member reads its own
    /// members exactly and the copy below that is one JSON text.
    /// The struct being on the plan's path does not cut its own member off early either.
    #[test_util::test]
    fn a_type_that_contains_itself_ends_where_the_wire_does() {
        let schemas = json!({
            "Node": {"type": "object", "properties": {
                "label": {"type": "string"},
                "next": {"$ref": "#/components/schemas/Node"},
            }},
        });
        let schema = json!({"type": "object", "properties": {
            "node": {"$ref": "#/components/schemas/Node"},
        }});
        assert_eq!(
            body_reading_in("application/x-www-form-urlencoded", &schema, &schemas)?,
            object(
                vec![row(
                    "node",
                    object(
                        vec![row("label", Reading::Keep), row("next", Reading::Spelled)],
                        Reading::Spelled,
                    ),
                )],
                Reading::Spelled,
            )
        );
    }

    /// A type's name, and what each of its members reads by.
    type NamedPlan = (String, Vec<(String, String)>);

    /// The plans of the types within the brackets of a `deepObject` parameter of type `root`, by
    /// type name and in the order of the names, with the name of a type in place of its plan.
    fn plans_in_brackets(root: &str, schemas: &Value) -> eyre::Result<Vec<NamedPlan>> {
        let mut document = with_paths(json!({"/search": {"get": {
            "operationId": "search",
            "parameters": [{
                "name": "p", "in": "query", "style": "deepObject",
                "schema": {"$ref": format!("#/components/schemas/{root}")},
            }],
            "responses": {"200": {"description": "ok"}},
        }}}));
        document["components"] = json!({ "schemas": schemas });
        let (model, contracts, _) = model_and_contracts(document, &Config::default())?;
        let name_of = |index| {
            let contract = contracts.get(index);
            contract.map_or_else(String::new, |it| it.rust_name().as_str().to_owned())
        };
        let described = |reading: &Reading| match reading {
            Reading::Shared(index) => name_of(*index),
            other => format!("{other:?}"),
        };
        let reading = &model.operations()[0].params[0].reading;
        assert!(matches!(reading, Reading::Shared(_)));
        let plans = super::shared([reading], &contracts).into_iter();
        let mut plans: Vec<_> = plans
            .map(|(index, plan)| {
                let Reading::Object { members, .. } = plan else {
                    eyre::bail!("a type within brackets reads as an object: {plan:?}");
                };
                let members = members.into_iter();
                let members = members.map(|row| (row.wire_name, described(&row.reading)));
                Ok((name_of(index), members.collect()))
            })
            .collect::<eyre::Result<_>>()?;
        plans.sort();
        Ok(plans)
    }

    /// Every object within a `deepObject` arrives rebuilt, whatever holds it, and a list as its
    /// JSON text.
    #[test_util::test]
    fn an_object_within_brackets_reads_its_own_members() {
        let schemas = json!({
            "P": {"type": "object", "properties": {"node": {"$ref": "#/components/schemas/Node"}}},
            "Node": {"type": "object", "properties": {
                "label": {"type": "string"},
                "ids": {"type": "array", "items": {"type": "string"}},
                "next": {"$ref": "#/components/schemas/Node"},
            }},
        });
        let row = |name: &str, reading: &str| (name.to_owned(), reading.to_owned());
        assert_eq!(
            plans_in_brackets("P", &schemas)?,
            [
                (
                    "Node".to_owned(),
                    vec![
                        row("ids", "Spelled"),
                        row("label", "Keep"),
                        row("next", "Node")
                    ]
                ),
                ("P".to_owned(), vec![row("node", "Node")]),
            ]
        );
    }

    /// Two types that each hold both of the next two, thirty times over, have a billion ways to
    /// the last, and one plan each.
    #[test_util::test]
    fn types_that_share_their_members_do_not_multiply() {
        let mut schemas = json!({
            "A30": {"type": "object", "properties": {"a": {"type": "string"}}},
            "B30": {"type": "object", "properties": {"b": {"type": "string"}}},
        });
        for level in 0..30 {
            let next =
                |name: &str| json!({"$ref": format!("#/components/schemas/{name}{}", level + 1)});
            let holder = |first, second| json!({"type": "object", "properties": {"a": next(first), "b": next(second)}});
            schemas[format!("A{level}")] = holder("A", "B");
            schemas[format!("B{level}")] = holder("B", "A");
        }
        // No way leads back to `B0`.
        assert_eq!(plans_in_brackets("A0", &schemas)?.len(), 61);
    }

    /// A `deepObject` member of a form body reads its own members through the brackets, also where
    /// the body is a wrapper of the struct that has it.
    #[test_util::test]
    fn a_form_member_in_brackets_reads_its_own_members() {
        let mut document = with_paths(json!({"/submit": {"post": {
            "operationId": "submit",
            "requestBody": {"content": {"application/x-www-form-urlencoded": {
                "schema": {"anyOf": [{"$ref": "#/components/schemas/Body"}, {"type": "null"}]},
                "encoding": {"meta": {"style": "deepObject"}},
            }}},
            "responses": {"201": {"description": "made"}},
        }}}));
        let born = json!({"type": "object", "properties": {"label": {"type": "string"}}});
        let meta = json!({"type": "object", "properties": {"born": born}});
        document["components"] = json!({"schemas": {
            "Body": {"type": "object", "properties": {"meta": meta, "plain": meta}},
        }});
        let (model, _) = model_of(document)?;
        let Some(BodyContract::Form { reading, .. }) = &model.operations()[0].body else {
            eyre::bail!("the body is a form");
        };
        let Reading::Object { members, .. } = reading else {
            eyre::bail!("the body reads as an object: {reading:?}");
        };
        assert!(matches!(members[0].reading, Reading::Shared(_)));
        assert_eq!(
            members[1],
            row(
                "plain",
                object(vec![row("born", Reading::Spelled)], Reading::Spelled)
            )
        );
    }

    /// A member that no part describes arrives as one text, so the list a union holds is spelled
    /// in it.
    #[test_util::test]
    fn a_captured_part_that_can_be_a_list_is_re_read() {
        let schema = json!({"type": "object", "additionalProperties": {"oneOf": [
            {"type": "string"},
            {"type": "array", "items": {"type": "string"}},
        ]}});
        let form = body_reading("application/x-www-form-urlencoded", &schema)?;
        assert_eq!(form, object(vec![], Reading::Keep));
        let multipart = body_reading("multipart/form-data", &schema)?;
        assert_eq!(multipart, object(vec![], Reading::Spelled));
    }

    /// `5` is a string where every branch is one, on its own or in a list.
    #[test_util::test]
    fn a_union_of_texts_keeps_its_text() {
        let of = |list: Value| {
            parameter_reading(&json!({
                "name": "p", "in": "query", "schema": {"oneOf": [{"type": "string"}, list]},
            }))
        };
        let string = json!({"type": "string"});
        for list in [
            json!({"type": "array", "items": string}),
            json!({"type": "array", "items": string, "minItems": 2, "maxItems": 2}),
            json!({"type": "array", "prefixItems": [string, string], "minItems": 2, "items": false}),
        ] {
            assert_eq!(of(list.clone())?, Reading::Keep, "{list}");
        }
        let integers = json!({"type": "array", "items": {"type": "integer"}});
        assert_eq!(of(integers)?, Reading::Spelled);
    }

    /// A flattened union that dispatches on a tag member keeps the tag's text, even where its
    /// branches declare the member untyped and would otherwise agree on re-reading it: the tag
    /// `9` is matched as the string the mapping names.
    ///
    /// `Holder` uses `A` outside the union, which keeps the tag on the variant types, so the
    /// branches really do declare `kind`.
    #[test_util::test]
    fn a_dispatching_tag_keeps_its_text() {
        let schemas = json!({
            "A": {"type": "object", "required": ["kind"],
                  "properties": {"kind": {}, "a": {"type": "string"}}},
            "B": {"type": "object", "required": ["kind"],
                  "properties": {"kind": {}, "b": {"type": "string"}}},
            "Holder": {"type": "object", "properties": {"a": {"$ref": "#/components/schemas/A"}}},
        });
        let schema = json!({
            "type": "object",
            "properties": {"count": {"type": "integer"}},
            "oneOf": [
                {"$ref": "#/components/schemas/A"},
                {"$ref": "#/components/schemas/B"},
            ],
            "discriminator": {
                "propertyName": "kind",
        "mapping": {"9": "#/components/schemas/A", "b": "#/components/schemas/B"},
            },
        });
        let Reading::Object { members, .. } =
            body_reading_in("application/x-www-form-urlencoded", &schema, &schemas)?
        else {
            eyre::bail!("the body reads as an object");
        };
        let kind = members
            .iter()
            .find(|member| member.wire_name == "kind")
            .ok_or_eyre("the tag has a row")?;
        assert_eq!(kind.reading, Reading::Keep);
    }
}

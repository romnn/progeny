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
//!
//! Aliases, newtypes and flattened unions add no level, so the plan follows them by name, and a
//! name it meets again on the same path is a cycle, which reads as [`Reading::Spelled`].

use std::cell::Cell;
use std::collections::BTreeSet;

use crate::api::{FormSpec, PartKind, PartSpec, Style};
use crate::contract::{
    Capture, ContractKind, Contracts, FieldContract, TypeContract, TypeIndex, TypeRef,
};
use crate::support::style::BRACKET_LEVELS;

/// Which compounds the wire spells out, so that they arrive rebuilt rather than as JSON text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Levels {
    /// So many within each other, lists and objects alike.
    Counted(u8),
    /// So many objects within each other, and no list: the brackets of a `deepObject`.
    Brackets(usize),
}

/// The levels the brackets of a `deepObject` rebuild, as many as the reader of a request does.
const BRACKETS: Levels = Levels::Brackets(BRACKET_LEVELS);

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
            Self::Brackets(_) => None,
        }
    }

    /// What is left within an object, when one arrives as an object.
    fn in_object(self) -> Option<Self> {
        match self {
            Self::Counted(levels) => levels.checked_sub(1).map(Self::Counted),
            Self::Brackets(levels) => levels.checked_sub(1).map(Self::Brackets),
        }
    }

    /// The names that are not looked into again once a level was consumed.
    ///
    /// Counted levels run out at once.
    /// Within brackets, a type that contains itself would be written out again for every level.
    fn kept(self, path: &[TypeIndex]) -> &[TypeIndex] {
        match self {
            Self::Counted(_) => &[],
            Self::Brackets(_) => path,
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
        BRACKETS
    } else {
        PARAMETER_LEVELS
    };
    Plan::new(contracts).of(ty, levels, &[])
}

/// The plan for an `application/x-www-form-urlencoded` body of type `ty`.
///
/// A captured member has no row in the form table, and the client writes it as the query rule's
/// default — one raw occurrence per element of a list, the JSON text of an object — so it reads by
/// its value type at a member's level, exactly as a declared member does.
/// A declared member whose row in `specs` is a `deepObject` reads like such a parameter.
pub(crate) fn form(ty: &TypeRef, specs: &[FormSpec], contracts: &Contracts) -> Reading {
    Plan::new(contracts).body(ty, specs, Arrival::Rebuilt(MEMBER_LEVELS))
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
    let mut reading = Plan::new(contracts).body(ty, &[], Arrival::Whole);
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
    /// The rows of a branch the plan does not look into, which can read anything.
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

/// How many rows one plan can have.
///
/// A plan writes a type out once for every way that leads to it, and a few types that share their
/// members have more ways within the brackets of a `deepObject` than any server can hold.
/// The real descriptions need some hundred.
const MAX_ROWS: usize = 10_000;

struct Plan<'a> {
    contracts: &'a Contracts,
    /// How many of [`MAX_ROWS`] are left.
    rows: Cell<usize>,
}

impl<'a> Plan<'a> {
    fn new(contracts: &'a Contracts) -> Self {
        Self {
            contracts,
            rows: Cell::new(MAX_ROWS),
        }
    }

    /// Takes a row for each member of the type at `index`, and one for the type, where so many are
    /// left.
    fn take_rows(&self, index: TypeIndex) -> bool {
        let members = match self.kind(index) {
            Some(ContractKind::Struct { fields }) => fields.len(),
            _ => 0,
        };
        let left = self.rows.get().checked_sub(members + 1);
        self.rows.set(left.unwrap_or(0));
        left.is_some()
    }

    fn kind(&self, index: TypeIndex) -> Option<&ContractKind> {
        self.contracts.get(index).map(TypeContract::kind)
    }

    /// A body's plan: its own object's rows, with captured members read by `captured`.
    fn body(&self, ty: &TypeRef, specs: &[FormSpec], captured: Arrival) -> Reading {
        let declared = |field: &FieldContract| {
            let in_brackets = specs
                .iter()
                .any(|spec| spec.style == Style::DeepObject && spec.wire_name == field.wire_name);
            Arrival::Rebuilt(if in_brackets { BRACKETS } else { MEMBER_LEVELS })
        };
        let mut ty = ty;
        let mut path: Vec<TypeIndex> = Vec::new();
        loop {
            match strip(ty) {
                TypeRef::Named(index) if !path.contains(index) => match self.kind(*index) {
                    Some(ContractKind::Struct { fields }) => {
                        path.push(*index);
                        return self
                            .struct_rows(fields, declared, captured, &path)
                            .into_reading();
                    }
                    Some(
                        ContractKind::Alias { target: inner } | ContractKind::Newtype { inner },
                    ) => {
                        path.push(*index);
                        ty = inner;
                    }
                    _ => break,
                },
                TypeRef::Map(element) => {
                    return Reading::Object {
                        members: Vec::new(),
                        others: Box::new(self.arrived(element, captured, &path)),
                    };
                }
                _ => break,
            }
        }
        self.of(ty, BODY_LEVELS, &[])
    }

    /// The plan for a member that reaches the reader by `arrival`, in an object `path` led to.
    fn arrived(&self, ty: &TypeRef, arrival: Arrival, path: &[TypeIndex]) -> Reading {
        match arrival {
            Arrival::Rebuilt(levels) => self.of(ty, levels, levels.kept(path)),
            Arrival::Whole => match self.of(ty, MEMBER_LEVELS, &[]) {
                compound @ (Reading::Items(_) | Reading::Tuple(_) | Reading::Object { .. }) => {
                    Reading::Whole(Box::new(compound))
                }
                // A leaf at any level, except that a list a union holds is part of the one text.
                _ => self.of(ty, Levels::Counted(0), &[]),
            },
        }
    }

    /// The plan for a value of type `ty` at a position with `levels` left to read structurally,
    /// having followed the names on `path` to get here without consuming one.
    fn of(&self, ty: &TypeRef, levels: Levels, path: &[TypeIndex]) -> Reading {
        match ty {
            // Transparent: these say nothing about what the wire carries
            TypeRef::Option(inner) | TypeRef::Presence(inner) | TypeRef::Boxed(inner) => {
                self.of(inner, levels, path)
            }
            // Leaves, exact at any depth
            TypeRef::String | TypeRef::Format(_) | TypeRef::Upload => Reading::Keep,
            TypeRef::Unit | TypeRef::Bool | TypeRef::Integer(_) | TypeRef::F64 | TypeRef::Value => {
                Reading::Spelled
            }
            // Compounds, each consuming one level
            TypeRef::Vec(element) | TypeRef::Array(element, _) => {
                compound(levels.in_list(), |inner| {
                    Reading::Items(Box::new(self.of(element, inner, &[])))
                })
            }
            TypeRef::Tuple(items) => self.tuple(items, levels),
            TypeRef::Map(element) => compound(levels.in_object(), |inner| Reading::Object {
                members: Vec::new(),
                others: Box::new(self.of(element, inner, inner.kept(path))),
            }),
            TypeRef::Named(index) => self.named(*index, levels, path),
        }
    }

    fn named(&self, index: TypeIndex, levels: Levels, path: &[TypeIndex]) -> Reading {
        // A name met again before any level was consumed only ever names itself, and one met again
        // within brackets would go on forever.
        if path.contains(&index) {
            return Reading::Spelled;
        }
        let Some(kind) = self.kind(index).filter(|_| self.take_rows(index)) else {
            return Reading::Spelled;
        };
        match kind {
            ContractKind::StringEnum { .. } => Reading::Keep,
            ContractKind::Alias { target: inner } | ContractKind::Newtype { inner } => {
                self.of(inner, levels, &extended(path, index))
            }
            ContractKind::Tuple { items } => self.tuple(items, levels),
            ContractKind::Struct { fields } => compound(levels.in_object(), |inner| {
                self.struct_rows(
                    fields,
                    |_| Arrival::Rebuilt(inner),
                    Arrival::Rebuilt(inner),
                    &extended(inner.kept(path), index),
                )
                .into_reading()
            }),
            ContractKind::Enum { .. } if self.keeps_text(index, levels) => Reading::Keep,
            // The text could be that of any branch, so a union is the ambiguous leaf.
            ContractKind::Enum { .. }
            | ContractKind::TaggedEnum { .. }
            | ContractKind::CarriedTagEnum { .. }
            | ContractKind::KeyedEnum { .. } => Reading::Spelled,
        }
    }

    /// Whether every branch of the union at `index` is text, on its own or in a list that arrives
    /// rebuilt, so that the text is the value whichever branch it is.
    fn keeps_text(&self, index: TypeIndex, levels: Levels) -> bool {
        let union = TypeRef::Named(index);
        let mut seen = BTreeSet::new();
        let mut rest = vec![(&union, levels.in_list().is_some())];
        while let Some((ty, rebuilds_lists)) = rest.pop() {
            match ty {
                TypeRef::Option(inner) | TypeRef::Presence(inner) | TypeRef::Boxed(inner) => {
                    rest.push((inner, rebuilds_lists));
                }
                TypeRef::String | TypeRef::Format(_) => {}
                TypeRef::Vec(element) if rebuilds_lists => rest.push((element, false)),
                TypeRef::Named(index) if !seen.insert((*index, rebuilds_lists)) => {}
                TypeRef::Named(index) => match self.kind(*index) {
                    Some(ContractKind::StringEnum { .. }) => {}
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
            Reading::Tuple(items.iter().map(|item| self.of(item, inner, &[])).collect())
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
                    reading: self.arrived(&field.ty, declared(field), path),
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
                    TypeRef::Map(element) => self.arrived(element, captured, path),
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
                others: Some(self.arrived(element, arrival, path)),
            }),
            TypeRef::Value => Some(Rows {
                members: Vec::new(),
                others: Some(Reading::Spelled),
            }),
            TypeRef::Named(index) => {
                if path.contains(index) || !self.take_rows(*index) {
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
    use crate::api::tests::{model_of, with_paths};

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

    /// The same, in a document whose component schemas are `schemas`.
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
        let (model, _) = model_of(document)?;
        let operation = model
            .operations()
            .first()
            .ok_or_eyre("the document declares one operation")?;
        let param = operation
            .params
            .first()
            .ok_or_eyre("the operation declares one parameter")?;
        Ok(param.reading.clone())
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

    /// Every object within a `deepObject` arrives rebuilt, a list as its JSON text, and a type
    /// that contains itself ends where it is met again.
    #[test_util::test]
    fn an_object_within_brackets_reads_its_own_members() {
        let schemas = json!({
            "Node": {"type": "object", "properties": {
                "label": {"type": "string"},
                "ids": {"type": "array", "items": {"type": "string"}},
                "next": {"$ref": "#/components/schemas/Node"},
            }},
        });
        let reading = parameter_reading_in(
            &json!({
                "name": "p", "in": "query", "style": "deepObject",
                "schema": {"type": "object", "properties": {
                    "node": {"$ref": "#/components/schemas/Node"},
                }},
            }),
            &schemas,
        )?;
        let read = |members| object(members, Reading::Spelled);
        assert_eq!(
            reading,
            read(vec![row(
                "node",
                read(vec![
                    row("ids", Reading::Spelled),
                    row("label", Reading::Keep),
                    row("next", Reading::Spelled),
                ]),
            )])
        );
    }

    /// Two types that each hold both of the next two, thirty times over, have a billion ways to
    /// the last.
    #[test_util::test]
    fn types_that_share_their_members_do_not_multiply() {
        let object = |a, b| json!({"type": "object", "properties": {"a": a, "b": b}});
        let union = |a, b| json!({"oneOf": [a, b, {"type": "array", "items": {"type": "string"}}]});
        let combine: [fn(Value, Value) -> Value; 2] = [object, union];
        for (style, combine) in ["deepObject", "form"].into_iter().zip(combine) {
            let mut schemas = json!({"A30": {"type": "string"}, "B30": {"type": "string"}});
            for level in 0..30 {
                let next = |name: &str| json!({"$ref": format!("#/components/schemas/{name}{}", level + 1)});
                schemas[format!("A{level}")] = combine(next("A"), next("B"));
                schemas[format!("B{level}")] = combine(next("B"), next("A"));
            }
            let parameter = json!({
                "name": "p", "in": "query", "style": style,
                "schema": {"$ref": "#/components/schemas/A0"},
            });
            let reading = parameter_reading_in(&parameter, &schemas)?;
            let rows = format!("{reading:?}").matches("wire_name").count();
            assert!(rows <= super::MAX_ROWS, "{style}: {rows}");
        }
    }

    /// Each struct holds the next one, more of them than a request can address.
    #[test_util::test]
    fn a_long_chain_of_structs_ends_with_the_levels_a_request_has() {
        let schemas: serde_json::Map<String, Value> = (0..200)
            .map(|level| {
                let next = json!({"$ref": format!("#/components/schemas/S{}", level + 1)});
                (
                    format!("S{level}"),
                    json!({"type": "object", "properties": {"next": next}}),
                )
            })
            .chain([("S200".to_owned(), json!({"type": "string"}))])
            .collect();
        let parameter = json!({
            "name": "p", "in": "query", "style": "deepObject",
            "schema": {"$ref": "#/components/schemas/S0"},
        });
        let mut reading = &parameter_reading_in(&parameter, &Value::Object(schemas))?;
        let mut levels = 0;
        while let Reading::Object { members, .. } = reading {
            levels += 1;
            reading = &members[0].reading;
        }
        assert_eq!(levels, super::BRACKET_LEVELS);
        assert_eq!(reading, &Reading::Spelled);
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
        let of = |born| object(vec![row("born", born)], Reading::Spelled);
        assert_eq!(
            reading,
            &object(
                vec![
                    row(
                        "meta",
                        of(object(vec![row("label", Reading::Keep)], Reading::Spelled))
                    ),
                    row("plain", of(Reading::Spelled)),
                ],
                Reading::Spelled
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
        let of = |items: &str| {
            parameter_reading(&json!({
                "name": "p", "in": "query",
                "schema": {"oneOf": [
                    {"type": "string"},
                    {"type": "array", "items": {"type": items}},
                ]},
            }))
        };
        assert_eq!(of("string")?, Reading::Keep);
        assert_eq!(of("integer")?, Reading::Spelled);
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

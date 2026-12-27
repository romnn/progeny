//! Whether `null` is a value of a schema.
//!
//! A nullable schema is an `Option` of what else it admits, and documents say so in many ways: a
//! `type` or an `enum` that lists `null`, a branch of a `oneOf` or `anyOf` that is `null` or
//! nullable itself, or a reference to a schema that says it in one of these.
//!
//! The answer composes along the schemas as they are written, before they are merged, because a
//! merge no longer knows which schema is part of which.
//! It is found once, where a [`ShapeKey`](super::ShapeKey) is made, and is part of the key.
//! Everything after that reads schemas apart from `null`.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::{Part, inheritance};
use crate::resolve::ResolvedDocument;
use crate::schema::{Schema, SchemaId, SchemaObject, TypeName};

/// Whether `null` is a value of a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Null {
    /// The schemas do not say that it is.
    Never,
    /// Beside others.
    Too,
    /// And the only one.
    Only,
}

/// What a schema says about `null`, weakest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Says {
    /// Nothing, as `{minLength: 1}`.
    Nothing,
    /// It names other values alone.
    Refuses,
    /// It is one of the values.
    Admits,
    /// It is the only value.
    Only,
}

impl Says {
    /// What two schemas say that a value has to satisfy both.
    fn and(self, other: Self) -> Self {
        if self == Self::Refuses || other == Self::Refuses {
            return Self::Refuses;
        }
        self.max(other)
    }

    /// What two keywords of one schema say together.
    ///
    /// Tools that make a schema nullable widen only one of its keywords, so either decides.
    fn or(self, other: Self) -> Self {
        self.max(other)
    }
}

/// Whether `null` is a value that all of these schemas admit together.
///
/// Every schema the answer rests on is asked again until none changes its answer, the innermost
/// first, because schemas may lead back to one another.
/// One that has no answer yet adds no value: `A: {oneOf: [A, {type: null}]}` admits `null` alone.
pub(super) fn of(resolved: &ResolvedDocument, ids: &[SchemaId]) -> Null {
    let ids: Vec<Part> = ids.iter().map(|&id| Part::full(id)).collect();
    let mut schemas: Vec<(Part, Written)> = Vec::new();
    let mut seen: BTreeSet<Part> = BTreeSet::new();
    let mut reached = ids.clone();
    while let Some(part) = reached.pop() {
        if seen.insert(part) {
            let schema = Written::of(resolved, part);
            reached.extend(schema.composed.iter().chain(schema.unions.iter().flatten()));
            schemas.push((part, schema));
        }
    }
    let mut answers: BTreeMap<Part, Says> = BTreeMap::new();
    for _ in 0..=schemas.len() {
        let mut settled = true;
        for (part, schema) in schemas.iter().rev() {
            if let Some(says) = schema.says(&answers) {
                settled &= answers.insert(*part, says) == Some(says);
            }
        }
        if settled {
            break;
        }
    }
    match all(&ids, &answers) {
        None | Some(Says::Nothing | Says::Refuses) => Null::Never,
        Some(Says::Admits) => Null::Too,
        Some(Says::Only) => Null::Only,
    }
}

/// Whether a schema's own `type`, `enum` and `const` leave nothing but `null`.
pub(super) fn is_named_alone(object: &SchemaObject) -> bool {
    named_types(object).or(named_values(object)) == Says::Only
}

/// What these schemas say together, as far as they have answered.
fn all(parts: &[Part], answers: &BTreeMap<Part, Says>) -> Option<Says> {
    if parts.is_empty() {
        return Some(Says::Nothing);
    }
    let said = parts.iter().filter_map(|part| answers.get(part));
    said.copied().reduce(Says::and)
}

/// What one schema writes about its values, as far as it matters for `null`.
struct Written {
    types: Says,
    /// Its `enum` and `const`.
    values: Says,
    /// The branches of its `anyOf` and of its `oneOf`, without any `false`, which adds no value.
    unions: Vec<Vec<Part>>,
    /// What its `$ref` and `allOf` refer to.
    composed: Vec<Part>,
}

impl Written {
    fn of(resolved: &ResolvedDocument, part: Part) -> Self {
        let object = match resolved.schema(part.id()) {
            Schema::Object(object) => object,
            Schema::Bool(admits) => {
                return Self {
                    types: if *admits {
                        Says::Nothing
                    } else {
                        Says::Refuses
                    },
                    values: Says::Nothing,
                    unions: Vec::new(),
                    composed: Vec::new(),
                };
            }
        };
        let unions = [&object.any_of, &object.one_of].into_iter().flatten();
        let unions = unions.filter(|_| part.dispatches()).map(|branches| {
            let branches = branches
                .iter()
                .filter(|&&branch| !matches!(resolved.schema(branch), Schema::Bool(false)));
            branches.map(|&branch| Part::full(branch)).collect()
        });
        let target = resolved.follow(part.id()).map(Part::full);
        let members = object.all_of.iter().flatten();
        let members = members.map(|&member| inheritance::part(resolved, part.id(), member));
        Self {
            types: named_types(object),
            values: named_values(object),
            unions: unions.collect(),
            composed: target.into_iter().chain(members).collect(),
        }
    }

    /// What the schema says, or `None` where it only leads to schemas without an answer.
    fn says(&self, answers: &BTreeMap<Part, Says>) -> Option<Says> {
        let own = self.types.or(self.values);
        // A list beside a union is read against it, while a `type` there often leaves out the
        // `null` that a branch admits.
        let own = match self.union(answers) {
            Some(union) if self.values != Says::Nothing => own.and(union),
            Some(union) => own.or(union),
            None if own == Says::Nothing && self.composed.is_empty() => return None,
            None => own,
        };
        match own {
            Says::Refuses | Says::Only => Some(own),
            Says::Nothing => all(&self.composed, answers),
            // Tools write a nullable reference as `type: [object, "null"]`, or 3.0's `type: object`
            // with `nullable: true`, beside an `allOf` with the reference.
            // Read to the letter, the referenced schema's `type: object` refuses the `null` again,
            // and the `null` the document writes would say nothing.
            // So a schema that lists `null` decides over those it is composed of.
            Says::Admits => match all(&self.composed, answers) {
                Some(Says::Only) => Some(Says::Only),
                _ => Some(Says::Admits),
            },
        }
    }

    /// What the unions of the schema say, or `None` where no branch has an answer.
    ///
    /// A second branch of a `oneOf` that admits `null` refuses it to the letter, which no document
    /// means.
    fn union(&self, answers: &BTreeMap<Part, Says>) -> Option<Says> {
        if self.unions.is_empty() {
            return Some(Says::Nothing);
        }
        let said = self.unions.iter().filter_map(|branches| {
            let says = branches.iter().filter_map(|branch| answers.get(branch));
            Some(match (says.clone().min()?, says.max()?) {
                (Says::Only, _) => Says::Only,
                (_, Says::Only | Says::Admits) => Says::Admits,
                (Says::Refuses, _) => Says::Refuses,
                _ => Says::Nothing,
            })
        });
        said.reduce(Says::and)
    }
}

fn named_types(object: &SchemaObject) -> Says {
    let types = object.types.iter().flat_map(|types| types.iter());
    named(types.map(|name| *name == TypeName::Null))
}

fn named_values(object: &SchemaObject) -> Says {
    let values = object.enumeration.iter().flatten().chain(&object.constant);
    named(values.map(Value::is_null))
}

/// What a keyword says that names types or values, given which of them are `null`.
fn named(names: impl Iterator<Item = bool>) -> Says {
    names.fold(Says::Nothing, |said, null| match (said, null) {
        (Says::Nothing | Says::Only, true) => Says::Only,
        (Says::Nothing | Says::Refuses, false) => Says::Refuses,
        _ => Says::Admits,
    })
}

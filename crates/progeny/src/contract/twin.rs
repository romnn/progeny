//! Which form each type takes, and the read twins of the types that need two.
//!
//! A response is decoded leniently: every member may be absent, `null`, or unreadable,
//! and the type it decodes into has to be able to say so.
//! A request is built by the caller, and the description's required-ness is enforced by
//! the type.
//! A struct's read form makes every required member optional and keeps the members the
//! description does not declare in a capture map.
//! Where the two shapes are the same — no required member anywhere inside, and every struct
//! already holding what its members leave — one type serves both directions.
//! Where they differ, a type reached from both directions gets a *read twin*: the same
//! contract in its read form.
//! A type reached from responses alone is simply written in that form; a type reached
//! from requests alone, or from nothing, keeps the strict one.
//!
//! The capture map alone earns a twin.
//! A shared type is one type, and a capture map on it would be written into requests too,
//! which the strict encoding must not do.
//! So which directions reach a type decides only where its read form lives, never what that
//! form holds: adding a request use of a type that responses yield keeps its read form's
//! `extra`.
//!
//! The difference propagates upward: a type holding a twinned type differs too, however
//! deep the differing struct sits, because the read form of the holder has to name the
//! read form of what it holds.
//! That is a fixed point over the type graph, computed here before anything is frozen.

use std::collections::{BTreeMap, BTreeSet};

use super::lower::Provisional;
use super::reach::Reach;
use super::{
    Capture, ContractKind, FieldContract, Form, Namer, Presence, RustIdent, SkipRule, TypeIndex,
    TypeRef,
};
use crate::config::Decoding;
use crate::shape::Docs;

/// Everything twinning decided: the twins it added, and the strict index each stands for.
#[derive(Debug, Default)]
pub(super) struct Twinned {
    /// Each twinned strict type's read twin.
    pub(super) twins: BTreeMap<TypeIndex, TypeIndex>,
}

/// Decide every type's form, appending a read twin where a type needs one, and which members each
/// type demands.
///
/// `reach` is indexed like `types`.
/// New twins are pushed onto the end of `types`, so every index the caller already holds
/// stays valid.
/// Under strict decoding every type keeps the one form.
pub(super) fn run(types: &mut Vec<Provisional>, reach: &[Reach], decoding: Decoding) -> Twinned {
    if decoding == Decoding::Strict {
        for (contract, &at) in types.iter_mut().zip(reach) {
            relax(contract, at);
        }
        return Twinned::default();
    }
    let differs = differs(types);
    let twinned: Vec<TypeIndex> = (0..types.len())
        .filter(|&index| {
            let at = reach.get(index).copied().unwrap_or_default();
            at.request && at.response && differs.contains(&index)
        })
        .map(|index| TypeIndex(u32::try_from(index).unwrap_or(u32::MAX)))
        .collect();
    let mut twins = BTreeMap::new();
    for (offset, &strict) in twinned.iter().enumerate() {
        let twin = TypeIndex(u32::try_from(types.len() + offset).unwrap_or(u32::MAX));
        twins.insert(strict, twin);
    }

    // Forms first, so the twins cloned below carry the strict half's final record.
    for (index, contract) in types.iter_mut().enumerate() {
        let at = reach.get(index).copied().unwrap_or_default();
        let here = TypeIndex(u32::try_from(index).unwrap_or(u32::MAX));
        contract.form = match (at.request, at.response) {
            (true, true) => match twins.get(&here) {
                Some(&twin) => Form::Strict { twin: Some(twin) },
                None => Form::Shared,
            },
            (false, true) => Form::Lenient { strict: None },
            (true | false, false) => Form::Strict { twin: None },
        };
    }
    for &strict in &twinned {
        let Some(original) = types.get(strict.index()) else {
            continue;
        };
        let mut twin = original.clone();
        twin.form = Form::Lenient {
            strict: Some(strict),
        };
        types.push(twin);
    }
    // Every read form — a response-only type rewritten in place, or a fresh twin — names the read
    // forms of what it holds and takes the lenient shape.
    for (index, contract) in types.iter_mut().enumerate() {
        // A type with a twin is the request's half, and its twin the response's.
        let read = Reach {
            request: false,
            response: true,
        };
        let at = match contract.form {
            Form::Strict { twin: Some(_) } => Reach {
                request: true,
                response: false,
            },
            _ => reach.get(index).copied().unwrap_or(read),
        };
        relax(contract, at);
        if !matches!(contract.form, Form::Lenient { .. }) {
            continue;
        }
        for ty in super::dedup::references_mut(&mut contract.kind) {
            ty.remap(&twins);
        }
        loosen(contract);
    }
    Twinned { twins }
}

/// The types whose read form has a different shape from their strict form.
///
/// A struct differs on its own when it has a required member, be it in one direction, or its read
/// form gains a capture member; anything holding a differing type differs through it.
/// Monotone, so the loop settles.
fn differs(types: &[Provisional]) -> BTreeSet<usize> {
    let mut differing: BTreeSet<usize> = types
        .iter()
        .enumerate()
        .filter(|(_, contract)| match &contract.kind {
            ContractKind::Struct { fields } => {
                gains_capture(fields)
                    || fields.iter().any(|field| {
                        (field.presence == Presence::Required && !field.is_capture())
                            || field.one_way.is_some()
                    })
            }
            ContractKind::Enum { .. }
            | ContractKind::TaggedEnum { .. }
            | ContractKind::CarriedTagEnum { .. }
            | ContractKind::KeyedEnum { .. }
            | ContractKind::StringEnum { .. }
            | ContractKind::Newtype { .. }
            | ContractKind::Tuple { .. }
            | ContractKind::Alias { .. } => false,
        })
        .map(|(index, _)| index)
        .collect();
    loop {
        let mut changed = false;
        for (index, contract) in types.iter().enumerate() {
            if differing.contains(&index) {
                continue;
            }
            let mut reached = Vec::new();
            for ty in contract.kind.references() {
                ty.named(&mut reached);
            }
            if reached.iter().any(|to| differing.contains(&to.index())) {
                differing.insert(index);
                changed = true;
            }
        }
        if !changed {
            return differing;
        }
    }
}

/// Stop demanding the members that a type travelling as `at` says need not carry.
///
/// OpenAPI applies `required` to a `readOnly` member in responses alone, and to a `writeOnly` one
/// in requests alone.
/// Such a member should not be there at all in the other direction, so a form for that direction
/// does not tell its `null` from an absent member.
/// One form for both directions, which strict decoding has, serves the direction that demands the
/// member too, where a `null` has to be written, so it tells the two apart.
fn relax(contract: &mut Provisional, at: Reach) {
    let ContractKind::Struct { fields } = &mut contract.kind else {
        return;
    };
    for field in fields {
        let Some(one_way) = field.one_way else {
            continue;
        };
        if (!at.request || one_way.only.sent()) && (!at.response || one_way.only.received()) {
            continue;
        }
        let nullable = field.presence == Presence::Nullable;
        let told_apart = at.request && at.response && (nullable || one_way.holds_null);
        (field.presence, field.skip_serializing_if) = match (nullable, told_apart) {
            (_, true) => (Presence::OptionalNullable, SkipRule::WhenOmitted),
            (true, false) => (Presence::OptionalNullable, SkipRule::WhenNone),
            (false, false) => (Presence::Optional, SkipRule::WhenNone),
        };
        // A nullable member that is not told apart is an `Option` as it is, or an alias of one.
        if told_apart || !nullable {
            let demanded = std::mem::replace(&mut field.ty, TypeRef::Unit);
            field.ty = super::lower::spelled(field.presence, field.skip_serializing_if, demanded);
        }
    }
}

/// Put one contract into its read form.
///
/// A struct's required members become `Option`s left out of the wire when `None` — a member that
/// was absent or unreadable is written back absent, never as an invented `null` — and a capture
/// map joins the members unless the schema's own `additionalProperties` already put one there,
/// or a union flattened beside them reads what they leave.
/// Every other kind keeps its shape: its read form differs only in what it names.
fn loosen(contract: &mut Provisional) {
    let ContractKind::Struct { fields } = &mut contract.kind else {
        return;
    };
    let mut used = Namer::default();
    for field in fields.iter_mut() {
        used.take(&field.rust_name);
        if field.presence == Presence::Required && !field.is_capture() {
            field.ty = TypeRef::Option(Box::new(std::mem::replace(&mut field.ty, TypeRef::Unit)));
            field.skip_serializing_if = SkipRule::WhenNone;
        }
    }
    if gains_capture(fields) {
        fields.push(capture_member(&mut used));
    }
}

/// Whether a struct's read form adds a capture member: it has none of its own, neither the
/// schema's `additionalProperties` nor a union flattened beside its members.
fn gains_capture(fields: &[FieldContract]) -> bool {
    !fields.iter().any(FieldContract::is_capture)
}

/// The member that holds what the description did not declare, as arbitrary JSON.
pub(super) fn capture_member(used: &mut Namer) -> FieldContract {
    FieldContract {
        rust_name: used.unique(RustIdent::field("extra")),
        // A flattened member has no wire name of its own: it *is* the leftovers.
        wire_name: String::new(),
        declared_in: None,
        ty: TypeRef::Map(Box::new(TypeRef::Value)),
        presence: Presence::Required,
        one_way: None,
        default: None,
        skip_serializing_if: SkipRule::Never,
        capture: Some(Capture::Undeclared),
        docs: Docs {
            title: None,
            description: Some(
                "Members the description did not declare, kept verbatim and written back."
                    .to_owned(),
            ),
            deprecated: false,
        },
    }
}

#[cfg(test)]
mod tests {
    use color_eyre::eyre;
    use serde_json::{Value, json};

    use super::super::tests::{contracts_of, index_of, named};
    use super::super::{ContractKind, Contracts, Form, Presence, TypeRef};
    use crate::config::{Config, Decoding, Derive};

    /// A document with one operation sending `request` and answering with `response`, both by
    /// reference, over the given component schemas.
    fn document(request: &str, response: &str, schemas: &Value) -> Value {
        json!({
            "openapi": "3.1.0",
            "paths": {"/things": {"post": {
                "operationId": "postThing",
                "requestBody": {"content": {"application/json": {
                    "schema": {"$ref": format!("#/components/schemas/{request}")},
                }}},
                "responses": {"200": {"description": "ok", "content": {"application/json": {
                    "schema": {"$ref": format!("#/components/schemas/{response}")},
                }}}},
            }}},
            "components": {"schemas": schemas},
        })
    }

    fn schemas() -> Value {
        json!({
            "Sent": {"type": "object", "required": ["id"],
                     "properties": {"id": {"type": "string"},
                                    "tag": {"$ref": "#/components/schemas/Tag"}}},
            "Got": {"type": "object", "required": ["id"],
                    "properties": {"id": {"type": "string"},
                                   "tag": {"$ref": "#/components/schemas/Tag"},
                                   "both": {"$ref": "#/components/schemas/Both"}}},
            "Both": {"type": "object", "required": ["name"],
                     "properties": {"name": {"type": "string"},
                                    "note": {"$ref": "#/components/schemas/Note"},
                                    "notes": {"$ref": "#/components/schemas/Notes"},
                                    "labels": {"$ref": "#/components/schemas/Labels"}}},
            "Note": {"type": "object", "properties": {"text": {"type": "string"}}},
            "Notes": {"type": "array", "items": {"$ref": "#/components/schemas/Note"}},
            "Labels": {"type": "object", "properties": {"name": {"type": "string"}},
                       "additionalProperties": {"type": "string"}},
            "Tag": {"type": "string", "enum": ["a", "b"]},
            "Unreached": {"type": "object", "required": ["x"],
                          "properties": {"x": {"type": "integer"}}},
        })
    }

    /// The same schemas with `Sent` holding a `Both` too, so `Both` is reached from both
    /// directions and twins.
    fn schemas_sending_both() -> Value {
        let mut all = schemas();
        all["Sent"] = json!({
            "type": "object", "required": ["id"],
            "properties": {"id": {"type": "string"},
                           "both": {"$ref": "#/components/schemas/Both"},
                           "tag": {"$ref": "#/components/schemas/Tag"}},
        });
        all
    }

    fn form_of(contracts: &Contracts, name: &str) -> eyre::Result<Form> {
        Ok(named(contracts, name)?.form())
    }

    /// `required` on a `readOnly` member holds for a type only responses carry, on a `writeOnly`
    /// one for a type only requests carry, and on neither for one type that serves both.
    #[test_util::test]
    fn an_access_marker_confines_required_to_one_direction() {
        let user = |name: &str| {
            json!({
                "type": "object",
                "required": ["id", "note", "password", "plain", "secrets", "stamp"],
                "title": name,
                "properties": {
                    "id": {"type": "integer", "readOnly": true},
                    "note": {"type": "string", "readOnly": true, "writeOnly": true},
                    "password": {"type": "string", "writeOnly": true},
                    "plain": {"type": "string"},
                    "secrets": {"writeOnly": true},
                    "stamp": {"type": ["string", "null"], "readOnly": true},
                },
            })
        };
        let demanded = |contracts: &Contracts, index| {
            let ContractKind::Struct { fields } = contracts.get(index)?.kind() else {
                return None;
            };
            let names = fields
                .iter()
                .filter(|field| !field.is_capture())
                .filter(|field| matches!(field.presence, Presence::Required | Presence::Nullable))
                .map(|field| field.wire_name.as_str());
            Some(names.collect::<Vec<_>>().join(" "))
        };
        let schemas = json!({"Sent": user("Sent"), "Got": user("Got")});
        for (decoding, both) in [
            (Decoding::Strict, ["note plain", "note plain"]),
            (
                Decoding::Lenient,
                ["note password plain secrets", "id note plain stamp"],
            ),
        ] {
            let config = Config {
                decoding,
                ..Config::default()
            };
            let (contracts, _) = contracts_of(document("Sent", "Got", &schemas), &config)?;
            let of =
                |name| Ok::<_, eyre::Report>(demanded(&contracts, index_of(&contracts, name)?));
            assert_eq!(of("Sent")?.as_deref(), Some("note password plain secrets"));
            assert_eq!(of("Got")?.as_deref(), Some("id note plain stamp"));

            let (contracts, _) = contracts_of(document("Sent", "Sent", &schemas), &config)?;
            let strict = index_of(&contracts, "Sent")?;
            let read = match contracts.get(strict).map(super::super::TypeContract::form) {
                Some(Form::Strict { twin: Some(twin) }) => twin,
                _ => strict,
            };
            assert_eq!(demanded(&contracts, strict).as_deref(), Some(both[0]));
            assert_eq!(demanded(&contracts, read).as_deref(), Some(both[1]));

            // The one strict form still writes the `null` that the other direction demands.
            let Some(ContractKind::Struct { fields }) =
                contracts.get(strict).map(super::super::TypeContract::kind)
            else {
                eyre::bail!("`Sent` is a struct");
            };
            let told_apart = fields
                .iter()
                .filter(|field| matches!(field.ty, TypeRef::Presence(_)))
                .map(|field| field.wire_name.as_str());
            let expected: &[&str] = match decoding {
                Decoding::Strict => &["secrets", "stamp"],
                Decoding::Lenient => &[],
            };
            assert!(told_apart.eq(expected.iter().copied()));
        }
    }

    /// A recursive alias of a nullable list becomes a newtype, which spells no `Option`, so both
    /// forms name one around it: the read form for the `null`, the other for an absent member too.
    /// Any other alias of an `Option` is one in both, so the forms convert member by member.
    #[test_util::test]
    fn a_nullable_member_of_one_direction_is_an_option_in_both_forms() {
        let schemas = json!({
            "Chain": {"oneOf": [{"$ref": "#/components/schemas/Links"}]},
            "Links": {"type": ["array", "null"], "items": {"$ref": "#/components/schemas/Chain"}},
            "Name": {"anyOf": [{"type": ["string", "null"]}]},
            "Holder": {"type": "object", "required": ["chain", "name"], "properties": {
                "chain": {"$ref": "#/components/schemas/Chain", "readOnly": true},
                "name": {"$ref": "#/components/schemas/Name", "readOnly": true},
            }},
        });
        let (contracts, _) =
            contracts_of(document("Holder", "Holder", &schemas), &Config::default())?;
        let strict = index_of(&contracts, "Holder")?;
        let Form::Strict { twin: Some(twin) } = form_of(&contracts, "Holder")? else {
            eyre::bail!("`Holder` has a read twin");
        };
        for index in [strict, twin] {
            let kind = contracts.get(index).map(super::super::TypeContract::kind);
            let Some(ContractKind::Struct { fields }) = kind else {
                eyre::bail!("`Holder` is a struct");
            };
            let types: Vec<&TypeRef> = fields.iter().map(|field| &field.ty).collect();
            assert!(
                matches!(types.as_slice(), [TypeRef::Option(inner), TypeRef::Named(_), ..]
                    if matches!(inner.as_ref(), TypeRef::Named(_))),
                "{types:?}"
            );
        }
    }

    /// A derive the configuration names stays on the type a caller builds, and the read twin
    /// leaves off one its capture map cannot have, with a warning, rather than refusing the
    /// document.
    #[test_util::test]
    fn a_named_derive_the_read_twin_cannot_take_stays_on_the_strict_form() {
        let schemas =
            json!({"Flags": {"type": "object", "properties": {"on": {"type": "boolean"}}}});
        let config = Config {
            type_derives: [("Flags".to_owned(), [Derive::Copy].into_iter().collect())]
                .into_iter()
                .collect(),
            ..Config::default()
        };
        let (contracts, diagnostics) = contracts_of(document("Flags", "Flags", &schemas), &config)?;
        let Form::Strict { twin: Some(twin) } = form_of(&contracts, "Flags")? else {
            eyre::bail!("`Flags` should have a read twin");
        };
        let strict = named(&contracts, "Flags")?;
        let twin = contracts
            .get(twin)
            .ok_or_else(|| eyre::eyre!("twin missing"))?;
        assert!(strict.derives().contains(&Derive::Copy));
        assert!(!twin.derives().contains(&Derive::Copy));
        assert!(
            diagnostics.iter().any(|diagnostic| {
                diagnostic.class() == crate::diag::BreakageClass::UnsatisfiableDerive
                    && diagnostic.detail().contains("by name")
            }),
            "{diagnostics:?}"
        );
    }

    /// Each reach gets the form the design assigns it: request-only strict, response-only
    /// lenient, shared where nothing differs, and a twin where both directions meet a required
    /// member or a struct whose read form gains a capture member.
    #[test_util::test]
    fn forms_follow_reach_and_shape() {
        let (contracts, _) = contracts_of(
            document("Sent", "Got", &schemas_sending_both()),
            &Config::default(),
        )?;
        assert_eq!(form_of(&contracts, "Sent")?, Form::Strict { twin: None });
        assert_eq!(
            form_of(&contracts, "Unreached")?,
            Form::Strict { twin: None }
        );
        assert_eq!(form_of(&contracts, "Got")?, Form::Lenient { strict: None });
        // Reached from both, shape differs: a strict half with a twin at the end of the list.
        let both_index = index_of(&contracts, "Both")?;
        let Form::Strict { twin: Some(twin) } = form_of(&contracts, "Both")? else {
            eyre::bail!(
                "`Both` should have a twin: {:?}",
                form_of(&contracts, "Both")?
            );
        };
        let twin_contract = contracts
            .get(twin)
            .ok_or_else(|| eyre::eyre!("twin missing"))?;
        assert_eq!(twin_contract.rust_name().as_str(), "Both");
        assert_eq!(
            twin_contract.form(),
            Form::Lenient {
                strict: Some(both_index)
            }
        );
        // Reached from both with nothing required, but its read form gains the capture map a
        // request must not write: a strict half without one, and a twin with one.
        let note = index_of(&contracts, "Note")?;
        let Form::Strict {
            twin: Some(note_twin),
        } = form_of(&contracts, "Note")?
        else {
            eyre::bail!("`Note` should have a twin");
        };
        let captures = |index| -> eyre::Result<usize> {
            let contract = contracts
                .get(index)
                .ok_or_else(|| eyre::eyre!("no type at {index:?}"))?;
            let ContractKind::Struct { fields } = contract.kind() else {
                eyre::bail!("a struct");
            };
            Ok(fields.iter().filter(|field| field.is_capture()).count())
        };
        assert_eq!(captures(note)?, 0);
        assert_eq!(captures(note_twin)?, 1);
        // A list that differs only through what it holds twins too, and its read form names the
        // read form of its element.
        let Form::Strict {
            twin: Some(list_twin),
        } = form_of(&contracts, "Notes")?
        else {
            eyre::bail!("`Notes` should have a twin");
        };
        let list_twin = contracts
            .get(list_twin)
            .ok_or_else(|| eyre::eyre!("twin missing"))?;
        assert_eq!(
            list_twin.kind().references(),
            [&TypeRef::Vec(Box::new(TypeRef::Named(note_twin)))]
        );
        // A struct whose own map already holds what its members leave reads the way it is
        // written, so one type serves both directions, with that map and no second one.
        let labels = index_of(&contracts, "Labels")?;
        assert_eq!(form_of(&contracts, "Labels")?, Form::Shared);
        assert_eq!(captures(labels)?, 1);
        // Nothing in a string enum differs, so it is shared.
        assert_eq!(form_of(&contracts, "Tag")?, Form::Shared);
        assert!(contracts.has_read_forms());
        // The read form of a reference goes through the twin and leaves the rest alone.
        assert_eq!(
            contracts.read_form(&TypeRef::Vec(Box::new(TypeRef::Named(both_index)))),
            TypeRef::Vec(Box::new(TypeRef::Named(twin)))
        );
        assert_eq!(
            contracts.read_form(&TypeRef::Named(labels)),
            TypeRef::Named(labels)
        );
    }

    /// A read form makes every required member optional, skipped when `None`, and gains a
    /// capture map; it names the read forms of what it holds.
    #[test_util::test]
    fn a_read_form_is_loosened_and_captures() {
        let (contracts, _) = contracts_of(
            document("Sent", "Got", &schemas_sending_both()),
            &Config::default(),
        )?;
        let got = named(&contracts, "Got")?;
        let ContractKind::Struct { fields } = got.kind() else {
            eyre::bail!("a struct");
        };
        let id = fields
            .iter()
            .find(|field| field.wire_name == "id")
            .ok_or_else(|| eyre::eyre!("id"))?;
        assert_eq!(id.presence, Presence::Required, "the declaration is kept");
        assert!(matches!(id.ty, TypeRef::Option(_)));
        assert_eq!(id.skip_serializing_if, super::SkipRule::WhenNone);
        let extra = fields
            .iter()
            .find(|field| field.is_capture())
            .ok_or_else(|| eyre::eyre!("a capture member"))?;
        assert_eq!(extra.rust_name.as_str(), "extra");
        assert_eq!(extra.capture, Some(super::Capture::Undeclared));
        // `both` names the twin, not the strict half.
        let both = fields
            .iter()
            .find(|field| field.wire_name == "both")
            .ok_or_else(|| eyre::eyre!("both"))?;
        let TypeRef::Option(inner) = &both.ty else {
            eyre::bail!("optional");
        };
        let TypeRef::Named(index) = **inner else {
            eyre::bail!("named");
        };
        assert!(contracts.get(index).is_some_and(|c| c.form().is_lenient()));
        // The strict half is untouched.
        let strict = named(&contracts, "Both")?;
        let ContractKind::Struct { fields } = strict.kind() else {
            eyre::bail!("a struct");
        };
        assert!(fields.iter().all(|field| !field.is_capture()));
        assert!(matches!(
            fields
                .iter()
                .find(|field| field.wire_name == "name")
                .map(|f| &f.ty),
            Some(TypeRef::String)
        ));
    }

    /// A read form's struct can always be built from nothing, so it derives `Default` without
    /// being asked; the strict form does not unless the configuration asks.
    #[test_util::test]
    fn a_read_form_struct_derives_default() {
        let (contracts, _) = contracts_of(
            document("Sent", "Got", &schemas_sending_both()),
            &Config::default(),
        )?;
        let got = named(&contracts, "Got")?;
        assert!(
            got.derives().contains(&crate::config::Derive::Default),
            "{:?}",
            got.derives()
        );
        let sent = named(&contracts, "Sent")?;
        assert!(!sent.derives().contains(&crate::config::Derive::Default));
    }

    /// A schema that declares `additionalProperties` already has a capture member, and the read
    /// form does not add a second one.
    #[test_util::test]
    fn a_declared_capture_is_not_doubled() {
        let schemas = json!({
            "Got": {"type": "object", "required": ["id"],
                    "properties": {"id": {"type": "string"}},
                    "additionalProperties": {"type": "integer"}},
            "Sent": {"type": "object", "properties": {"id": {"type": "string"}}},
        });
        let (contracts, _) = contracts_of(document("Sent", "Got", &schemas), &Config::default())?;
        let got = named(&contracts, "Got")?;
        let ContractKind::Struct { fields } = got.kind() else {
            eyre::bail!("a struct");
        };
        let captures: Vec<_> = fields.iter().filter(|field| field.is_capture()).collect();
        assert_eq!(captures.len(), 1);
        assert_eq!(captures[0].capture, Some(super::Capture::Declared));
    }

    /// Strict decoding is the one-type-per-schema world: no forms, no twins, no read module.
    #[test_util::test]
    fn strict_decoding_assigns_no_forms() {
        let config = Config {
            decoding: Decoding::Strict,
            ..Config::default()
        };
        let (contracts, _) = contracts_of(document("Sent", "Got", &schemas()), &config)?;
        assert!(!contracts.has_read_forms());
        assert!(
            contracts
                .types()
                .iter()
                .all(|contract| contract.form() == Form::Strict { twin: None })
        );
        let got = named(&contracts, "Got")?;
        let ContractKind::Struct { fields } = got.kind() else {
            eyre::bail!("a struct");
        };
        assert!(fields.iter().all(|field| !field.is_capture()));
    }
}

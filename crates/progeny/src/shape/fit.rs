//! Whether a JSON value could be a value a shape describes.
//!
//! One rule with two callers, deliberately. The contract layer asks it about every declared
//! `default` before keeping one, and the API layer asks it about every example the surface
//! carries — and the two used to ask *different* checkers, one shallow over `TypeRef` and one
//! recursive over shapes, which could disagree about the same JSON: a document whose `default`
//! and `example` were the same wrong object literal was told about the example and not the
//! default. A rule that lives below both layers cannot disagree with itself.
//!
//! The verdict is deliberately one-sided: it reports only what is certainly wrong. A shape progeny
//! degraded to [`Shape::Any`] accepts everything, an absent constraint constrains nothing, and both
//! answer "no mismatch" — because both callers act on a "no": the contract layer drops the default,
//! and the payload harness distrusts the example. An uncertain "maybe" would be a value dropped, or
//! a false failure reported, for nothing progeny actually knows.
//!
//! Constraints progeny does not turn into a type — `minLength`, `pattern`, `multipleOf` — are not
//! checked, because a value violating one still deserializes into the generated type, which is the
//! only property either caller depends on.

use serde_json::Value;

use super::{
    Extra, Keyed, Required, Scalar, Shape, ShapeKey, ShapeRef, Shapes, Struct, Tag, TagStyle,
    Trail, Union,
};

/// The checker: the shape table, and the word the reasons call the value being judged.
pub(crate) struct Fit<'a> {
    shapes: &'a Shapes,
    /// "the example", "the default" — whatever noun the caller's diagnostic speaks in, so the
    /// rule stays one while each finding names the thing it is actually about.
    subject: &'static str,
}

impl<'a> Fit<'a> {
    pub(crate) fn new(shapes: &'a Shapes, subject: &'static str) -> Self {
        Self { shapes, subject }
    }

    /// Why a value cannot be what a shape describes, if it cannot.
    pub(crate) fn mismatch(&self, value: &Value, shape: &Shape) -> Option<String> {
        self.judge(value, shape, &mut Trail::default())
    }

    /// [`Self::mismatch`], inside the keyed shapes `trail` holds for this same value.
    fn judge(&self, value: &Value, shape: &Shape, trail: &mut Trail) -> Option<String> {
        match shape {
            Shape::Any => None,
            Shape::Null => (!value.is_null())
                .then(|| format!("the schema says null, {} is {}", self.subject, kind(value))),
            Shape::Optional(inner) => {
                if value.is_null() {
                    return None;
                }
                self.follow(value, inner, trail)
            }
            Shape::Alias(inner) => self.follow(value, inner, trail),
            Shape::Scalar(scalar) => self.scalar(value, *scalar),
            // A format is a string with a spelling rule progeny does not check here.
            Shape::Format(_) => (!value.is_string()).then(|| {
                format!(
                    "the schema says a string, {} is {}",
                    self.subject,
                    kind(value)
                )
            }),
            // Only reached when every listed value is a string — a mixed `enum` degrades to `Any`
            // long before this — so the generated type is a unit-variant enum that reads from a
            // string and nothing else. A non-string here is as certainly wrong as a wrong spelling.
            Shape::StringEnum(strings) => {
                let Some(text) = value.as_str() else {
                    return Some(format!(
                        "the schema says a string, {} is {}",
                        self.subject,
                        kind(value)
                    ));
                };
                // An enum that admits any other string fits every string.
                let listed = strings.values.iter().any(|allowed| allowed == text);
                (!listed && !strings.any_other).then(|| {
                    format!(
                        "`{text}` is not one of the {} values the enum allows",
                        strings.values.len()
                    )
                })
            }
            Shape::Struct(structure) => self.structure(value, structure, trail),
            Shape::Map { value: element } => self.mapping(value, element.as_ref()),
            // Recursing into elements matters for the same reason it matters into a struct's
            // members, and the containers were the half that was missing: all three payloads
            // `github` could not deserialize are contradictions one element deep — a string where
            // the schema says an integer, an option missing a required member, a union branch
            // nothing accepts. A check that stops at the container calls each example sound, and
            // the payload gate then reports the vendor's defect as progeny's.
            Shape::Array { item } => self.list(value, item.as_ref()),
            Shape::FixedArray { item, len } => self.fixed(value, item, *len),
            Shape::Tuple { items, .. } => self.tuple(value, items),
            Shape::Union(union) => self.union(value, union, trail),
            Shape::Keyed(keyed) => self.keyed(value, keyed),
        }
    }

    /// A keyed union's value: a listed string, or an object naming a variant by its one key.
    ///
    /// An object that carries a listed key beside other members may be a value of an open
    /// branch, so only a single-member object is followed into its payload.
    fn keyed(&self, value: &Value, keyed: &Keyed) -> Option<String> {
        match value {
            // A string is a unit variant, or the catch-all's when the union has one.
            Value::String(text) => {
                let listed = keyed
                    .variants
                    .iter()
                    .any(|variant| variant.payload.is_none() && variant.name == *text);
                (!listed && !keyed.open)
                    .then(|| format!("`{text}` is not one of the strings the union lists"))
            }
            // An object is judged by the data variants whose keys it carries.
            Value::Object(object) => {
                let mut named = keyed.variants.iter().filter_map(|variant| {
                    let payload = variant.payload.as_ref()?;
                    object
                        .get(&variant.name)
                        .map(|present| (&variant.name, present, payload))
                });
                match (named.next(), named.next()) {
                    // No listed key: only the catch-all accepts it.
                    (None, _) => (!keyed.open).then(|| {
                        format!("{} names none of the keys the union lists", self.subject)
                    }),
                    // Exactly one member, and it is listed: its value must fit the payload, unless
                    // the catch-all accepts the object anyway.
                    (Some((name, present, payload)), None) if object.len() == 1 && !keyed.open => {
                        self.through(present, payload)
                            .map(|reason| format!("at `{name}`, {reason}"))
                    }
                    // A listed key beside other members may suit an open branch, so nothing is
                    // certain.
                    _ => None,
                }
            }
            // No branch accepts a number, a boolean, a list or `null`.
            other => Some(format!(
                "the schema says a string or an object, {} is {}",
                self.subject,
                kind(other)
            )),
        }
    }

    /// The same question through a reference: resolve the key, then ask.
    ///
    /// The value is judged afresh, as a member or an element is: no keyed shape has been entered
    /// for it yet.
    pub(crate) fn through(&self, value: &Value, reference: &ShapeRef) -> Option<String> {
        self.follow(value, reference, &mut Trail::default())
    }

    /// [`Self::through`], for the same value a shape that holds this reference is judging.
    ///
    /// A key the trail already holds names a shape that reaches itself without consuming any of
    /// the value, which [`Self::revisit`] judges.
    fn follow(&self, value: &Value, reference: &ShapeRef, trail: &mut Trail) -> Option<String> {
        match reference {
            ShapeRef::Key(key) => {
                let shape = self.shapes.get(key)?;
                if let Some(cycle) = trail.since(key) {
                    return self.revisit(value, cycle);
                }
                trail
                    .enter(key, |trail| self.judge(value, shape, trail))
                    .flatten()
            }
            ShapeRef::Inline(shape) => self.judge(value, shape, trail),
        }
    }

    /// The verdict for a value that came back round `cycle`, the keys entered since its first.
    ///
    /// It agrees with how the contract layer types such a cycle.
    /// Wrappers whose only way out is `null` become `()`, and a value that went round one is not
    /// `null`, because an optional wrapper takes a `null` without going on.
    /// Every other cycle becomes arbitrary JSON, which accepts anything, so the path is certain
    /// of nothing more than it already was.
    fn revisit(&self, value: &Value, cycle: &[ShapeKey]) -> Option<String> {
        let mut through_null = false;
        for key in cycle {
            through_null |= wrapping(self.shapes.get(key)?)?;
        }
        (through_null && !value.is_null()).then(|| {
            format!(
                "the schema wraps itself with `null` as its only way out, so it allows only \
                 null, and {} is {}",
                self.subject,
                kind(value)
            )
        })
    }

    fn structure(&self, value: &Value, structure: &Struct, trail: &mut Trail) -> Option<String> {
        let Value::Object(object) = value else {
            return Some(self.not_an_object(value));
        };
        for field in &structure.fields {
            let Some(present) = object.get(&field.wire) else {
                if field.required == Required::Always {
                    return Some(format!(
                        "{} leaves out `{}`, which the schema requires",
                        self.subject, field.wire
                    ));
                }
                continue;
            };
            // Recursing matters more than it looks: a contradiction three members deep is still a
            // contradiction, and the payload gate's verdict for the whole example turns on it.
            // `cloudflare` writes `false` where its own schema says a string, inside a nested
            // object — a top-level check calls that example sound and the gate then reports the
            // vendor's defect as progeny's.
            if let Some(reason) = self.through(present, &field.shape) {
                return Some(format!("at `{}`, {reason}", field.wire));
            }
        }
        // The union beside the members reads every other member, as one object of its own.
        if let Some(flattened) = &structure.flattened {
            let rest: serde_json::Map<String, Value> = object
                .iter()
                .filter(|(key, _)| !structure.fields.iter().any(|field| field.wire == **key))
                .map(|(key, member)| (key.clone(), member.clone()))
                .collect();
            // The rest is this same object less its declared members, so it stays on this trail.
            if let Some(reason) = self.follow(&Value::Object(rest), flattened, trail) {
                return Some(reason);
            }
        }
        // `additionalProperties: false` lowers to a deserializer that refuses a member the schema
        // did not name, so an object carrying one is certainly not a value of this shape. The
        // untagged unions the payload gate prunes against turn on exactly this: `github`'s
        // `merge-async` details are three closed branches, and a rule blind to the closure reads
        // `{message, sha}` as the message-only branch — which serde rejects, taking the branch
        // that keeps `sha` and leaving the gate to report the surviving member as invented.
        if structure.extra == Extra::Denied
            && let Some(undeclared) = object
                .keys()
                .find(|key| !structure.fields.iter().any(|field| field.wire == **key))
        {
            return Some(format!(
                "{} carries `{undeclared}`, which the schema does not declare and \
                 `additionalProperties: false` forbids",
                self.subject
            ));
        }
        None
    }

    fn mapping(&self, value: &Value, element: Option<&ShapeRef>) -> Option<String> {
        let Value::Object(members) = value else {
            return Some(self.not_an_object(value));
        };
        // A map the document left untyped constrains its values not at all.
        let element = element?;
        for (key, member) in members {
            if let Some(reason) = self.through(member, element) {
                return Some(format!("at `{key}`, {reason}"));
            }
        }
        None
    }

    fn list(&self, value: &Value, item: Option<&ShapeRef>) -> Option<String> {
        let Value::Array(items) = value else {
            return Some(self.not_an_array(value));
        };
        // A list the document left untyped constrains its elements not at all.
        self.uniform(items, item?)
    }

    fn fixed(&self, value: &Value, item: &ShapeRef, len: u32) -> Option<String> {
        let Value::Array(items) = value else {
            return Some(self.not_an_array(value));
        };
        if items.len() != len as usize {
            return Some(format!(
                "the schema says {len} elements, {} has {}",
                self.subject,
                items.len()
            ));
        }
        self.uniform(items, item)
    }

    /// `rest` is deliberately not consulted: a tuple lowers to a Rust tuple whether or not the
    /// document allows elements past the prefix, and serde reads one only from an array of exactly
    /// that length — so a longer example fails to deserialize even where the schema permits it.
    fn tuple(&self, value: &Value, positions: &[ShapeRef]) -> Option<String> {
        let Value::Array(items) = value else {
            return Some(self.not_an_array(value));
        };
        if items.len() != positions.len() {
            return Some(format!(
                "the schema says {} elements, {} has {}",
                positions.len(),
                self.subject,
                items.len()
            ));
        }
        for (index, (element, position)) in items.iter().zip(positions).enumerate() {
            if let Some(reason) = self.through(element, position) {
                return Some(format!("at `{index}`, {reason}"));
            }
        }
        None
    }

    /// A union accepts whatever any branch accepts, and progeny already refuses to emit one whose
    /// branches nothing tells apart — so "no branch accepts this" is the only sound finding, and it
    /// needs every branch checked rather than any one of them.
    fn union(&self, value: &Value, union: &Union, trail: &mut Trail) -> Option<String> {
        match &union.tag {
            // A value without the tag member is read by the branches no tag names, and an object
            // none of them accepts by the branch a missing tag names.
            Some(tag)
                if !tag.kinds.is_empty()
                    && !value
                        .as_object()
                        .is_some_and(|members| members.contains_key(&tag.property)) =>
            {
                let untagged = self.any(value, &tag.kinds, trail)?;
                if !value.is_object() {
                    return Some(untagged);
                }
                self.tagged(value, union, tag, trail)
                    .map(|tagged| format!("{untagged}; {tagged}"))
            }
            Some(tag) => self.tagged(value, union, tag, trail),
            None => self.any(
                value,
                union.variants.iter().map(|variant| &variant.shape),
                trail,
            ),
        }
    }

    /// Why none of these branches accepts the value, if none does.
    fn any<'s>(
        &self,
        value: &Value,
        branches: impl IntoIterator<Item = &'s ShapeRef>,
        trail: &mut Trail,
    ) -> Option<String> {
        let mut reasons = Vec::new();
        for branch in branches {
            let reason = self.follow(value, branch, trail)?;
            reasons.push(reason);
        }
        (!reasons.is_empty())
            .then(|| format!("no branch of the union accepts it ({})", reasons.join("; ")))
    }

    /// A union read by its tag is checked the way it is read: the tag names the branch, and a
    /// consumed tag is taken off the value before the branch sees it — the branch's own shape no
    /// longer declares it, and a closed branch would otherwise refuse its own tag as undeclared.
    fn tagged(&self, value: &Value, union: &Union, tag: &Tag, trail: &mut Trail) -> Option<String> {
        let Value::Object(members) = value else {
            return Some(self.not_an_object(value));
        };
        let member = members.get(&tag.property);
        let positions = union.tagged_positions(member);
        if positions.is_empty() {
            return Some(match member.and_then(Value::as_str) {
                Some(named) => format!(
                    "{} names `{named}` in `{}`, which no branch of the union is tagged",
                    self.subject, tag.property
                ),
                None => format!(
                    "{} carries no `{}` naming which branch of the union it is",
                    self.subject, tag.property
                ),
            });
        }
        // Several branches may list one spelling, and the value is any of them that accepts it.
        let mut reasons = Vec::new();
        for position in positions {
            let variant = union.variants.get(position)?;
            let reason = match tag.style {
                TagStyle::Consumed => {
                    let mut rest = members.clone();
                    rest.remove(&tag.property);
                    // The rest is this same object less its tag, so it stays on this trail.
                    self.follow(&Value::Object(rest), &variant.shape, trail)
                }
                TagStyle::Carried => self.follow(value, &variant.shape, trail),
            };
            reasons.push(reason?);
        }
        match reasons.as_slice() {
            [only] => Some(only.clone()),
            several => Some(format!(
                "no branch its tag names accepts it ({})",
                several.join("; ")
            )),
        }
    }

    /// Why one of these elements is not what the element shape describes, if one is not.
    fn uniform(&self, items: &[Value], item: &ShapeRef) -> Option<String> {
        for (index, element) in items.iter().enumerate() {
            if let Some(reason) = self.through(element, item) {
                return Some(format!("at `{index}`, {reason}"));
            }
        }
        None
    }

    fn scalar(&self, value: &Value, scalar: Scalar) -> Option<String> {
        let ok = match scalar {
            Scalar::Bool => value.is_boolean(),
            // An integer schema with a `1.0` example is the document being loose about JSON's one
            // number type, not a contradiction: it deserializes.
            Scalar::Integer(integer) => {
                let whole = match value {
                    Value::Number(number) => super::merge::integer_value(number),
                    _ => None,
                };
                // A whole number past the integer's range, which a `format` may narrow, is no
                // value the type holds, compared exactly.
                let (least, greatest) = integer.range();
                if let Some(whole) = whole
                    && !(least..=greatest).contains(&whole)
                {
                    return Some(format!(
                        "the schema says an integer a `{}` holds, {} is {whole}",
                        integer.rust(),
                        self.subject
                    ));
                }
                whole.is_some()
            }
            Scalar::Number => value.is_number(),
            Scalar::String => value.is_string(),
        };
        (!ok).then(|| {
            format!(
                "the schema says {}, {} is {}",
                match scalar {
                    Scalar::Bool => "a boolean",
                    Scalar::Integer(_) => "an integer",
                    Scalar::Number => "a number",
                    Scalar::String => "a string",
                },
                self.subject,
                kind(value)
            )
        })
    }

    fn not_an_array(&self, value: &Value) -> String {
        format!(
            "the schema says an array, {} is {}",
            self.subject,
            kind(value)
        )
    }

    fn not_an_object(&self, value: &Value) -> String {
        format!(
            "the schema says an object, {} is {}",
            self.subject,
            kind(value)
        )
    }
}

/// Whether a shape is a wrapper that hands its whole value to a keyed shape, and if so, whether
/// it takes a `null` on the way.
fn wrapping(shape: &Shape) -> Option<bool> {
    let (Shape::Alias(inner) | Shape::Optional(inner)) = shape else {
        return None;
    };
    let nullable = matches!(shape, Shape::Optional(_));
    match inner {
        ShapeRef::Key(_) => Some(nullable),
        ShapeRef::Inline(inner) => wrapping(inner).map(|inner| nullable || inner),
    }
}

fn kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    }
}

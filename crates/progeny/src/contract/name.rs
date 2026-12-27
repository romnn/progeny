//! Rust identifiers, and what to do when two shapes want the same one.
//!
//! Sanitization is **total**: every wire name maps to some identifier, because a document is not
//! allowed to be unrenderable. Two rules matter more than they look:
//!
//! * A reserved word gets a trailing underscore (`type_`) rather than becoming a raw identifier.
//!   `r#type` would be prettier, but raw identifiers cannot express `self`, `crate` or `super`, so
//!   the uniform rule is the one that is actually total.
//! * The wire name is always kept in the contract. Renaming is a Rust-side concern; the bytes on
//!   the wire are decided by the document and nothing else.

use std::collections::{BTreeMap, BTreeSet};

use heck::{ToSnakeCase, ToUpperCamelCase};

/// A valid Rust identifier.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct RustIdent(String);

impl RustIdent {
    /// A type or variant name, from name segments.
    pub(crate) fn type_name(segments: &[String]) -> Self {
        let joined = segments.join(" ");
        Self(guard(&joined.to_upper_camel_case(), "Type", Case::Upper))
    }

    /// A field name.
    pub(crate) fn field(name: &str) -> Self {
        Self(guard(&name.to_snake_case(), "field", Case::Snake))
    }

    /// A function or method name, from name segments.
    pub(crate) fn method(segments: &[String]) -> Self {
        Self(guard(
            &segments.join(" ").to_snake_case(),
            "call",
            Case::Snake,
        ))
    }

    /// A variant name.
    pub(crate) fn variant(name: &str) -> Self {
        Self(guard(&name.to_upper_camel_case(), "Variant", Case::Upper))
    }

    /// The name of a variant an enum declares, which is never the name of its fallback.
    ///
    /// A declared value that would be named [`FALLBACK_VARIANT`] takes the trailing underscore a
    /// reserved word takes, so `unknown` is `Unknown_`.
    /// `Unknown` is then the fallback in every generated enum, whatever the enum declares.
    /// A declared name moves only when another value of the enum spells it the same way, such as
    /// `UNKNOWN` beside `unknown`, which take a suffix between them.
    pub(crate) fn declared_variant(name: &str) -> Self {
        let mut variant = Self::variant(name);
        if variant.0 == FALLBACK_VARIANT {
            variant.0.push('_');
        }
        variant
    }

    /// The name of every enum's fallback variant, which holds a value the document does not
    /// declare.
    pub(crate) fn fallback_variant() -> Self {
        Self(FALLBACK_VARIANT.to_owned())
    }

    /// The upper-camel stem every generated item of an operation is built from.
    ///
    /// For the method name `get_me`: `GetMeParams`, `GetMeRequest`, `GetMeResponse`, and
    /// `operations::Operation::GetMe` all share the stem `GetMe`. Each `_`-separated word of the
    /// method name is capitalized and nothing is re-cased, so `get_x_y` stays `GetXY` and an
    /// operation called `String` still yields `StringParams`; the one guard is a leading `_` when
    /// the stem would start with a digit (`_2fa_verify` → `_2faVerify`), which is otherwise the
    /// invalid identifier that panics rendering. The derivation lives in one place because the
    /// stem namer in [`crate::api`] has to speak about the same strings the renderers spell.
    pub(crate) fn type_stem(&self) -> String {
        let mut stem: String = self.0.split('_').map(capitalize).collect();
        if stem.starts_with(|character: char| character.is_ascii_digit()) {
            stem.insert(0, '_');
        }
        stem
    }

    /// A type named by a [`type_stem`](Self::type_stem) and a tail, verbatim, as the renderers
    /// spell it: the stem `GetMe` and the tail `Params` are `GetMeParams`.
    ///
    /// `tail` is a non-empty run of ASCII letters and digits starting with an uppercase letter,
    /// so the name is an identifier and never a reserved word.
    pub(crate) fn stem_type(stem: &str, tail: &str) -> Self {
        Self(format!("{stem}{tail}"))
    }

    /// A [`type_stem`](Self::type_stem) as an enum variant on its own.
    ///
    /// Verbatim, except that a reserved word takes the trailing underscore every other identifier
    /// here takes: the stem of `self` is `Self`, which `Self_` escapes. Not [`Self::variant`],
    /// which re-cases through heck and would turn the stem `GetXY` into `GetXy` — a variant that
    /// no longer matches `GetXYParams`.
    pub(crate) fn stem_variant(stem: &str) -> Self {
        let mut variant = stem.to_owned();
        if RESERVED.contains(&variant.as_str()) {
            variant.push('_');
        }
        Self(variant)
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    /// The same name with a numeric suffix, for disambiguation.
    fn suffixed(&self, index: u32) -> Self {
        Self(format!("{}{index}", self.0))
    }
}

impl std::fmt::Display for RustIdent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// The name every generated enum gives its fallback variant.
///
/// No declared variant takes it, because a suffix only lengthens a name and
/// [`RustIdent::declared_variant`] escapes the one spelling that would.
const FALLBACK_VARIANT: &str = "Unknown";

/// Which shape of identifier a name is being made into.
///
/// Needed because dropping the non-ASCII characters can change the *case* of what is left. `vapi`
/// enumerates a voice called `Étienne`: it camel-cases to `Étienne`, loses its `É`, and what
/// remains is `tienne` — which rustc accepts and clippy rejects, in a crate the consumer did not
/// write. Re-applying the case after the filter is the only way the guard's answer is still in the
/// case its caller asked for.
#[derive(Debug, Clone, Copy)]
enum Case {
    Upper,
    Snake,
}

/// Make a case-converted string into something Rust will accept.
///
/// `fallback` is used when there is nothing left to work with — a property named `"-"` or `""`,
/// which real documents do contain, and now also a name written entirely outside ASCII.
fn guard(converted: &str, fallback: &str, case: Case) -> String {
    let filtered: String = converted
        .chars()
        .filter(|character| character.is_ascii_alphanumeric() || *character == '_')
        .collect();
    // Idempotent on anything the filter did not disturb: heck's own output is already in this case,
    // so this only moves names the filter changed.
    let mut cleaned = match case {
        Case::Upper => filtered.to_upper_camel_case(),
        Case::Snake => filtered.to_snake_case(),
    };
    if cleaned.is_empty() {
        fallback.clone_into(&mut cleaned);
    }
    if cleaned.starts_with(|character: char| character.is_ascii_digit()) {
        cleaned.insert(0, '_');
    }
    if RESERVED.contains(&cleaned.as_str()) || SHADOWED.contains(&cleaned.as_str()) {
        cleaned.push('_');
    }
    cleaned
}

/// One word of a stem: its first character upper-cased, the rest as written.
fn capitalize(word: &str) -> String {
    let mut characters = word.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().collect::<String>() + characters.as_str(),
        None => String::new(),
    }
}

/// Every word Rust will not accept as an identifier.
///
/// The keyword sets of every edition through 2024 together, `gen` among them, plus the
/// reserved-for-future-use ones: a name that compiles today and breaks on an edition bump is not
/// a name worth emitting.
/// `self`, `crate` and `super` are in the list and are exactly why the rule is a suffix rather
/// than `r#`.
const RESERVED: [&str; 51] = [
    "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "crate",
    "do", "dyn", "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if", "impl",
    "in", "let", "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub", "ref",
    "return", "self", "Self", "static", "struct", "super", "trait", "true", "try", "type",
    "typeof", "unsafe", "unsized", "use", "virtual", "where", "while",
];

/// Every name the generated source itself writes unqualified.
///
/// Rust accepts these as identifiers, which is exactly the problem: a component named `Vec` becomes
/// `pub type Vec = Vec<Collection>;`, where the second `Vec` resolves to the first and rustc
/// reports a cycle. `chroma` publishes precisely that. Everything the renderer can qualify it does
/// — maps are `std::collections::BTreeMap`, arbitrary JSON is `serde_json::Value` — so this list is
/// the residue that has nowhere to be qualified to: the prelude names and the primitives.
///
/// A suffix rather than a qualification because the collision is with a *name we chose to use*, and
/// renaming ours would move the problem to whichever type is unlucky enough to be next.
const SHADOWED: [&str; 12] = [
    "Box", "Option", "Result", "String", "Vec", "bool", "char", "f32", "f64", "i64", "str", "u64",
];

/// What the `types` module names of the report that a lenient decode hands back.
pub(crate) const REPORT: [&str; 7] = [
    "Decoded",
    "Degradation",
    "DegradationKind",
    "Degradations",
    "Lenient",
    "MemberSite",
    "Site",
];

/// Hands out type names, keeping them unique.
#[derive(Debug, Default)]
pub(crate) struct Namer {
    taken: BTreeMap<String, u32>,
    kept: BTreeSet<String>,
}

/// A name, and whether it had to be changed to stay unique.
pub(crate) struct Named {
    pub(crate) ident: RustIdent,
    /// The name the segments asked for, when it was taken already.
    pub(crate) collided_with: Option<RustIdent>,
}

impl Namer {
    /// A namer that never hands out one of `names`, which the generated source has already.
    pub(crate) fn holding(names: &[&str]) -> Self {
        Self {
            taken: names.iter().map(|name| ((*name).to_owned(), 1)).collect(),
            kept: BTreeSet::new(),
        }
    }

    /// Keep a name for the type that asks for it as its own, whichever type is named first.
    pub(crate) fn keep(&mut self, name: &RustIdent) {
        self.kept.insert(name.as_str().to_owned());
    }

    /// Claim a name built from these segments.
    ///
    /// On a collision the longer context is tried first — `PetFriend` before `PetFriend2` — because
    /// a name that says where it came from is worth more than a short one, and only then a counter.
    pub(crate) fn claim(&mut self, segments: &[String]) -> Named {
        let wanted = RustIdent::type_name(segments);
        let taken = self.take(&wanted);
        self.named(wanted, taken)
    }

    /// Claim a name that is the type's own, which may be one that [`Self::keep`] holds.
    pub(crate) fn claim_own(&mut self, segments: &[String]) -> Named {
        let wanted = RustIdent::type_name(segments);
        let taken = self.take_own(&wanted);
        self.named(wanted, taken)
    }

    fn named(&mut self, wanted: RustIdent, taken: bool) -> Named {
        if taken {
            return Named {
                ident: wanted,
                collided_with: None,
            };
        }
        Named {
            ident: self.suffixed(&wanted),
            collided_with: Some(wanted),
        }
    }

    /// Make an identifier unique among the ones already handed out, without reporting it.
    ///
    /// For names that are only unique *within* one item — a struct's fields, an enum's variants —
    /// where two wire names converting to one identifier is a fact about that item and not a
    /// collision anyone can act on.
    pub(crate) fn unique(&mut self, ident: RustIdent) -> RustIdent {
        if self.take(&ident) {
            return ident;
        }
        self.suffixed(&ident)
    }

    /// The first free name that is `wanted` with a number.
    fn suffixed(&mut self, wanted: &RustIdent) -> RustIdent {
        let mut candidates = (2..u32::MAX).map(|index| wanted.suffixed(index));
        let free = candidates.find(|candidate| self.take(candidate));
        // `u32::MAX` distinct suffixes for one name would need a document no machine can hold, and
        // returning the wanted name keeps this total.
        free.unwrap_or_else(|| wanted.clone())
    }

    /// Take a name that nothing has and that is kept for no other type.
    pub(crate) fn take(&mut self, candidate: &RustIdent) -> bool {
        !self.kept.contains(candidate.as_str()) && self.take_own(candidate)
    }

    /// Take a name for the type it is kept for.
    pub(crate) fn take_own(&mut self, candidate: &RustIdent) -> bool {
        let slot = self.taken.entry(candidate.as_str().to_owned()).or_default();
        *slot += 1;
        *slot == 1
    }
}

/// The name segments a schema's address contributes, past the root that names it.
///
/// Structural keywords become a readable word rather than disappearing: dropping them would make
/// `properties/a/items` and `properties/a/additionalProperties` ask for the same name, and a
/// collision repaired by a counter is worse than a name that says `Item` or `Value`.
pub(crate) fn segment(token: &str, previous: Option<&str>) -> Option<String> {
    // What a schema merges is the schema itself.
    if previous == Some("allOf") && token.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    // The token after one of these is a name or an index that says everything worth saying.
    if matches!(
        previous,
        Some(
            "properties"
                | "allOf"
                | "anyOf"
                | "oneOf"
                | "patternProperties"
                | "dependentSchemas"
                | "$defs"
                | "definitions"
                | "prefixItems"
        )
    ) {
        return Some(token.to_owned());
    }
    match token {
        "properties" | "allOf" | "anyOf" | "oneOf" | "patternProperties" | "dependentSchemas"
        | "$defs" | "definitions" | "prefixItems" => None,
        "items" | "contains" | "unevaluatedItems" => Some("item".to_owned()),
        "additionalProperties" | "unevaluatedProperties" => Some("value".to_owned()),
        "propertyNames" => Some("key".to_owned()),
        "contentSchema" => Some("content".to_owned()),
        "not" | "if" | "then" | "else" => Some(token.to_owned()),
        // A media type, a status code, a path template: all worth keeping, all needing sanitizing,
        // which the identifier constructor does.
        other => Some(other.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::{Namer, RustIdent, segment};

    #[test]
    fn names_are_case_converted() {
        assert_eq!(
            RustIdent::type_name(&["pet".to_owned(), "friend".to_owned()]).as_str(),
            "PetFriend"
        );
        assert_eq!(RustIdent::field("petName").as_str(), "pet_name");
        assert_eq!(RustIdent::field("pet-name").as_str(), "pet_name");
        assert_eq!(RustIdent::variant("in-progress").as_str(), "InProgress");
    }

    /// A declared value spelled like the fallback steps aside, however the document writes it,
    /// and only that spelling does.
    #[test]
    fn a_declared_variant_never_takes_the_fallbacks_name() {
        for (declared, named) in [
            ("unknown", "Unknown_"),
            ("UNKNOWN", "Unknown_"),
            ("unknown_", "Unknown_"),
            ("unknown-value", "UnknownValue"),
            ("known", "Known"),
        ] {
            assert_eq!(
                RustIdent::declared_variant(declared).as_str(),
                named,
                "{declared}"
            );
        }
        assert_eq!(RustIdent::fallback_variant().as_str(), "Unknown");
    }

    #[test]
    fn dropping_a_leading_accent_does_not_drop_the_case_with_it() {
        // `vapi` enumerates a voice called `Étienne`. Filtering the non-ASCII characters left
        // `tienne`, which rustc accepts and clippy rejects — in the consumer's build, about a name
        // they did not choose. The wire name is untouched either way; only the Rust side moves.
        assert_eq!(RustIdent::variant("Étienne").as_str(), "Tienne");
        assert_eq!(RustIdent::variant("Hélène").as_str(), "Hlne");
        assert_eq!(
            RustIdent::type_name(&["Ökonomie".to_owned()]).as_str(),
            "Konomie"
        );
        // A name with nothing ASCII left falls back rather than vanishing.
        assert_eq!(RustIdent::variant("日本語").as_str(), "Variant");
        assert_eq!(RustIdent::field("Ärger").as_str(), "rger");
    }

    #[test]
    fn reserved_words_get_a_suffix_rather_than_a_raw_identifier() {
        assert_eq!(RustIdent::field("type").as_str(), "type_");
        // The case `r#` cannot express, which is why the rule is uniform.
        assert_eq!(RustIdent::field("self").as_str(), "self_");
        assert_eq!(RustIdent::field("Self").as_str(), "self_");
        assert_eq!(RustIdent::type_name(&["type".to_owned()]).as_str(), "Type");
    }

    #[test]
    fn a_name_the_generated_source_already_uses_gets_out_of_its_own_way() {
        // `chroma` publishes a component called `Vec`, which produced
        // `pub type Vec = Vec<Collection>;` — accepted as an identifier, then rejected by rustc as
        // a cycle, because the second `Vec` resolves to the first.
        assert_eq!(RustIdent::type_name(&["Vec".to_owned()]).as_str(), "Vec_");
        assert_eq!(
            RustIdent::type_name(&["Option".to_owned()]).as_str(),
            "Option_"
        );
        assert_eq!(
            RustIdent::type_name(&["String".to_owned()]).as_str(),
            "String_"
        );
        // A name that merely starts the same way is not a collision.
        assert_eq!(
            RustIdent::type_name(&["Vector".to_owned()]).as_str(),
            "Vector"
        );
    }

    #[test]
    fn sanitization_is_total() {
        assert_eq!(RustIdent::field("").as_str(), "field");
        assert_eq!(RustIdent::field("-").as_str(), "field");
        assert_eq!(RustIdent::field("2fa").as_str(), "_2fa");
        assert_eq!(RustIdent::type_name(&[]).as_str(), "Type");
        assert_eq!(RustIdent::variant("200").as_str(), "_200");
        assert_eq!(RustIdent::field("x-rate-limit").as_str(), "x_rate_limit");
        // Non-ASCII names have no identifier form progeny will guess at.
        assert_eq!(RustIdent::field("日本語").as_str(), "field");
    }

    /// The stem is frozen as the derivation every existing generated name came from.
    ///
    /// Pinned because the obvious "fix" — running the stem through `type_name` — re-cases and
    /// renames types consumers already spell: `GetXY` would become `GetXy` and `String` would
    /// become `String_`. Only the digit guard is new, and it turns a panic into a name.
    #[test]
    fn the_type_stem_capitalizes_each_word_of_the_method_name_and_nothing_else() {
        let stem = |id: &str| RustIdent::method(&[id.to_owned()]).type_stem();
        assert_eq!(stem("listPets"), "ListPets");
        assert_eq!(stem("get_x_y"), "GetXY");
        assert_eq!(stem("String"), "String");
        assert_eq!(stem("2fa_verify"), "_2faVerify");
        // `self` is `self_` as a method and `Self` as a stem: `SelfParams` is a fine type name,
        // and only the bare variant needs the escape.
        assert_eq!(stem("self"), "Self");
        assert_eq!(RustIdent::stem_variant("Self").as_str(), "Self_");
        assert_eq!(RustIdent::stem_variant("GetXY").as_str(), "GetXY");
        assert_eq!(RustIdent::stem_variant("_2faVerify").as_str(), "_2faVerify");
        assert_eq!(RustIdent::stem_variant("String").as_str(), "String");
    }

    #[test]
    fn a_collision_is_disambiguated_deterministically() {
        let mut namer = Namer::default();
        let first = namer.claim(&["Pet".to_owned()]);
        let second = namer.claim(&["Pet".to_owned()]);
        let third = namer.claim(&["Pet".to_owned()]);
        assert_eq!(first.ident.as_str(), "Pet");
        assert!(first.collided_with.is_none());
        assert_eq!(second.ident.as_str(), "Pet2");
        assert_eq!(
            second.collided_with.as_ref().map(RustIdent::as_str),
            Some("Pet")
        );
        assert_eq!(third.ident.as_str(), "Pet3");
    }

    #[test]
    fn two_names_that_sanitize_alike_still_collide() {
        let mut namer = Namer::default();
        assert_eq!(
            namer.claim(&["pet-kind".to_owned()]).ident.as_str(),
            "PetKind"
        );
        assert_eq!(
            namer.claim(&["pet_kind".to_owned()]).ident.as_str(),
            "PetKind2"
        );
    }

    #[test]
    fn structural_tokens_become_readable_words() {
        assert_eq!(segment("properties", None), None);
        assert_eq!(
            segment("friend", Some("properties")),
            Some("friend".to_owned())
        );
        assert_eq!(segment("items", None), Some("item".to_owned()));
        assert_eq!(
            segment("additionalProperties", None),
            Some("value".to_owned())
        );
        // An index under a subschema array is the only thing distinguishing its branches, but the
        // members of an `allOf` are one schema.
        assert_eq!(segment("0", Some("anyOf")), Some("0".to_owned()));
        assert_eq!(segment("0", Some("allOf")), None);
        // A property may have the name.
        assert_eq!(segment("items", Some("allOf")), Some("items".to_owned()));
    }
}

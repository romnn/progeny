//! Shapes become provisional contracts: names are assigned and types are spelled out.
//!
//! Which shapes get a name of their own is the decision that governs how much source a document
//! produces. Three rules, in order:
//!
//! 1. A **struct, a fieldless enum or a data-carrying enum** always gets a name — there is no
//!    anonymous form for them in Rust.
//! 2. A **root** — a component, or a schema inline at an API position — gets a name even when its
//!    shape has an anonymous form, because the document named it and checked-in output should say
//!    so. It renders as a type alias.
//! 3. A **recursive** shape gets a name even when neither of the above applies, because a
//!    structural cycle with no name is a type of infinite size. This is the cycle information
//!    resolution computed, used for the decision it was computed for.
//!
//! Everything else is spelled out at the use site. `Vec<String>` is not worth a type, and a
//! document with 642 inline two-element tuples should produce 642 tuples rather than 642 structs.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::name::{self, Namer, RustIdent};
use super::{
    Capture, ContractKind, FieldContract, Form, KeyedVariant, Presence, SkipRule, StringVariant,
    TagRoutes, TaggedVariant, TypeIndex, TypeRef, VariantContract,
};
use crate::config::{Config, UnknownFields};
use crate::diag::{Action, BreakageClass, Ctx, Diagnostic, JsonPointer};
use crate::resolve::ResolvedDocument;
use crate::schema::cycles::Sccs;
use crate::shape::{
    Docs, Extra, Fit, Format, Scalar, Shape, ShapeKey, ShapeRef, Shapes, TagStyle, Union,
};

/// One property whose directional distinction was collapsed onto the single shared type.
///
/// Held rather than reported because the diagnostic wants to say which half of the API it affects,
/// and that is a question about positions — see [`crate::api::presence`]. One record shape for
/// every directional fact, so dedup renumbers them all through the same rewrite rather than each
/// growing its own list to forget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Collapse {
    pub(crate) owner: TypeIndex,
    pub(crate) at: JsonPointer,
    pub(crate) kind: CollapseKind,
}

/// What the shared type stopped being able to say about the property.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CollapseKind {
    /// Optional and nullable, folded onto one `Option`.
    Presence,
    /// Optional, and of a type that holds `null` itself: an explicit `null` is written out, and
    /// read back as absent.
    NullReadsAbsent,
    /// `readOnly: true` — the document says only responses carry the member.
    ReadOnly,
    /// `writeOnly: true` — the document says only requests carry the member.
    WriteOnly,
}

/// A contract before the caller's policy and the eligibility rules have been applied.
#[derive(Debug, Clone)]
pub(super) struct Provisional {
    pub(super) rust_name: RustIdent,
    pub(super) docs: Docs,
    pub(super) kind: ContractKind,
    pub(super) unknown_fields: UnknownFields,
    /// The shape's address, which configuration keys and member provenance are written against.
    pub(super) origin: JsonPointer,
    /// Where the document wrote the schema the type is named after, which a diagnostic naming the
    /// type points at.
    ///
    /// The root's own schema for a type named after a root, and [`Provisional::origin`] for every
    /// other.
    pub(super) declaration: JsonPointer,
    /// The document gave this shape a name of its own, as a component or by the title it is named
    /// after, so it must not merge with another type that also has one.
    /// Two named types evolve independently, whatever they look like today, and a merge would put
    /// one's name on the other.
    pub(super) declared: bool,
    /// The caller named it, which is a declaration of identity and blocks merging outright.
    pub(super) explicit: bool,
    /// The `components.schemas` name, when the document gave one — the key a caller uses to talk
    /// about this type in the configuration.
    pub(super) component: Option<String>,
    /// Which form this contract is; strict until [`super::twin`] has ruled.
    pub(super) form: Form,
}

/// Lower every shape, and say which type each one became.
///
/// The second half of the return value is what the API model reads: an operation names a schema,
/// and the only sound answer to "which Rust type is that" is the one the type layer already gave.
pub(super) fn run(
    resolved: &ResolvedDocument,
    shapes: &Shapes,
    config: &Config,
    ctx: &mut Ctx,
) -> Lowered {
    let mut lower = Lower {
        resolved,
        shapes,
        config,
        uploads: upload_bodies(resolved, shapes),
        namer: Namer::default(),
        done: BTreeMap::new(),
        types: Vec::new(),
        hints: BTreeMap::new(),
        sites: BTreeMap::new(),
        whole_branches: BTreeSet::new(),
        by_address: BTreeMap::new(),
        components: BTreeMap::new(),
        needs_name: BTreeSet::new(),
        tag_branches: BTreeSet::new(),
        collapses: Vec::new(),
        name_conflicts: Vec::new(),
        shared_titles: BTreeSet::new(),
    };

    for root in shapes.roots() {
        lower
            .hints
            .entry(root.key.clone())
            .or_insert_with(|| root.hint.clone());
        lower
            .sites
            .entry(root.key.clone())
            .or_insert_with(|| root.site.clone());
        if let Some(address) = shapes.address(&root.key) {
            lower
                .by_address
                .entry(address.to_string())
                .or_insert_with(|| root.hint.clone());
            if root.kind == crate::shape::RootKind::Component
                && let Some(name) = root.hint.first()
            {
                lower
                    .components
                    .entry(address.to_string())
                    .or_insert_with(|| name.clone());
            }
        }
    }

    // Only a component forces a name for a shape that has an anonymous form.
    // An inline position contributes its *name* — so a struct inside a request body is called
    // after the operation, unless its own title names it — but a query parameter whose schema is
    // a plain integer does not need `pub type ListPetsLimit = i64;` in the output, and emitting
    // one is noise in every generated crate.
    let declared: BTreeSet<ShapeKey> = shapes
        .roots()
        .iter()
        .filter(|root| root.kind == crate::shape::RootKind::Component)
        .map(|root| root.key.clone())
        .collect();
    lower.needs_name = names_needed(shapes, &declared);
    lower.whole_branches = whole_branches(shapes, &declared);
    lower.shared_titles = shared_titles(resolved, shapes, &lower.needs_name, &declared);
    for root in shapes.roots() {
        lower.key(&root.key, ctx);
    }
    // After every root, so that the ordinary types are complete and keep the names they ask for.
    let mut multipart = BTreeMap::new();
    for key in std::mem::take(&mut lower.uploads.specialized) {
        if let Some((ordinary, form)) = lower.multipart_form(&key) {
            multipart.insert(form, ordinary);
        }
    }
    Lowered {
        types: lower.types,
        by_shape: lower.done,
        multipart,
        collapses: lower.collapses,
        tag_branches: lower.tag_branches,
        name_conflicts: lower.name_conflicts,
    }
}

/// Everything lowering produced.
pub(super) struct Lowered {
    pub(super) types: Vec<Provisional>,
    pub(super) by_shape: BTreeMap<ShapeKey, TypeRef>,
    /// Each multipart form's ordinary type, by the form's index.
    ///
    /// Keyed by the form so that every form stays recorded whatever merges: see
    /// [`Lower::multipart_form`].
    pub(super) multipart: BTreeMap<TypeIndex, TypeIndex>,
    pub(super) collapses: Vec<Collapse>,
    /// The branches of every union that consumes its tag, by shape.
    pub(super) tag_branches: BTreeSet<ShapeKey>,
    /// Configured type names that could not be honored because the identifier was already
    /// handed out. A name the caller asked for by name cannot be suffixed behind their back,
    /// so [`super::build`] rejects the run instead.
    pub(super) name_conflicts: Vec<NameConflict>,
}

/// One configured name the namer could not honor.
pub(super) struct NameConflict {
    pub(super) chosen: String,
    pub(super) at: JsonPointer,
}

/// The names that the usable titles of more than one anonymous shape needing a name ask for.
///
/// Compared as the names they become, so `FooBar` and `Foo_Bar` are one title.
///
/// A title many shapes share is a label rather than a name: github inlines 461 copies of a schema
/// titled `User`.
/// Naming any one of them after it would hand the name to whichever is lowered first, and the
/// name would move whenever the vendor adds a schema earlier in the document.
fn shared_titles(
    resolved: &ResolvedDocument,
    shapes: &Shapes,
    needs_name: &BTreeSet<ShapeKey>,
    declared: &BTreeSet<ShapeKey>,
) -> BTreeSet<RustIdent> {
    let mut seen: BTreeSet<RustIdent> = BTreeSet::new();
    let mut shared = BTreeSet::new();
    for key in needs_name.difference(declared) {
        if shapes.get(key).is_none() {
            continue;
        }
        let Some(title) = usable_title(resolved, key) else {
            continue;
        };
        let name = RustIdent::type_name(&[title]);
        if !seen.insert(name.clone()) {
            shared.insert(name);
        }
    }
    shared
}

/// A shape's own title, when it reads as a type name rather than as prose or a label.
///
/// A type name starts with a capital: `UrlUserInput` names a type, where `Cache Control` is prose
/// and `int64` labels a branch.
fn usable_title(resolved: &ResolvedDocument, key: &ShapeKey) -> Option<String> {
    let title = crate::shape::docs_of(resolved, key).title?;
    let title = title.trim();
    let identifier = title.starts_with(|character: char| character.is_ascii_uppercase())
        && title
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_');
    identifier.then(|| title.to_owned())
}

/// The addresses of the branches that hold everything of their union, but for a `null`.
///
/// Such a union is no choice, so what is in the branch is named after the union rather than after
/// the number of the branch.
/// A union that is `declared` as a component keeps its name for itself.
fn whole_branches(shapes: &Shapes, declared: &BTreeSet<ShapeKey>) -> BTreeSet<Vec<String>> {
    let unnamed = shapes.entries().filter(|(key, _)| !declared.contains(*key));
    let branches = unnamed.filter_map(|(key, shape)| {
        let (Shape::Optional(ShapeRef::Key(inner)) | Shape::Alias(ShapeRef::Key(inner))) =
            peel(shape).1
        else {
            return None;
        };
        let union = shapes.address(key)?.tokens();
        let branch = shapes.address(inner)?.tokens();
        let is_branch = branch.len() == union.len() + 2 && branch.starts_with(union);
        is_branch.then(|| branch.to_vec())
    });
    branches.collect()
}

/// Which keys have to become named types.
///
/// The shapes with no anonymous form and the roots are obvious. The third group is not: a chain of
/// *anonymous* shapes that comes back to itself has no Rust form at all, because spelling it out
/// would never terminate — `Vec<Vec<Vec<…>>>`. So the anonymous shapes are checked for cycles among
/// themselves, and any that lie on one is given a name.
///
/// Restricting the graph to the anonymous keys is what keeps this from over-naming. Every schema in
/// a recursive group is *reachable* from a cycle, but only the ones on a cycle that no named type
/// interrupts actually need a name of their own — otherwise a list inside a recursive struct would
/// acquire a type nobody asked for.
fn names_needed(shapes: &Shapes, declared: &BTreeSet<ShapeKey>) -> BTreeSet<ShapeKey> {
    let mut needed: BTreeSet<ShapeKey> = shapes
        .keys()
        .filter(|key| {
            // The wrappers come off before the test: `Optional(Inline(Struct))` is an `Option`
            // *of a struct*, and it is the struct that has no anonymous form. Testing the
            // unpeeled shape sent every inline nullable struct, string enum, and union to
            // `inline()`, which can only answer `serde_json::Value` for them — silently.
            declared.contains(*key) || shapes.get(key).is_some_and(|shape| nameable(peel(shape).1))
        })
        .cloned()
        .collect();

    let anonymous: Vec<&ShapeKey> = shapes.keys().filter(|key| !needed.contains(*key)).collect();
    let numbered: BTreeMap<&ShapeKey, u32> = anonymous
        .iter()
        .enumerate()
        .filter_map(|(index, key)| u32::try_from(index).ok().map(|index| (*key, index)))
        .collect();

    let mut edges = Vec::new();
    for (key, &from) in &numbered {
        let Some(shape) = shapes.get(key) else {
            continue;
        };
        for child in crate::shape::child_keys(shape) {
            if let Some(&to) = numbered.get(&child) {
                edges.push((from, to));
            }
        }
    }
    let cycles = Sccs::of(anonymous.len(), &edges);
    for (key, &index) in &numbered {
        if cycles.recursive(index as usize) {
            needed.insert((*key).clone());
        }
    }
    needed
}

struct Lower<'a> {
    resolved: &'a ResolvedDocument,
    shapes: &'a Shapes,
    config: &'a Config,
    /// The `multipart/form-data` request bodies whose binary members become
    /// [`TypeRef::Upload`], because those members are file parts.
    uploads: UploadBodies,
    namer: Namer,
    /// The type each key lowers to, so a shape reached twice is one type.
    done: BTreeMap<ShapeKey, TypeRef>,
    types: Vec<Provisional>,
    /// The name a root asked for.
    hints: BTreeMap<ShapeKey, Vec<String>>,
    /// Where the root that gave each name wrote its schema.
    sites: BTreeMap<ShapeKey, JsonPointer>,
    /// The same, by the address of the root, for naming the shapes inside it.
    by_address: BTreeMap<String, Vec<String>>,
    /// See [`whole_branches`].
    whole_branches: BTreeSet<Vec<String>>,
    /// Which addresses are `components.schemas` entries, and under what name.
    components: BTreeMap<String, String>,
    /// Every key that has to become a named type.
    needs_name: BTreeSet<ShapeKey>,
    /// See [`Lowered::tag_branches`].
    tag_branches: BTreeSet<ShapeKey>,
    /// Properties whose optional-and-nullable distinction was collapsed, awaiting a position.
    collapses: Vec<Collapse>,
    /// Configured names the namer could not honor; see [`Lowered::name_conflicts`].
    name_conflicts: Vec<NameConflict>,
    /// The titles more than one shape that needs a name carries; see [`Lower::title_name`].
    shared_titles: BTreeSet<RustIdent>,
}

/// A wrapper peeled off a shape before its core is named.
#[derive(Clone, Copy)]
enum Wrap {
    Option,
}

impl Lower<'_> {
    /// The type a key lowers to, creating one if this is the first time it is asked for.
    fn key(&mut self, key: &ShapeKey, ctx: &mut Ctx) -> TypeRef {
        if let Some(existing) = self.done.get(key) {
            return existing.clone();
        }
        let Some(shape) = self.shapes.get(key) else {
            // A key with no shape cannot occur — classification reaches every key the work list
            // held — and if it did, "anything" is the sound answer.
            return TypeRef::Value;
        };
        let (wraps, core) = peel(shape);

        if self.needs_name.contains(key) {
            let index = self.reserve(key, &wraps, ctx);
            let core = core.clone();
            let kind = self.kind(&core, key, index, ctx);
            if let Some(slot) = self.types.get_mut(index.index()) {
                slot.kind = kind;
            }
            return self.done.get(key).cloned().unwrap_or(TypeRef::Value);
        }

        let lowered = wrap(&wraps, self.inline(core, key, ctx));
        self.done.insert(key.clone(), lowered.clone());
        lowered
    }

    /// Claim a name and an index for this key before its children are lowered.
    ///
    /// The order matters: a recursive shape reaches itself while its own children are being
    /// lowered, and it has to find the type it is going to be rather than start again.
    fn reserve(&mut self, key: &ShapeKey, wraps: &[Wrap], ctx: &mut Ctx) -> TypeIndex {
        let address = self
            .shapes
            .address(key)
            .cloned()
            .unwrap_or_else(JsonPointer::root);
        let rendered = address.to_string();
        // A union flattened beside a struct's members shares the struct's address, but neither
        // its component name nor a name the configuration gives it.
        let component = (!key.is_branches())
            .then(|| self.components.get(&rendered).cloned())
            .flatten();
        let segments = self.segments(key, &rendered);
        let configured = (!key.is_branches())
            .then(|| self.config.name_for(component.as_deref(), &rendered))
            .flatten();

        // Whether the document named the shape, by its component name or by its own title.
        let (ident, explicit, titled) = if let Some(chosen) = configured {
            let wanted = RustIdent::type_name(std::slice::from_ref(chosen));
            // A configured name joins the namer like any auto-derived one, so later claims step
            // around it instead of colliding into an `E0428` in source the caller never wrote.
            if !self.namer.take(&wanted) {
                self.name_conflicts.push(NameConflict {
                    chosen: chosen.clone(),
                    at: address.clone(),
                });
            }
            (wanted, true, false)
        } else if let Some(titled) =
            self.title_name(key, component.as_deref(), &segments, &address, ctx)
        {
            (titled, false, true)
        } else {
            {
                let named = self.namer.claim(&segments);
                if named.collided_with.is_some() {
                    // The sentence names no identifier on purpose: a detail that varies per
                    // occurrence cannot be aggregated, and `zoom` alone collides 19 times. The count
                    // is the finding, and the locations say where to look.
                    ctx.report(Diagnostic::new(
                        BreakageClass::CollidingTypeName,
                        Action::Warn,
                        address.clone(),
                        "the name this shape's position asks for is taken already, so it was given a \
                         numeric suffix; a `names` entry in the configuration can give it a better \
                         one",
                    ));
                }
                (named.ident, false, false)
            }
        };

        let index = TypeIndex(u32::try_from(self.types.len()).unwrap_or(u32::MAX));
        self.types.push(Provisional {
            rust_name: ident,
            docs: crate::shape::docs_of(self.resolved, key),
            // Replaced as soon as the children are lowered; a struct with no fields is the least
            // surprising thing to see if that ever failed to happen.
            kind: ContractKind::Struct { fields: Vec::new() },
            unknown_fields: self
                .config
                .unknown_fields_for(component.as_deref(), &rendered),
            declaration: self
                .sites
                .get(key)
                .cloned()
                .unwrap_or_else(|| address.clone()),
            origin: address,
            declared: component.is_some() || titled,
            explicit,
            component,
            form: Form::Strict { twin: None },
        });
        self.done
            .insert(key.clone(), wrap(wraps, TypeRef::Named(index)));
        index
    }

    /// The name a shape's own `title` gives it, when the title is a name and nothing has it.
    ///
    /// A schema exported from Rust titles every variant with its real name, and the position
    /// would only say which branch it is, which changes meaning when the vendor reorders them.
    /// A title is used only where it reads as an identifier, names this one shape, and says more
    /// than the member name the position already gives.
    /// A prose title such as `Cache Control`, a title other shapes share, or one that repeats its
    /// member's name keeps the positional name with its parent's context.
    /// A component's name, or one the configuration gives, is never taken by a title, whichever
    /// is lowered first, and a title that would take one is reported and falls back to the
    /// position too.
    fn title_name(
        &mut self,
        key: &ShapeKey,
        component: Option<&str>,
        segments: &[String],
        address: &JsonPointer,
        ctx: &mut Ctx,
    ) -> Option<RustIdent> {
        // A component is named after itself.
        if component.is_some() {
            return None;
        }
        let title = usable_title(self.resolved, key)?;
        if self
            .shared_titles
            .contains(&RustIdent::type_name(std::slice::from_ref(&title)))
        {
            return None;
        }
        // A title that only repeats the member's own name, in any case, says nothing the
        // position does not.
        let folded = |text: &str| {
            text.chars()
                .filter(char::is_ascii_alphanumeric)
                .map(|character| character.to_ascii_lowercase())
                .collect::<String>()
        };
        if segments
            .last()
            .is_some_and(|last| folded(last) == folded(&title))
        {
            return None;
        }
        let wanted = RustIdent::type_name(&[title]);
        let reserved = self
            .components
            .values()
            .chain(self.config.names.values())
            .any(|name| RustIdent::type_name(std::slice::from_ref(name)) == wanted);
        if reserved || !self.namer.take(&wanted) {
            // The sentence names no identifier, so the record aggregates like the positional one.
            ctx.report(Diagnostic::new(
                BreakageClass::CollidingTypeName,
                Action::Warn,
                address.clone(),
                "the name this shape's title asks for is taken already, so it is named after its \
                 position instead; a `names` entry in the configuration can give it a better one",
            ));
            return None;
        }
        Some(wanted)
    }

    /// The name segments for a shape: the root's own hint, or the nearest root's plus the way down.
    fn segments(&self, key: &ShapeKey, address: &str) -> Vec<String> {
        if let Some(hint) = self.hints.get(key) {
            return hint.clone();
        }
        let Some(pointer) = JsonPointer::parse(address) else {
            return vec!["Type".to_owned()];
        };
        let tokens = pointer.tokens();
        // The longest root address that this one sits inside names the ancestor; the tokens past it
        // say where inside. Walking down from the full address means the *nearest* root wins.
        for split in (0..=tokens.len()).rev() {
            let prefix = tokens.get(..split).unwrap_or_default();
            let rendered = prefix
                .iter()
                .fold(JsonPointer::root(), |at, token| at.child(token.clone()))
                .to_string();
            let Some(hint) = self.by_address.get(&rendered) else {
                continue;
            };
            let mut segments = hint.clone();
            let rest = tokens.get(split..).unwrap_or_default();
            for (offset, token) in rest.iter().enumerate() {
                let previous = if offset == 0 {
                    prefix.last()
                } else {
                    rest.get(offset - 1)
                };
                let is_whole = tokens
                    .get(..=split + offset)
                    .is_some_and(|at| self.whole_branches.contains(at));
                if !is_whole
                    && let Some(segment) = name::segment(token, previous.map(String::as_str))
                {
                    segments.push(segment);
                }
            }
            return segments;
        }
        // No root above it at all: name it after its whole address, which is still deterministic.
        tokens.to_vec()
    }

    /// The contract of a keyed union, with each anonymous payload named after its key.
    fn keyed(
        &mut self,
        keyed: &crate::shape::Keyed,
        key: &ShapeKey,
        ctx: &mut Ctx,
    ) -> ContractKind {
        // An anonymous payload is called after the enum and the key that names it, rather
        // than after the branch index its address holds; a named one keeps its own name.
        let address = self
            .shapes
            .address(key)
            .map(ToString::to_string)
            .unwrap_or_default();
        let base = self.segments(key, &address);
        for variant in &keyed.variants {
            let Some(ShapeRef::Key(payload)) = &variant.payload else {
                continue;
            };
            let mut hint = base.clone();
            hint.push(variant.name.clone());
            if let Some(at) = self.shapes.address(payload) {
                self.by_address
                    .entry(at.to_string())
                    .or_insert_with(|| hint.clone());
            }
            self.hints.entry(payload.clone()).or_insert(hint);
        }
        // The wire name becomes the Rust name.
        let mut used = Namer::default();
        let variants = keyed
            .variants
            .iter()
            .map(|variant| KeyedVariant {
                rust_name: used.unique(RustIdent::declared_variant(&variant.name)),
                wire_name: variant.name.clone(),
                payload: variant
                    .payload
                    .as_ref()
                    .map(|payload| self.reference(payload, key, ctx)),
            })
            .collect();
        ContractKind::KeyedEnum {
            variants,
            fallback: RustIdent::fallback_variant(),
        }
    }

    /// The kind of item a named type is.
    fn kind(
        &mut self,
        core: &Shape,
        key: &ShapeKey,
        index: TypeIndex,
        ctx: &mut Ctx,
    ) -> ContractKind {
        match core {
            Shape::Struct(structure) => {
                let (fields, unknown) = self.fields(structure, key, index, ctx);
                if let Some(slot) = self.types.get_mut(index.index()) {
                    slot.unknown_fields = unknown;
                }
                ContractKind::Struct { fields }
            }
            Shape::StringEnum(strings) => {
                let (variants, fallback) = string_variants(&strings.values);
                ContractKind::StringEnum {
                    variants,
                    fallback,
                    any_other: strings.any_other,
                }
            }
            Shape::Keyed(keyed) => self.keyed(keyed, key, ctx),
            Shape::Union(union) => self.union(union, key, index, ctx),
            // A one-member tuple struct is serde's newtype, which writes its member bare, so a
            // named singleton wraps the anonymous `(T,)` to keep the array.
            Shape::Tuple { items } if items.len() == 1 => ContractKind::Newtype {
                inner: self.inline(core, key, ctx),
            },
            Shape::Tuple { items, .. } => ContractKind::Tuple {
                items: items
                    .iter()
                    .map(|item| self.reference(item, key, ctx))
                    .collect(),
            },
            // A root whose shape has an anonymous form is a name for that form. Spelled variant
            // by variant rather than wildcarded: `nameable` and `inline` each hold their own
            // copy of "which shapes have no anonymous form", and a new shape falling into a
            // wildcard here would lower to a silent `pub type X = …` alias whether or not that
            // was the decision — the compiler hands the new variant's author all three sites
            // instead.
            other @ (Shape::Null
            | Shape::Scalar(_)
            | Shape::Format(_)
            | Shape::Map { .. }
            | Shape::Array { .. }
            | Shape::FixedArray { .. }
            | Shape::Optional(_)
            | Shape::Alias(_)
            | Shape::Any) => ContractKind::Alias {
                target: self.inline(other, key, ctx),
            },
        }
    }

    /// The type a shape with an anonymous form spells out.
    fn inline(&mut self, shape: &Shape, key: &ShapeKey, ctx: &mut Ctx) -> TypeRef {
        match shape {
            Shape::Null => TypeRef::Unit,
            Shape::Scalar(Scalar::Bool) => TypeRef::Bool,
            Shape::Scalar(Scalar::Integer(integer)) => TypeRef::Integer(*integer),
            Shape::Scalar(Scalar::Number) => TypeRef::F64,
            Shape::Scalar(Scalar::String) => TypeRef::String,
            Shape::Format(format) => TypeRef::Format(*format),
            Shape::Array { item } => TypeRef::Vec(Box::new(self.element(item.as_ref(), key, ctx))),
            Shape::Map { value } => TypeRef::Map(Box::new(self.element(value.as_ref(), key, ctx))),
            Shape::FixedArray { item, len } => {
                TypeRef::Array(Box::new(self.reference(item, key, ctx)), *len)
            }
            Shape::Tuple { items, .. } => TypeRef::Tuple(
                items
                    .iter()
                    .map(|item| self.reference(item, key, ctx))
                    .collect(),
            ),
            Shape::Optional(inner) | Shape::Alias(inner) => self.reference(inner, key, ctx),
            // `Any` is arbitrary JSON by definition.
            Shape::Any => TypeRef::Value,
            // The nameable shapes cannot be asked for inline: `names_needed` names every
            // key whose peeled core is one of them, and classification only ever inlines a shape
            // as the direct inner of an `Optional` at a keyed position. The assert keeps the
            // invariant honest; arbitrary JSON is the sound answer if it ever broke in release.
            Shape::Struct(_) | Shape::StringEnum(_) | Shape::Union(_) | Shape::Keyed(_) => {
                debug_assert!(
                    false,
                    "a nameable shape reached inline(); names_needed should have named its key"
                );
                TypeRef::Value
            }
        }
    }

    fn element(&mut self, value: Option<&ShapeRef>, key: &ShapeKey, ctx: &mut Ctx) -> TypeRef {
        match value {
            Some(value) => self.reference(value, key, ctx),
            // A list or map the document did not give an element type: anything may be in it.
            None => TypeRef::Value,
        }
    }

    /// The type a child position lowers to.
    fn reference(&mut self, reference: &ShapeRef, parent: &ShapeKey, ctx: &mut Ctx) -> TypeRef {
        match reference {
            ShapeRef::Key(key) => self.key(key, ctx),
            ShapeRef::Inline(shape) => {
                let (wraps, core) = peel(shape);
                wrap(&wraps, self.inline(core, parent, ctx))
            }
        }
    }

    /// A struct's fields, and the unknown-member policy its schema implies.
    fn fields(
        &mut self,
        structure: &crate::shape::Struct,
        key: &ShapeKey,
        index: TypeIndex,
        ctx: &mut Ctx,
    ) -> (Vec<FieldContract>, UnknownFields) {
        let mut used = Namer::default();
        let mut fields = Vec::new();
        let origin = self
            .types
            .get(index.index())
            .map_or_else(JsonPointer::root, |contract| contract.origin.clone());

        let multipart_body = self.uploads.in_place.contains(key);
        for field in &structure.fields {
            // A member whose type reads `null` as a value of its own is nullable too, because an
            // `Option` around it reads a present `null` as absent.
            // A required one holds the `null` in its own type and needs no `Option`.
            let nullable = self.optional_behind_aliases(&field.shape)
                || (!field.required && self.holds_null(&field.shape));
            // What collapsing the member onto one `Option` costs: an `Option` of a type that holds
            // `null` itself can still write one out.
            let collapse = if self.carries_null(&field.shape) {
                CollapseKind::NullReadsAbsent
            } else {
                CollapseKind::Presence
            };
            let inner = self.reference(&field.shape, key, ctx);
            // A binary member of a multipart body is a file part, and a file part is bytes plus
            // metadata no `String` carries.
            let inner = if multipart_body {
                upload_shape(self.shapes, &field.shape, 0).unwrap_or(inner)
            } else {
                inner
            };
            let position = origin.child("properties").child(field.wire.clone());
            // An access marker names the direction the member travels; whether this type also
            // crosses the *other* direction is the API model's knowledge, so the fact is recorded
            // here and priced there — the same split the presence collapse below uses. Dropping
            // the markers with no record made a `readOnly` member a silent fidelity gap.
            if field.read_only {
                self.collapses.push(Collapse {
                    owner: index,
                    at: position.clone(),
                    kind: CollapseKind::ReadOnly,
                });
            }
            if field.write_only {
                self.collapses.push(Collapse {
                    owner: index,
                    at: position.clone(),
                    kind: CollapseKind::WriteOnly,
                });
            }
            let (presence, ty, skip) =
                self.field_presence(field.required, nullable, collapse, inner, index, position);
            let default = self.default(field, &origin, ctx);
            fields.push(FieldContract {
                rust_name: unique_field(&mut used, &field.wire),
                wire_name: field.wire.clone(),
                ty,
                presence,
                default,
                skip_serializing_if: skip,
                capture: None,
                docs: field.docs.clone(),
            });
        }

        let policy = self
            .types
            .get(index.index())
            .map_or(UnknownFields::Ignore, |contract| contract.unknown_fields);
        // The union beside the fields reads every member they leave, so the struct keeps them
        // all for it whatever the caller's policy, and each branch applies its own.
        if let Some(flattened) = &structure.flattened {
            let member = self.flattened_member(flattened, key, index, &mut used, ctx);
            fields.push(member);
            return (fields, UnknownFields::Capture);
        }
        let (captured, policy) = match &structure.extra {
            // The document says what an undeclared member may be, which is a statement the
            // caller's policy does not get to override: capturing them is the faithful reading,
            // and what arrives there arrives by contract.
            Extra::Typed(value) => {
                let element = self.reference(value, key, ctx);
                (Some((element, Capture::Declared)), UnknownFields::Capture)
            }
            Extra::Denied => (None, UnknownFields::Deny),
            // The caller asked to keep what the document never mentioned: kept, but still drift
            // when a lenient decode reports what it saw.
            Extra::Open => match policy {
                UnknownFields::Capture => (
                    Some((TypeRef::Value, Capture::Undeclared)),
                    UnknownFields::Capture,
                ),
                other => (None, other),
            },
        };
        if let Some((element, capture)) = captured {
            fields.push(FieldContract {
                rust_name: unique_field(&mut used, "extra"),
                // A flattened member has no wire name of its own: it *is* the leftovers.
                wire_name: String::new(),
                ty: TypeRef::Map(Box::new(element)),
                presence: Presence::Required,
                default: None,
                skip_serializing_if: SkipRule::Never,
                capture: Some(capture),
                docs: Docs {
                    title: None,
                    description: Some(
                        "Members the description did not declare, kept verbatim.".to_owned(),
                    ),
                    deprecated: false,
                },
            });
        }
        (fields, policy)
    }

    /// The member holding the union declared beside a struct's fields, which reads every member
    /// they leave.
    ///
    /// The union is named after the struct that holds it, whatever named that struct.
    fn flattened_member(
        &mut self,
        flattened: &ShapeRef,
        key: &ShapeKey,
        index: TypeIndex,
        used: &mut Namer,
        ctx: &mut Ctx,
    ) -> FieldContract {
        let parent = self
            .types
            .get(index.index())
            .map(|contract| contract.rust_name.as_str().to_owned())
            .unwrap_or_default();
        if let ShapeRef::Key(branches) = flattened {
            self.hints
                .entry(branches.clone())
                .or_insert_with(|| vec![parent, "Variant".to_owned()]);
        }
        FieldContract {
            rust_name: unique_field(used, "variant"),
            // A flattened member has no wire name of its own: it *is* the leftovers.
            wire_name: String::new(),
            ty: self.reference(flattened, key, ctx),
            presence: Presence::Required,
            default: None,
            skip_serializing_if: SkipRule::Never,
            capture: Some(Capture::Union),
            docs: Docs {
                title: None,
                description: Some(
                    "The `oneOf`/`anyOf` declared beside the other members, which holds every \
                     member they do not name."
                        .to_owned(),
                ),
                deprecated: false,
            },
        }
    }

    /// The generated representation of one property's declared presence states.
    fn field_presence(
        &mut self,
        required: bool,
        nullable: bool,
        collapse: CollapseKind,
        inner: TypeRef,
        owner: TypeIndex,
        position: JsonPointer,
    ) -> (Presence, TypeRef, SkipRule) {
        let (presence, skip) = match (required, nullable) {
            (true, false) => (Presence::Required, SkipRule::Never),
            // Already an `Option` from the shape: the key is there and may be null.
            (true, true) => (Presence::Nullable, SkipRule::Never),
            (false, false) => (Presence::Optional, SkipRule::WhenNone),
            (false, true) if self.config.preserves_optional_nullable_at(&position) => {
                (Presence::OptionalNullable, SkipRule::WhenOmitted)
            }
            (false, true) => {
                // Recorded rather than reported. The finding is real here, but *which half of the
                // API it costs* is not knowable here: a collapse on the way in loses a caller's
                // explicit null, and one on the way out loses a server's — different consequences,
                // and nothing knows a position until the API model exists.
                self.collapses.push(Collapse {
                    owner,
                    at: position,
                    kind: collapse,
                });
                (Presence::OptionalNullable, SkipRule::WhenNone)
            }
        };
        (presence, spelled(presence, skip, inner), skip)
    }

    /// A second type for a body sent as `multipart/form-data` whose schema another wire position
    /// also uses: the ordinary type with every file member an upload.
    ///
    /// Only the body's own members change.
    /// A nested object is a JSON part, and a recursive reference names the body as a value, so
    /// both keep the ordinary types they already name.
    /// The form is named after the ordinary type, which keeps its name.
    ///
    /// Returns the ordinary type's index and the form's.
    fn multipart_form(&mut self, key: &ShapeKey) -> Option<(TypeIndex, TypeIndex)> {
        let shapes = self.shapes;
        let structure = body_struct(shapes, key)?;
        let mut lowered = self.done.get(key)?;
        while let TypeRef::Option(inner) = lowered {
            lowered = inner;
        }
        let TypeRef::Named(ordinary) = *lowered else {
            return None;
        };
        let mut form = self.types.get(ordinary.index())?.clone();
        let ContractKind::Struct { fields } = &mut form.kind else {
            return None;
        };
        // The declared members come first and in order; a capture member after them has no
        // member of the schema to pair with.
        for (field, member) in fields.iter_mut().zip(&structure.fields) {
            if let Some(upload) = upload_shape(shapes, &member.shape, 0) {
                field.ty = spelled(field.presence, field.skip_serializing_if, upload);
            }
        }
        let segments = [form.rust_name.as_str().to_owned(), "Multipart".to_owned()];
        form.rust_name = self.namer.unique(RustIdent::type_name(&segments));
        form.explicit = false;
        let index = TypeIndex(u32::try_from(self.types.len()).unwrap_or(u32::MAX));
        self.types.push(form);
        Some((ordinary, index))
    }

    /// Whether a member's type reads `null`: arbitrary JSON, `null` itself, an `Option`, or an
    /// untagged union with a branch that does, directly or through an alias.
    fn holds_null(&self, reference: &ShapeRef) -> bool {
        self.holds_null_within(reference, &mut BTreeSet::new())
    }

    /// Whether the value a member's `Option` holds can be `null` itself, so that the member can
    /// still write a `null` out.
    ///
    /// It follows the type lowering builds: an inlined alias is its target, and a named type is
    /// the value itself, unless an `Option` came off it so that its core could be named.
    fn carries_null(&self, reference: &ShapeRef) -> bool {
        let mut current = reference;
        let mut seen: BTreeSet<&ShapeKey> = BTreeSet::new();
        loop {
            if let ShapeRef::Key(key) = current
                && self.needs_name.contains(key)
                && let Some(shape) = self.shapes.get(key)
            {
                let (wraps, core) = peel(shape);
                // The field's `Option` is the outermost one, so a second keeps a `null` inside.
                return match wraps.len() {
                    0 => self.holds_null(current),
                    1 => self.shape_holds_null(core, &mut BTreeSet::new()),
                    _ => true,
                };
            }
            match self.shape_of(current) {
                Some(Shape::Optional(inner)) => return self.holds_null(inner),
                Some(Shape::Alias(inner)) => {
                    if let ShapeRef::Key(key) = inner
                        && !seen.insert(key)
                    {
                        return false;
                    }
                    current = inner;
                }
                _ => return self.holds_null(current),
            }
        }
    }

    /// Whether a member's shape is an `Optional`, itself or at the end of a chain of aliases.
    ///
    /// An alias lowers to a name for what it names, so a required member typed by an alias of a
    /// nullable shape holds `null` exactly as one typed by that shape does.
    fn optional_behind_aliases(&self, reference: &ShapeRef) -> bool {
        let mut current = reference;
        let mut seen: BTreeSet<&ShapeKey> = BTreeSet::new();
        loop {
            if let ShapeRef::Key(key) = current
                && !seen.insert(key)
            {
                return false;
            }
            match self.shape_of(current) {
                Some(Shape::Optional(_)) => return true,
                Some(Shape::Alias(inner)) => current = inner,
                _ => return false,
            }
        }
    }

    fn holds_null_within<'a>(
        &'a self,
        reference: &'a ShapeRef,
        seen: &mut BTreeSet<&'a ShapeKey>,
    ) -> bool {
        if let ShapeRef::Key(key) = reference
            && !seen.insert(key)
        {
            return false;
        }
        self.shape_of(reference)
            .is_some_and(|shape| self.shape_holds_null(shape, seen))
    }

    fn shape_holds_null<'a>(&'a self, shape: &'a Shape, seen: &mut BTreeSet<&'a ShapeKey>) -> bool {
        match shape {
            Shape::Any | Shape::Null | Shape::Optional(_) => true,
            Shape::Alias(inner) => self.holds_null_within(inner, seen),
            Shape::Union(union) => match &union.tag {
                None => union
                    .variants
                    .iter()
                    .any(|variant| self.holds_null_within(&variant.shape, seen)),
                // The tagged variants read only objects, which carry the tag.
                Some(tag) => tag
                    .kinds
                    .iter()
                    .any(|kind| self.holds_null_within(kind, seen)),
            },
            _ => false,
        }
    }

    fn shape_of<'a>(&'a self, reference: &'a ShapeRef) -> Option<&'a Shape> {
        match reference {
            ShapeRef::Key(key) => self.shapes.get(key),
            ShapeRef::Inline(shape) => Some(shape),
        }
    }

    /// Keep a default only if it could be a value of the field's own schema.
    ///
    /// The rule is [`crate::shape::Fit`] — the same one the example checker runs, so the two
    /// verdicts about one JSON value cannot disagree. It is one-sided on purpose: a default is
    /// dropped only when it certainly cannot deserialize into the generated type, because a
    /// default that does not typecheck is worse than none, and one dropped on a guess is worse
    /// than either.
    fn default(
        &self,
        field: &crate::shape::Field,
        origin: &JsonPointer,
        ctx: &mut Ctx,
    ) -> Option<Value> {
        let default = field.default.as_ref()?;
        // A `null` default on an optional member says the server assumes nothing when the member
        // is absent. The generated field is an `Option` precisely because the member may be
        // absent, so `null` deserializes into it whatever the property's own schema says.
        if default.is_null() && !field.required {
            return Some(default.clone());
        }
        let Some(reason) = Fit::new(self.shapes, "the default").through(default, &field.shape)
        else {
            return Some(default.clone());
        };
        ctx.report(Diagnostic::new(
            BreakageClass::InvalidDefault,
            Action::Repair,
            origin
                .child("properties")
                .child(field.wire.clone())
                .child("default"),
            format!(
                "the declared default contradicts the property's own schema: {reason}; dropped \
                 it, because a default that does not typecheck is worse than none"
            ),
        ));
        None
    }

    /// Give every variant of an untagged union a distinct name, and name its fallback.
    ///
    /// An untagged union has no wire name to use — nothing on the wire says which variant a
    /// payload is — so the name falls back to the type each variant holds.
    fn variants(&self, types: Vec<TypeRef>) -> (Vec<VariantContract>, RustIdent) {
        let mut used = Namer::default();
        let variants = types
            .into_iter()
            .map(|ty| VariantContract {
                rust_name: used.unique(RustIdent::declared_variant(&self.variant_name(&ty))),
                ty,
            })
            .collect();
        (variants, RustIdent::fallback_variant())
    }

    /// The kind of item a union is: matched by shape, or by the tag its variants are named by.
    fn union(
        &mut self,
        union: &Union,
        key: &ShapeKey,
        index: TypeIndex,
        ctx: &mut Ctx,
    ) -> ContractKind {
        let consumed = union
            .tag
            .as_ref()
            .is_some_and(|tag| tag.style == TagStyle::Consumed);
        let variants = union
            .variants
            .iter()
            .map(|variant| {
                // Whether a consumed-tag branch's payload is left with nothing to hold is
                // decided once its direction is known; see [`super::unit`].
                if let (true, ShapeRef::Key(branch)) = (consumed, &variant.shape) {
                    self.tag_branches.insert(branch.clone());
                }
                (
                    self.reference(&variant.shape, key, ctx),
                    variant.tag.clone(),
                    variant.aliases.clone(),
                )
            })
            .collect::<Vec<_>>();
        match &union.tag {
            None => {
                let (variants, fallback) =
                    self.variants(variants.into_iter().map(|(ty, ..)| ty).collect());
                ContractKind::Enum { variants, fallback }
            }
            Some(tag) => {
                // Branches no tag names are only ever admitted beside a carried tag.
                let named = tagged_variants(variants)
                    .filter(|_| tag.style == TagStyle::Carried || tag.kinds.is_empty());
                if let Some((mut variants, fallback)) = named {
                    if tag.shared {
                        self.name_by_type(&mut variants);
                    }
                    let kinds = tag
                        .kinds
                        .iter()
                        .map(|kind| self.reference(kind, key, ctx))
                        .collect();
                    let kinds = self.kind_variants(kinds, &variants);
                    match tag.style {
                        TagStyle::Consumed => ContractKind::TaggedEnum {
                            tag: tag.property.clone(),
                            variants,
                            fallback,
                        },
                        TagStyle::Carried => ContractKind::CarriedTagEnum {
                            tag: tag.property.clone(),
                            variants,
                            kinds,
                            routes: TagRoutes {
                                absent: tag.absent,
                                null: tag.null,
                            },
                            fallback,
                        },
                    }
                } else {
                    // A tagged union with a variant nothing names is what
                    // [`crate::shape::discriminate`] demotes before lowering ever runs, and
                    // a consumed tag beside branches of other kinds is never admitted,
                    // so this arm is the pipeline contract breaking rather than a
                    // document shape. The same demotion is applied here, because the
                    // alternatives are both the forbidden failure mode: rendering the
                    // union untagged matches whichever branch parses first, and rendering
                    // it tagged writes a Rust variant name progeny made up onto the wire.
                    ctx.report(Diagnostic::new(
                        BreakageClass::DiscriminatorEdgeCase,
                        Action::Degrade,
                        self.types
                            .get(index.index())
                            .map_or_else(JsonPointer::root, |slot| slot.origin.clone()),
                        "this union declares a discriminator, but nothing says what one \
                         of its variants' tags would read; the value is typed as \
                         arbitrary JSON rather than tagged with an invented name",
                    ));
                    ContractKind::Alias {
                        target: TypeRef::Value,
                    }
                }
            }
        }
    }

    /// Name the variants of a tagged union that no tag names after their types, as an untagged
    /// union's are, apart from the names its tagged variants took.
    fn kind_variants(&self, types: Vec<TypeRef>, tagged: &[TaggedVariant]) -> Vec<VariantContract> {
        let mut used = Namer::default();
        for variant in tagged {
            used.take(&variant.rust_name);
        }
        types
            .into_iter()
            .map(|ty| VariantContract {
                rust_name: used.unique(RustIdent::declared_variant(&self.variant_name(&ty))),
                ty,
            })
            .collect()
    }

    /// Name each variant of a union whose variants share a value of its tag after its type, as an
    /// untagged union's are, because the value names more than one of them.
    fn name_by_type(&self, variants: &mut [TaggedVariant]) {
        let mut used = Namer::default();
        for variant in variants {
            variant.rust_name =
                used.unique(RustIdent::declared_variant(&self.variant_name(&variant.ty)));
        }
    }

    /// What to call a variant holding this type.
    fn variant_name(&self, ty: &TypeRef) -> String {
        match ty {
            TypeRef::Named(index) => self
                .types
                .get(index.index())
                .map_or_else(|| "Variant".to_owned(), |it| it.rust_name.to_string()),
            TypeRef::Unit => "Null".to_owned(),
            TypeRef::Bool => "Boolean".to_owned(),
            TypeRef::Integer(_) => "Integer".to_owned(),
            TypeRef::F64 => "Number".to_owned(),
            TypeRef::String => "Text".to_owned(),
            TypeRef::Format(format) => format_name(*format).to_owned(),
            TypeRef::Upload => "Upload".to_owned(),
            TypeRef::Value => "Any".to_owned(),
            TypeRef::Option(inner) | TypeRef::Presence(inner) | TypeRef::Boxed(inner) => {
                self.variant_name(inner)
            }
            TypeRef::Vec(inner) | TypeRef::Array(inner, _) => {
                format!("{}List", self.variant_name(inner))
            }
            TypeRef::Map(inner) => format!("{}Map", self.variant_name(inner)),
            TypeRef::Tuple(_) => "Tuple".to_owned(),
        }
    }
}

/// Pair every variant of a tagged union with the tag value that names it, or nothing if any value
/// is missing.
///
/// The names are the tag values themselves, because that is what the document calls the variants
/// and what a reader of a payload sees. The `None` is the discharge of the shape layer's
/// proposal-phase `Option`: a value may legitimately be unknown while a tag is merely *proposed*,
/// but [`crate::shape::discriminate`] demotes every union where one stayed unknown, so a settled
/// tagged union always has all of them — and the caller treats `None` as that guarantee having
/// broken.
fn tagged_variants(
    types: Vec<(TypeRef, Option<String>, Vec<String>)>,
) -> Option<(Vec<TaggedVariant>, RustIdent)> {
    let mut used = Namer::default();
    let variants = types
        .into_iter()
        .map(|(ty, tag, aliases)| {
            let tag_value = tag?;
            Some(TaggedVariant {
                rust_name: used.unique(RustIdent::declared_variant(&tag_value)),
                ty,
                tag_value,
                aliases,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some((variants, RustIdent::fallback_variant()))
}

fn format_name(format: Format) -> &'static str {
    match format {
        Format::DateTime => "DateTime",
        Format::Date => "Date",
        Format::Time => "Time",
        Format::Uuid => "Uuid",
        Format::Ip => "Ip",
        Format::Ipv4 => "Ipv4",
        Format::Ipv6 => "Ipv6",
        Format::Base64 => "Base64",
        Format::Binary => "Binary",
    }
}

/// Peel the wrappers a shape puts around the thing that needs a name.
///
/// `type: ["object", "null"]` with properties is an `Option` of a struct, and it is the *struct*
/// that needs the name — so the wrapper comes off before naming and goes back on afterwards.
fn peel(shape: &Shape) -> (Vec<Wrap>, &Shape) {
    let mut wraps = Vec::new();
    let mut current = shape;
    loop {
        match current {
            Shape::Optional(ShapeRef::Inline(inner)) => {
                wraps.push(Wrap::Option);
                current = inner;
            }
            Shape::Alias(ShapeRef::Inline(inner)) => current = inner,
            _ => return (wraps, current),
        }
    }
}

fn wrap(wraps: &[Wrap], mut ty: TypeRef) -> TypeRef {
    for _ in wraps.iter().rev() {
        ty = TypeRef::Option(Box::new(ty));
    }
    ty
}

/// The most positions an anonymous tuple has, because Rust implements `Debug` for tuples only up
/// to 12 elements.
///
/// A longer tuple is a named tuple struct, whose derives work member by member.
const MAX_INLINE_TUPLE: usize = 12;

/// Whether a shape has no anonymous Rust form, or none that implements every derive.
fn nameable(shape: &Shape) -> bool {
    match shape {
        Shape::Struct(_) | Shape::StringEnum(_) | Shape::Union(_) | Shape::Keyed(_) => true,
        Shape::Tuple { items } => items.len() > MAX_INLINE_TUPLE,
        _ => false,
    }
}

fn string_variants(values: &[String]) -> (Vec<StringVariant>, RustIdent) {
    let mut used = Namer::default();
    let variants = values
        .iter()
        .map(|value| StringVariant {
            rust_name: used.unique(RustIdent::declared_variant(value)),
            wire_name: value.clone(),
        })
        .collect();
    (variants, RustIdent::fallback_variant())
}

/// Every schema position that puts a type on a wire, split by whether it is a multipart body.
struct WirePositions {
    /// The schemas of `multipart/form-data` request bodies.
    multipart: Vec<ShapeKey>,
    /// Body schemas of every other media type, response schemas, and parameter schemas.
    elsewhere: BTreeSet<ShapeKey>,
}

/// One media-type map's schemas into the split, with multipart request bodies kept apart.
fn split_content(
    resolved: &ResolvedDocument,
    positions: &mut WirePositions,
    content: Option<&BTreeMap<String, crate::doc::MediaType>>,
) {
    for (media_type, entry) in content.into_iter().flatten() {
        let Some(id) = entry.schema else { continue };
        let key = crate::shape::key_of(resolved, id);
        if crate::doc::is_multipart_media_type(media_type) {
            positions.multipart.push(key);
        } else {
            positions.elsewhere.insert(key);
        }
    }
}

/// Every schema of a media-type map into `elsewhere`, for positions that are never multipart
/// request bodies.
fn other_content(
    resolved: &ResolvedDocument,
    positions: &mut WirePositions,
    content: Option<&BTreeMap<String, crate::doc::MediaType>>,
) {
    for (_, entry) in content.into_iter().flatten() {
        if let Some(id) = entry.schema {
            positions
                .elsewhere
                .insert(crate::shape::key_of(resolved, id));
        }
    }
}

fn parameter_positions(
    resolved: &ResolvedDocument,
    positions: &mut WirePositions,
    node: &crate::doc::MaybeRef<crate::doc::Parameter>,
) {
    let Some(parameter) = resolved.item(node) else {
        return;
    };
    if let Some(id) = parameter.schema {
        positions
            .elsewhere
            .insert(crate::shape::key_of(resolved, id));
    }
    other_content(resolved, positions, parameter.content.as_ref());
}

fn response_positions(
    resolved: &ResolvedDocument,
    positions: &mut WirePositions,
    node: &crate::doc::MaybeRef<crate::doc::Response>,
) {
    if let Some(response) = resolved.item(node) {
        other_content(resolved, positions, response.content.as_ref());
        // Response headers are shape roots with named types even though no renderer puts them
        // on a wire yet; the retype must already treat them as foreign positions so that making
        // them rendered one day cannot silently put the upload object form into a header type.
        for header in response.headers.iter().flatten().map(|(_, node)| node) {
            header_positions(resolved, positions, header);
        }
    }
}

fn header_positions(
    resolved: &ResolvedDocument,
    positions: &mut WirePositions,
    node: &crate::doc::MaybeRef<crate::doc::Header>,
) {
    let Some(header) = resolved.item(node) else {
        return;
    };
    if let Some(id) = header.schema {
        positions
            .elsewhere
            .insert(crate::shape::key_of(resolved, id));
    }
    other_content(resolved, positions, header.content.as_ref());
}

/// Collect every wire position from the document itself, because which wire a schema rides is a
/// fact about positions and the positions are the document's to declare.
///
/// The `elsewhere` side is deliberately broad — it includes `components` entries no operation
/// references, and positions whose body never serializes the schema (a `text/plain` body is a
/// `String` whatever its schema says) — because the set only ever decides whether a multipart
/// body needs a form of its own.
/// Erring broad costs one more type; erring narrow silently changes a JSON wire.
fn wire_positions(resolved: &ResolvedDocument) -> WirePositions {
    let mut positions = WirePositions {
        multipart: Vec::new(),
        elsewhere: BTreeSet::new(),
    };
    let document = resolved.document();
    let routes = document
        .paths
        .as_ref()
        .map(|paths| &paths.items)
        .into_iter()
        .chain(document.webhooks.as_ref());
    for items in routes {
        for item in items.values() {
            let Some(item) = resolved.item(item) else {
                continue;
            };
            for node in item.parameters.iter().flatten() {
                parameter_positions(resolved, &mut positions, node);
            }
            for (_, operation) in item.operations() {
                for node in operation.parameters.iter().flatten() {
                    parameter_positions(resolved, &mut positions, node);
                }
                if let Some(node) = &operation.request_body
                    && let Some(body) = resolved.item(node)
                {
                    split_content(resolved, &mut positions, body.content.as_ref());
                }
                for node in operation
                    .responses
                    .iter()
                    .flat_map(|responses| responses.statuses.values())
                    .chain(
                        operation
                            .responses
                            .iter()
                            .filter_map(|responses| responses.default.as_ref()),
                    )
                {
                    response_positions(resolved, &mut positions, node);
                }
            }
        }
    }
    if let Some(components) = &document.components {
        for (_, node) in components.request_bodies.iter().flatten() {
            if let Some(body) = resolved.item(node) {
                split_content(resolved, &mut positions, body.content.as_ref());
            }
        }
        for (_, node) in components.responses.iter().flatten() {
            response_positions(resolved, &mut positions, node);
        }
        for (_, node) in components.parameters.iter().flatten() {
            parameter_positions(resolved, &mut positions, node);
        }
        for (_, node) in components.headers.iter().flatten() {
            header_positions(resolved, &mut positions, node);
        }
    }
    positions
}

/// The `multipart/form-data` request bodies whose binary members become [`TypeRef::Upload`].
#[derive(Default)]
struct UploadBodies {
    /// Bodies no other wire position sees, whose one type holds the uploads itself.
    in_place: BTreeSet<ShapeKey>,
    /// Bodies with a file member whose schema something else also uses: another wire position,
    /// or another multipart body that nests it as a JSON part.
    ///
    /// Their ordinary type keeps the JSON spelling `String` for those other positions, and the
    /// multipart positions get a form of their own: see [`Lower::multipart_form`].
    specialized: BTreeSet<ShapeKey>,
}

/// Sort every multipart request body by whether its type can hold the uploads itself.
///
/// The upload object form on a wire the document types as a plain string would change that wire
/// silently, so a body any other position can see keeps its ordinary type for them.
fn upload_bodies(resolved: &ResolvedDocument, shapes: &Shapes) -> UploadBodies {
    let positions = wire_positions(resolved);
    // Each multipart position is resolved to the core key its struct lowers under before
    // anything else looks at it — see [`core_key`].
    let multipart: Vec<ShapeKey> = positions
        .multipart
        .iter()
        .map(|key| core_key(shapes, key))
        .collect();
    // Everything a non-multipart position can see, plus everything *below* a multipart body's
    // own fields. A file member only ever references a binary scalar, which has no members to
    // retype, so seeding every child never makes a legitimate upload root need a second form.
    let mut queue: Vec<ShapeKey> = positions.elsewhere.iter().cloned().collect();
    for key in &multipart {
        if let Some(shape) = shapes.get(key) {
            queue.extend(crate::shape::child_keys(shape));
        }
    }
    let mut reachable: BTreeSet<ShapeKey> = BTreeSet::new();
    while let Some(key) = queue.pop() {
        if !reachable.insert(key.clone()) {
            continue;
        }
        if let Some(shape) = shapes.get(&key) {
            queue.extend(crate::shape::child_keys(shape));
        }
    }
    let mut bodies = UploadBodies::default();
    for key in multipart {
        if !reachable.contains(&key) {
            bodies.in_place.insert(key);
        } else if has_file_member(shapes, &key) {
            bodies.specialized.insert(key);
        }
    }
    bodies
}

/// Whether the shape has a member [`upload_shape`] would retype, mirrored at shape level: an
/// array of files is a file, and anything else is a JSON part.
fn has_file_member(shapes: &Shapes, key: &ShapeKey) -> bool {
    body_struct(shapes, key).is_some_and(|structure| {
        structure
            .fields
            .iter()
            .any(|field| upload_shape(shapes, &field.shape, 0).is_some())
    })
}

/// The struct a multipart body's core key lowers, looking through a nullable wrapper as
/// [`Lower::key`] does.
fn body_struct<'a>(shapes: &'a Shapes, key: &ShapeKey) -> Option<&'a crate::shape::Struct> {
    match peel(shapes.get(key)?).1 {
        Shape::Struct(structure) => Some(structure),
        _ => None,
    }
}

/// The type a member spells around the type its schema lowered to, by its presence and skip rule.
///
/// The skip rule tells the two optional-and-nullable spellings apart: [`SkipRule::WhenOmitted`]
/// belongs to the three-state presence type, and [`SkipRule::WhenNone`] to the collapsed `Option`.
fn spelled(presence: Presence, skip: SkipRule, inner: TypeRef) -> TypeRef {
    match (presence, skip) {
        (Presence::Required | Presence::Nullable, _) => inner,
        (Presence::Optional, _) => TypeRef::Option(Box::new(inner)),
        (Presence::OptionalNullable, SkipRule::WhenOmitted) => match inner {
            TypeRef::Option(value) => TypeRef::Presence(value),
            // Multipart file detection replaces the nullable wrapper with the richer upload
            // payload before presence is ruled on.
            other => TypeRef::Presence(Box::new(other)),
        },
        // A type that holds `null` itself has no `Option` from the shape yet.
        (Presence::OptionalNullable, _) => match inner {
            TypeRef::Option(_) => inner,
            other => TypeRef::Option(Box::new(other)),
        },
    }
}

/// The file-part type a binary-shaped member of a multipart body lowers to, or `None` where the
/// member is not binary-shaped and keeps its lowered type.
///
/// Wrappers that keep the member a file part are looked through: an optional file is still a
/// file, and an array of files is one part per file. The decision — and the wrapper structure of
/// the answer — is the *shape's*, because a `$ref` to a named binary alias lowers to the
/// component's bare name, and judging the lowered type alone would keep the JSON spelling where
/// the wire wants a file part. Anything that is not binary-shaped — a nested object, a plain
/// string — answers `None` and stays a JSON part with its own rules.
fn upload_shape(shapes: &Shapes, reference: &ShapeRef, depth: usize) -> Option<TypeRef> {
    if depth > 16 {
        return None;
    }
    let shape = match reference {
        ShapeRef::Inline(shape) => shape,
        ShapeRef::Key(key) => shapes.get(key)?,
    };
    match shape {
        Shape::Format(Format::Binary) => Some(TypeRef::Upload),
        Shape::Optional(inner) => Some(TypeRef::Option(Box::new(upload_shape(
            shapes,
            inner,
            depth + 1,
        )?))),
        Shape::Alias(inner) => upload_shape(shapes, inner, depth + 1),
        Shape::Array { item: Some(item) } => Some(TypeRef::Vec(Box::new(upload_shape(
            shapes,
            item,
            depth + 1,
        )?))),
        Shape::FixedArray { item, len } => Some(TypeRef::Array(
            Box::new(upload_shape(shapes, item, depth + 1)?),
            *len,
        )),
        _ => None,
    }
}

/// The key a multipart position's struct actually lowers under.
///
/// Wrapper shapes — a single-branch `oneOf` classifies as an `Alias` of its target, a nullable
/// body as an `Optional` — hand their core to [`Lower::key`] under the *target's* key, and that
/// is the key `fields()` consults for the retype. The collector has to speak about the same key:
/// recording the wrapper's own key silently skips the retype, and seeding the wrapper's children
/// counts the core itself as a foreign wire position and manufactures a conflict.
fn core_key(shapes: &Shapes, key: &ShapeKey) -> ShapeKey {
    let mut current = key.clone();
    let mut seen: BTreeSet<ShapeKey> = BTreeSet::new();
    while seen.insert(current.clone()) {
        let Some(shape) = shapes.get(&current) else {
            break;
        };
        match peel(shape).1 {
            Shape::Alias(ShapeRef::Key(next)) | Shape::Optional(ShapeRef::Key(next)) => {
                current = next.clone();
            }
            _ => break,
        }
    }
    current
}

/// A field name that no other field of the same struct already has.
fn unique_field(used: &mut Namer, wire: &str) -> RustIdent {
    used.unique(RustIdent::field(wire))
}

//! Reference resolution: `$ref` strings become ids, once, before any layer reads them.
//!
//! Parsing stores every reference exactly as written, so that a broken one is a finding rather
//! than a parse failure. This is the phase that turns those strings into addresses, and it is
//! deliberately the only phase that does: after it, no code path needs to know what a JSON
//! Pointer is to read a schema, and no code path can silently disagree with another about where
//! `#/components/schemas/Pet` points.
//!
//! It sits after both models rather than inside either, because it needs both: a schema `$ref`
//! resolves to a [`SchemaId`], and a document-level `$ref` resolves to a component of the
//! document tree. (The layout sketch in the plan filed it under `schema/`; the module-layer lint
//! is what caught that resolution cannot live to the left of the document model it reads.)
//!
//! **Scope, decided by measurement.** The corpus holds 0 external-file references, 0 `$dynamicRef`
//! and 0 `$anchor` across 535,105 schemas, and exactly one non-root `$id`. So external documents
//! are out of scope and diagnosed on use; `$dynamicRef` resolves as a plain `$ref`, which the
//! parser already reports; and anchors are resolved from a document-wide table rather than one
//! scoped per base URI. Each of those is a construct with no corpus caller, and building the
//! general machinery for it would be exactly the speculative generality this project deletes —
//! but each is *held* losslessly and behaves predictably, which is what keeps the choice reversible.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::diag::{Action, BreakageClass, Ctx, Diagnostic, JsonPointer};
use crate::doc::{
    Callback, Components, Document, Example, Header, MaybeRef, MediaType, Operation, Parameter,
    ParsedDocument, PathItem, Reference, RequestBody, Response, SecurityScheme,
};
use crate::schema::{Schema, SchemaId, SchemaStore, cycles::Sccs};

/// A document whose references have been resolved.
///
/// The type the layers after this one accept. Nothing constructs it but [`resolve`], so "the type
/// model never sees an unresolved reference" is a property of the signature rather than a rule
/// someone has to remember: there is no way to hand it a [`ParsedDocument`].
#[derive(Debug)]
pub(crate) struct ResolvedDocument {
    parsed: ParsedDocument,
    /// Where each schema's reference points. A schema with a reference and no entry here is one
    /// whose reference resolved to nothing, which the shape layer reads as "accept anything".
    targets: BTreeMap<SchemaId, SchemaId>,
    /// Each document-level reference string, mapped to the component name it ends up naming after
    /// any chain of references is followed.
    component_targets: BTreeMap<(Section, String), String>,
    /// The schemas parsed out of positions the document walk did not read, and the names the
    /// positions gave them. Kept so the shape layer can name them the way it names any other
    /// entry in a section of `components`, rather than after the pointer that reached them.
    materialized: Vec<(SchemaId, String)>,
    /// Every `discriminator` mapping value in the document, exactly as written, mapped to the
    /// schema it names.
    ///
    /// Resolved here rather than by the shape layer for the reason every other reference is: one
    /// phase turns strings into addresses, and a mapping value is a reference wearing a different
    /// member name. Keyed by the written string, so the two spellings OpenAPI allows — a `$ref`
    /// and a bare component name — each find their own way to the same schema.
    discriminator_targets: BTreeMap<String, SchemaId>,
    #[cfg(any(feature = "harness", test))]
    counts: Counts,
}

/// What resolution found, for the corpus to report.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    /// Schema references in total.
    pub references: usize,
    /// Schema references that resolved as written.
    pub resolved: usize,
    /// Schema references that resolved only after a repair.
    pub repaired: usize,
    /// Schema references that resolved to nothing.
    pub dangling: usize,
    /// Schema references addressing another document.
    pub external: usize,
    /// `$dynamicRef`s, resolved as though they were `$ref`s.
    pub dynamic: usize,
    /// Document-level references, to components rather than to schemas.
    pub component_references: usize,
    /// Document-level references that resolved to nothing.
    pub dangling_components: usize,
    /// Groups of schemas that reference each other, directly or through a chain.
    pub recursive_groups: usize,
    /// The size of the largest such group.
    pub largest_recursive_group: u32,
}

/// How deep a chain of references is followed before it is called a loop.
///
/// A chain longer than this is either a document doing something pathological or a cycle; either
/// way the answer is the same, and it is not worth distinguishing.
const MAX_CHAIN: usize = 32;

impl ResolvedDocument {
    /// The types a JSON Schema bundle's caller exchanges, which are its wire in place of
    /// operations; empty for an OpenAPI document.
    pub(crate) fn bundle_roots(&self) -> &[crate::doc::Selected] {
        &self.parsed.roots
    }

    pub(crate) fn document(&self) -> &Document {
        &self.parsed.document
    }

    pub(crate) fn schemas(&self) -> &SchemaStore {
        &self.parsed.schemas
    }

    pub(crate) fn schema(&self, id: SchemaId) -> &Schema {
        self.parsed.schemas.get(id)
    }

    /// Where this schema's reference points, if it has one that resolved.
    pub(crate) fn follow(&self, id: SchemaId) -> Option<SchemaId> {
        self.targets.get(&id).copied()
    }

    /// The schemas read out of positions the document walk did not interpret, with the name each
    /// position gave.
    pub(crate) fn materialized(&self) -> &[(SchemaId, String)] {
        &self.materialized
    }

    /// The schema a `discriminator` mapping value names, if it names one.
    pub(crate) fn discriminator_target(&self, written: &str) -> Option<SchemaId> {
        self.discriminator_targets.get(written).copied()
    }

    #[cfg(any(feature = "harness", test))]
    pub(crate) fn counts(&self) -> Counts {
        self.counts
    }

    /// The component name a document-level reference ends up naming, in the section the
    /// reader belongs to.
    ///
    /// Keyed by section as well as by the written string: `#/components/parameters/Trace`
    /// used from a parameter position and from a response-header position are two different
    /// questions, and answering the second with the first's registration would silently read
    /// a same-named entry out of the wrong section.
    fn component_target(&self, node: &Reference, section: Section) -> Option<&String> {
        self.component_targets
            .get(&(section, node.target.as_deref()?.to_owned()))
    }
}

/// Read a component through a reference, or read it directly.
///
/// One of these per referable node type. They are separate functions rather than one generic one
/// because each has to name its own section of `components`, and a generic version would have to
/// be handed the section by the caller — which is the mistake: the caller knowing which section a
/// `MaybeRef<Response>` lives in is how a reference to the wrong section becomes invisible.
macro_rules! component_reader {
    ($name:ident, $ty:ty, $section:ident, $variant:ident) => {
        impl ResolvedDocument {
            pub(crate) fn $name<'a>(&'a self, node: &'a MaybeRef<$ty>) -> Option<&'a $ty> {
                match node {
                    MaybeRef::Item(item) => Some(item),
                    MaybeRef::Reference(reference) => {
                        let name = self.component_target(reference, Section::$variant)?;
                        match self
                            .parsed
                            .document
                            .components
                            .as_ref()?
                            .$section
                            .as_ref()?
                            .get(name)?
                        {
                            MaybeRef::Item(item) => Some(item),
                            // The stored target is the end of the chain, so this cannot be
                            // another reference unless the chain looped — in which case there is
                            // no item to read and the diagnostic for it was already recorded.
                            MaybeRef::Reference(_) => None,
                        }
                    }
                }
            }
        }
    };
}

component_reader!(response, Response, responses, Responses);
component_reader!(parameter, Parameter, parameters, Parameters);
component_reader!(header, Header, headers, Headers);
component_reader!(request_body, RequestBody, request_bodies, RequestBodies);
component_reader!(path_item, PathItem, path_items, PathItems);
component_reader!(
    security_scheme,
    SecurityScheme,
    security_schemes,
    SecuritySchemes
);

/// Resolve every reference in the document.
pub(crate) fn resolve(mut parsed: ParsedDocument, ctx: &mut Ctx) -> ResolvedDocument {
    let Materialized {
        schemas: materialized,
        aliases,
    } = materialize(&mut parsed, ctx);
    let mut index = Index::build(&parsed.schemas, &parsed.repeats);
    // A position normalization moved is the schema it moved, one identity under both pointers.
    for (written, rewritten) in aliases {
        if let Some(&id) = index.addresses.get(&rewritten) {
            index.addresses.insert(written, id);
        }
    }
    let mut counts = Counts::default();
    let mut targets = BTreeMap::new();
    let mut edges = Vec::new();

    for (id, schema) in parsed.schemas.iter() {
        let Schema::Object(object) = schema else {
            continue;
        };
        object.children(|child| edges.push((id.raw(), child.raw())));

        // `$dynamicRef` is resolved as though it were `$ref`: the parser has already reported
        // that dynamic scoping is not implemented, so resolving it plainly is the behaviour that
        // diagnostic promises.
        let (written, dynamic) = match (&object.reference, &object.dynamic_reference) {
            (Some(reference), _) => (reference, false),
            (None, Some(reference)) => (reference, true),
            (None, None) => continue,
        };
        if dynamic {
            counts.dynamic += 1;
        }
        counts.references += 1;

        let found = match index.scoped(written, id, &parsed.schemas) {
            Some(target) => Found::Exactly(target),
            None => index.resolve(written, &parsed.schemas),
        };
        match found {
            Found::Exactly(target) => {
                counts.resolved += 1;
                targets.insert(id, target);
                edges.push((id.raw(), target.raw()));
            }
            Found::After(target, repair) => {
                counts.repaired += 1;
                targets.insert(id, target);
                edges.push((id.raw(), target.raw()));
                ctx.report(Diagnostic::new(
                    BreakageClass::DanglingRef,
                    Action::Repair,
                    parsed.schemas.address(id).child("$ref"),
                    format!(
                        "`$ref` does not address anything in this document; {repair}, so it was \
                         read as the schema that match names"
                    ),
                ));
            }
            Found::Nothing(reason) => {
                if reason == Reason::External {
                    counts.external += 1;
                } else {
                    counts.dangling += 1;
                }
                ctx.report(Diagnostic::new(
                    BreakageClass::DanglingRef,
                    Action::Degrade,
                    parsed.schemas.address(id).child("$ref"),
                    format!("{}; the schema accepts anything instead", reason.detail()),
                ));
            }
        }
    }

    let discriminator_targets = discriminator_targets(&index, &parsed);

    let mut walk = Walk {
        components: parsed.document.components.as_ref(),
        targets: BTreeMap::new(),
        ctx,
        counts: &mut counts,
    };
    walk.document(&parsed.document);
    let component_targets = walk.targets;

    // Reported rather than consumed: how recursive a document is says something worth knowing about
    // it, but the cycles that *decide* anything are the ones in the generated type graph, and merging
    // and deduplication both reshape that. The contract layer runs the same routine over the graph
    // rustc will actually compile.
    let cycles = Sccs::of(parsed.schemas.len(), &edges);
    counts.recursive_groups = cycles.recursive_groups();
    counts.largest_recursive_group = cycles.largest_group();

    #[cfg(not(any(feature = "harness", test)))]
    let _ = counts;
    ResolvedDocument {
        parsed,
        targets,
        component_targets,
        materialized,
        discriminator_targets,
        #[cfg(any(feature = "harness", test))]
        counts,
    }
}

/// Resolve every `discriminator` mapping value the document writes.
///
/// A mapping value that names nothing is left out rather than reported here: what a broken mapping
/// costs depends on whether the union it belongs to is carried by its tag at all, which only the
/// shape layer knows.
fn discriminator_targets(index: &Index, parsed: &ParsedDocument) -> BTreeMap<String, SchemaId> {
    // A bare name is a component's, wherever the component's schema sits: a bundle's components
    // name schemas at their own pointers.
    let components = parsed
        .document
        .components
        .as_ref()
        .and_then(|components| components.schemas.as_ref());
    let mut targets = BTreeMap::new();
    for (_, schema) in parsed.schemas.iter() {
        let Schema::Object(object) = schema else {
            continue;
        };
        let Some(discriminator) = &object.discriminator else {
            continue;
        };
        for written in discriminator.mapping.iter().flatten().map(|(_, to)| to) {
            if targets.contains_key(written) {
                continue;
            }
            // The two spellings OpenAPI allows: a `$ref`, and the bare name of a schema component.
            let id = match written.strip_prefix('#') {
                Some(pointer) => index.addresses.get(pointer).copied(),
                None => components.and_then(|schemas| schemas.get(written)).copied(),
            };
            if let Some(id) = id {
                targets.insert(written.clone(), id);
            }
        }
    }
    targets
}

/// How many rounds of materialization to run.
///
/// A materialized schema can reference another position nothing parsed, so one pass is not enough;
/// each round can only reach positions the round before it made reachable, so a document with no
/// such references stops after one. The bound is a backstop against a document whose uninterpreted
/// positions chain further than any real one does.
const MAX_MATERIALIZE_ROUNDS: usize = 8;

/// Parse the schemas that `$ref`s prove are schemas, at positions the document walk did not read.
///
/// A JSON Pointer fragment addresses a *position*, and JSON Schema reads whatever is there as a
/// schema. The document walk reads the positions OpenAPI defines and hands everything else to the
/// nearest `extensions` map, so a reference into one of those resolved to nothing and its whole
/// type was lost — `fincrm` keeps eight enums under `#/components/attributes/` and reaches them 13
/// times, which is 13 properties typed as arbitrary JSON for a section name.
///
/// The reference is the evidence: the model holds the node either way, and something reading it as
/// a schema is what says it is one. Nothing is materialized speculatively, so a document whose
/// uninterpreted members are genuinely not schemas is untouched.
fn materialize(parsed: &mut ParsedDocument, ctx: &mut Ctx) -> Materialized {
    let mut materialized = Vec::new();
    let mut aliases: Vec<(String, String)> = Vec::new();
    for _ in 0..MAX_MATERIALIZE_ROUNDS {
        let known: BTreeSet<String> = parsed
            .schemas
            .iter()
            .map(|(id, _)| parsed.schemas.address(id).to_string())
            .collect();
        // Keyed by address so a position referenced twice is parsed once, and so the order the
        // positions are parsed in does not depend on the order the references were found in.
        let mut wanted: BTreeMap<String, Vec<JsonPointer>> = BTreeMap::new();
        for (id, schema) in parsed.schemas.iter() {
            let Schema::Object(object) = schema else {
                continue;
            };
            let Some(written) = object
                .reference
                .as_ref()
                .or(object.dynamic_reference.as_ref())
            else {
                continue;
            };
            // Only a fragment-only reference: a base names another document, and this document's
            // uninterpreted members are not it.
            let (base, Some(fragment)) = split(written) else {
                continue;
            };
            if !base.is_empty() || !fragment.starts_with('/') {
                continue;
            }
            let Some(pointer) = JsonPointer::parse(fragment) else {
                continue;
            };
            if known.contains(&pointer.to_string()) {
                continue;
            }
            if let Some(rewritten) = crate::normalize::moved_address(&pointer, &parsed.moves)
                && known.contains(&rewritten)
            {
                aliases.push((pointer.to_string(), rewritten));
                continue;
            }
            if !holds_schema(&parsed.document, pointer.tokens()) {
                continue;
            }
            wanted
                .entry(pointer.to_string())
                .or_default()
                .push(parsed.schemas.address(id).child("$ref"));
        }
        if wanted.is_empty() {
            return Materialized {
                schemas: materialized,
                aliases,
            };
        }
        // What this round has registered so far, so a target an earlier one in the round already
        // read, where it sits or where a rewrite moved it, is not read twice.
        let mut registered = known.clone();
        for address in wanted.keys() {
            let Some(pointer) = JsonPointer::parse(address) else {
                continue;
            };
            if registered.contains(address) {
                continue;
            }
            if let Some(rewritten) = crate::normalize::moved_address(&pointer, &parsed.moves)
                && registered.contains(&rewritten)
            {
                aliases.push((address.clone(), rewritten));
                continue;
            }
            let before = parsed.schemas.len();
            let parsed_id = read_target(parsed, &pointer, ctx);
            registered.extend(
                parsed
                    .schemas
                    .iter()
                    .skip(before)
                    .map(|(id, _)| parsed.schemas.address(id).to_string()),
            );
            // The position's own last segment, which is the name the document gave it — the same
            // rule `components.schemas` follows, applied to a section OpenAPI does not define.
            if let (Some(id), Some(name)) = (parsed_id, pointer.tokens().last()) {
                materialized.push((id, name.clone()));
            }
        }
        report_materialized(parsed.bundle_dialect.is_some(), wanted, ctx);
    }
    Materialized {
        schemas: materialized,
        aliases,
    }
}

/// Report each reference that a position nothing parsed was read for, as the repair it is.
fn report_materialized(bundle: bool, wanted: BTreeMap<String, Vec<JsonPointer>>, ctx: &mut Ctx) {
    let detail = if bundle {
        "`$ref` addresses a position no namespace of the bundle holds, so nothing parsed it; the \
         bundle holds a schema there, and a reference to it is what says it is one, so it was read \
         as a schema"
    } else {
        "`$ref` addresses a position no part of an OpenAPI document is defined at, so nothing \
         parsed it; the document holds a schema there, and a reference to it is what says it is \
         one, so it was read as a schema"
    };
    for site in wanted.into_values().flatten() {
        ctx.report(Diagnostic::new(
            BreakageClass::DanglingRef,
            Action::Repair,
            site,
            detail,
        ));
    }
}

/// Read the schema the document holds at `pointer`, rewritten by the dialect it is written in.
///
/// The rewrite is the one the positional walk could not reach, now that a reference has said the
/// node is a schema, and the moves it makes are kept with the others.
fn read_target(
    parsed: &mut ParsedDocument,
    pointer: &JsonPointer,
    ctx: &mut Ctx,
) -> Option<SchemaId> {
    let mut value = uninterpreted(&parsed.document, pointer.tokens()).cloned()?;
    let moves = match parsed.bundle_dialect {
        Some(legacy) => {
            let legacy = crate::bundle::legacy_at(&parsed.document, pointer.tokens(), legacy);
            crate::normalize::bundle_schema_at(&mut value, legacy, pointer.clone(), ctx)
        }
        None => crate::normalize::schema_at(&mut value, parsed.dialect_30, pointer.clone(), ctx),
    };
    parsed.moves.extend(moves);
    at_pointer(ctx, pointer.tokens(), |ctx| {
        crate::schema::parse::schema(value, &mut parsed.schemas, ctx).ok()
    })
}

/// What [`materialize`] read, and the pointers it found already read under another.
struct Materialized {
    /// Each schema parsed, with the name its position gives it.
    schemas: Vec<(SchemaId, String)>,
    /// Pointers into a position normalization rewrote, each with the pointer it rewrote it to.
    aliases: Vec<(String, String)>,
}

/// Whether the document holds something a schema could be read out of at `tokens`.
fn holds_schema(document: &Document, tokens: &[String]) -> bool {
    matches!(
        uninterpreted(document, tokens),
        Some(Value::Object(_) | Value::Bool(_))
    )
}

/// The node at `tokens`, when it lies inside a member the document walk did not interpret.
///
/// Two roots, because there are two `extensions` maps a pointer's first segments can land in: the
/// document's own, and `components`'.
fn uninterpreted<'a>(document: &'a Document, tokens: &[String]) -> Option<&'a Value> {
    let (mut node, rest) = match tokens {
        [] => return None,
        [first, second, rest @ ..] if first == "components" => {
            (document.components.as_ref()?.extensions.get(second)?, rest)
        }
        [first, rest @ ..] => (document.extensions.get(first)?, rest),
    };
    for token in rest {
        node = match node {
            Value::Object(map) => map.get(token)?,
            Value::Array(items) => items.get(token.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    Some(node)
}

/// Run `f` with the diagnostic context positioned at `tokens`, which is the address the schema
/// store records for whatever the callee parses.
fn at_pointer<T>(ctx: &mut Ctx, tokens: &[String], f: impl FnOnce(&mut Ctx) -> T) -> T {
    match tokens.split_first() {
        None => f(ctx),
        Some((head, rest)) => ctx.scoped(head, |ctx| at_pointer(ctx, rest, f)),
    }
}

/// What resolving one reference found.
enum Found {
    /// The reference addressed a schema, as written.
    Exactly(SchemaId),
    /// It addressed one only after a repair, described by the second field.
    After(SchemaId, &'static str),
    Nothing(Reason),
}

/// Why a reference resolved to nothing.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reason {
    /// It addresses a different document.
    External,
    /// It addresses a position in this document that holds no schema.
    Missing,
    /// It names an anchor that is declared more than once.
    Ambiguous,
    /// It is not a reference progeny can read at all.
    Unreadable,
}

impl Reason {
    fn detail(self) -> &'static str {
        match self {
            Self::External => {
                "`$ref` addresses another document, and progeny resolves references within one \
                 document only"
            }
            Self::Missing => "`$ref` addresses a position this document has no schema at",
            Self::Ambiguous => {
                "`$ref` names an anchor this document declares more than once, so it addresses no \
                 single schema"
            }
            Self::Unreadable => {
                "`$ref` is neither a JSON Pointer nor an anchor name, so there is nothing to \
                 resolve"
            }
        }
    }
}

/// Everything a reference can be resolved against, built once per document.
struct Index {
    /// Every schema by the position it was written at.
    addresses: BTreeMap<String, SchemaId>,
    /// Every `$id`, and whether it is unique.
    ids: BTreeMap<String, Option<SchemaId>>,
    /// Every `$anchor`, and whether it is unique.
    anchors: BTreeMap<String, Option<SchemaId>>,
}

impl Index {
    /// Index every schema in `store`, a schema `repeats` maps under the schema it repeats.
    fn build(store: &SchemaStore, repeats: &BTreeMap<SchemaId, SchemaId>) -> Self {
        let mut addresses = BTreeMap::new();
        let mut ids = BTreeMap::new();
        let mut anchors = BTreeMap::new();
        for (written, schema) in store.iter() {
            let id = repeats.get(&written).copied().unwrap_or(written);
            addresses.insert(store.address(written).to_string(), id);
            let Schema::Object(object) = schema else {
                continue;
            };
            if let Some(name) = &object.id {
                declare(&mut ids, name, id);
            }
            // A `$dynamicAnchor` is read as a plain `$anchor`, which is what the parser's
            // dynamic-scoping diagnostic says happens.
            for name in [&object.anchor, &object.dynamic_anchor]
                .into_iter()
                .flatten()
            {
                declare(&mut anchors, name, id);
            }
        }
        Self {
            addresses,
            ids,
            anchors,
        }
    }

    /// Resolve one reference string, repairing the two misspellings real documents make.
    fn resolve(&self, written: &str, store: &SchemaStore) -> Found {
        let reason = match self.direct(written, store) {
            Ok(id) => return Found::Exactly(id),
            Err(reason) => reason,
        };

        // A bare component name, with the `#/components/schemas/` prefix left off. Observed in
        // the wild often enough to be worth repairing rather than degrading.
        let bare = !written.contains('#') && !written.contains('/') && !written.is_empty();
        if bare {
            let guess = JsonPointer::root()
                .child("components")
                .child("schemas")
                .child(written);
            if let Some(&id) = self.addresses.get(&guess.to_string()) {
                return Found::After(id, "it names a schema component with the prefix left off");
            }
        }

        // A case variant of a real address: `#/components/schemas/pet` for `Pet`. Only for a
        // reference that means to address *this* document: another file's `Pet` and this one's
        // are different schemas, and "repairing" between them would resolve to the wrong schema, wearing
        // a diagnostic.
        if reason != Reason::External
            && let Some(fragment) = fragment_of(written)
            && let Some(pointer) = JsonPointer::parse(fragment)
            && let Folded::One(id) = self.folded_get(&pointer.to_string().to_lowercase())
        {
            return Found::After(id, "it differs from a real address only in letter case");
        }

        // A bare name that no repair rescued addresses nothing here, which is a more useful thing
        // to be told than that a file called `Pet` was not read.
        Found::Nothing(match (bare, reason) {
            (true, Reason::External) => Reason::Missing,
            (_, reason) => reason,
        })
    }

    fn direct(&self, written: &str, store: &SchemaStore) -> Result<SchemaId, Reason> {
        let (base, fragment) = split(written);
        let within = if base.is_empty() {
            None
        } else {
            // A base that names a `$id` in this document is not external, however absolute it
            // looks; anything else is another file, which is out of scope.
            match self.ids.get(base) {
                Some(Some(id)) => Some(*id),
                Some(None) => return Err(Reason::Ambiguous),
                None => return Err(Reason::External),
            }
        };

        let Some(fragment) = fragment else {
            // `{uri}` with no fragment addresses the schema that declared that `$id`.
            return within.ok_or(Reason::Unreadable);
        };
        if fragment.is_empty() || fragment.starts_with('/') {
            let Some(pointer) = JsonPointer::parse(fragment) else {
                return Err(Reason::Unreadable);
            };
            // A pointer is read from the document root even inside a nested `$id` scope, unless
            // the reference named that scope itself. Strict JSON Schema would resolve it against
            // the innermost base URI; every OpenAPI document and every tool that reads one means
            // the root, and the corpus has exactly one non-root `$id` to disagree about.
            // Where the scope does hold what the pointer names, [`Self::scoped`] reads it there.
            let address = match within {
                Some(id) => join(store.address(id), &pointer),
                None => pointer,
            };
            return self
                .addresses
                .get(&address.to_string())
                .copied()
                .ok_or(Reason::Missing);
        }
        match self.anchors.get(fragment) {
            Some(Some(id)) => Ok(*id),
            Some(None) => Err(Reason::Ambiguous),
            None => Err(Reason::Missing),
        }
    }

    /// The schema a pointer names when it is read against the innermost `$id` around the schema
    /// that writes it, where that scope is not the document root and the pointer names a schema in
    /// it.
    ///
    /// JSON Schema reads a pointer against that scope, and so does progeny where the scope holds
    /// what the pointer names: a nested `$id` bundling its own `$defs` means its own.
    /// Where the scope holds nothing there, the pointer is read from the root, as [`Self::direct`]
    /// does, because that is what a reference to `#/components/…` inside an `$id` means.
    fn scoped(&self, written: &str, at: SchemaId, store: &SchemaStore) -> Option<SchemaId> {
        let ("", Some(fragment)) = split(written) else {
            return None;
        };
        let pointer = JsonPointer::parse(fragment).filter(|pointer| !pointer.is_root())?;
        let mut scope = store.address(at).clone();
        while !scope.is_root() {
            let declares = self.addresses.get(&scope.to_string()).is_some_and(
                |&id| matches!(store.get(id), Schema::Object(object) if object.id.is_some()),
            );
            if declares {
                return self
                    .addresses
                    .get(&join(&scope, &pointer).to_string())
                    .copied();
            }
            scope.pop();
        }
        None
    }

    /// Look an address up with letter case ignored.
    ///
    /// A document with a broken reference pays for one pass over its own addresses; a document with
    /// none — 78 of 78 in the corpus — never reaches this at all, which is why there is no index to
    /// build up front.
    fn folded_get(&self, folded: &str) -> Folded {
        let mut found = Folded::Nothing;
        for (address, &id) in &self.addresses {
            if address.to_lowercase() == folded {
                found = match found {
                    Folded::Nothing => Folded::One(id),
                    Folded::One(_) | Folded::Ambiguous => Folded::Ambiguous,
                };
            }
        }
        found
    }
}

/// What a case-folded address lookup found.
///
/// A name that two addresses fold to addresses neither of them, so the third arm is not the same as
/// "not found": repairing to one of two candidates would be a guess wearing a diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Folded {
    One(SchemaId),
    Ambiguous,
    Nothing,
}

/// Record a name that addresses a schema, or mark it ambiguous if it is declared twice.
///
/// A name declared twice addresses no single schema, so a reference to it degrades rather than
/// silently picking one of them — which would be the forbidden failure mode over a construct no
/// corpus document uses at all.
/// Record that `id` declares `name`, which stays unique while every declaration is that schema.
fn declare(table: &mut BTreeMap<String, Option<SchemaId>>, name: &str, id: SchemaId) {
    table
        .entry(name.to_owned())
        .and_modify(|slot| {
            if *slot != Some(id) {
                *slot = None;
            }
        })
        .or_insert(Some(id));
}

/// Split a reference into its base URI and its fragment.
fn split(written: &str) -> (&str, Option<&str>) {
    match written.split_once('#') {
        Some((base, fragment)) => (base, Some(fragment)),
        None => (written, None),
    }
}

fn fragment_of(written: &str) -> Option<&str> {
    split(written).1
}

/// Append one pointer to another, which is how a fragment is read inside a nested `$id`.
fn join(base: &JsonPointer, relative: &JsonPointer) -> JsonPointer {
    let mut joined = base.clone();
    for token in relative.tokens() {
        joined = joined.child(token.clone());
    }
    joined
}

/// The document walk that finds every reference to a component.
struct Walk<'a> {
    components: Option<&'a Components>,
    targets: BTreeMap<(Section, String), String>,
    ctx: &'a mut Ctx,
    counts: &'a mut Counts,
}

/// The sections of `components` a document-level reference can address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Section {
    Responses,
    Parameters,
    Headers,
    RequestBodies,
    Examples,
    Links,
    Callbacks,
    PathItems,
    SecuritySchemes,
}

impl Section {
    fn name(self) -> &'static str {
        match self {
            Self::Responses => "responses",
            Self::Parameters => "parameters",
            Self::Headers => "headers",
            Self::RequestBodies => "requestBodies",
            Self::Examples => "examples",
            Self::Links => "links",
            Self::Callbacks => "callbacks",
            Self::PathItems => "pathItems",
            Self::SecuritySchemes => "securitySchemes",
        }
    }
}

/// One step along a chain of component references.
enum Step<'a> {
    /// The section holds the named component, and it is a component rather than a reference.
    Item,
    /// It holds another reference, to this target.
    Indirect(&'a str),
    /// It holds nothing under that name.
    Absent,
}

impl Walk<'_> {
    /// Resolve one reference to a component, recording where the chain ends.
    fn reference(&mut self, node: &Reference, section: Section, at: &JsonPointer) {
        *self.counts = Counts {
            component_references: self.counts.component_references + 1,
            ..*self.counts
        };
        let Some(written) = node.target.as_deref() else {
            return;
        };
        if self.targets.contains_key(&(section, written.to_owned())) {
            return;
        }
        if let Some(name) = self.chase(written, section) {
            self.targets.insert((section, written.to_owned()), name);
        } else {
            {
                self.counts.dangling_components += 1;
                self.ctx.report(Diagnostic::new(
                    BreakageClass::DanglingRef,
                    Action::Degrade,
                    at.child("$ref"),
                    format!(
                        "`$ref` does not address a component under `#/components/{}`, so nothing \
                         reads the node it stands for",
                        section.name()
                    ),
                ));
            }
        }
    }

    /// Follow a chain of component references to the name at its end.
    fn chase(&self, written: &str, section: Section) -> Option<String> {
        let mut at = written.to_owned();
        for _ in 0..MAX_CHAIN {
            let name = component_name(&at, section)?;
            match self.step(section, name) {
                Step::Item => return Some(name.to_owned()),
                Step::Indirect(next) => at = next.to_owned(),
                Step::Absent => return None,
            }
        }
        None
    }

    fn step(&self, section: Section, name: &str) -> Step<'_> {
        let Some(components) = self.components else {
            return Step::Absent;
        };
        match section {
            Section::Responses => step(components.responses.as_ref(), name),
            Section::Parameters => step(components.parameters.as_ref(), name),
            Section::Headers => step(components.headers.as_ref(), name),
            Section::RequestBodies => step(components.request_bodies.as_ref(), name),
            Section::Examples => step(components.examples.as_ref(), name),
            Section::Links => step(components.links.as_ref(), name),
            Section::Callbacks => step(components.callbacks.as_ref(), name),
            Section::PathItems => step(components.path_items.as_ref(), name),
            Section::SecuritySchemes => step(components.security_schemes.as_ref(), name),
        }
    }

    fn maybe_ref<T>(
        &mut self,
        node: &MaybeRef<T>,
        section: Section,
        at: &JsonPointer,
        item: impl FnOnce(&mut Self, &T, &JsonPointer),
    ) {
        match node {
            MaybeRef::Reference(reference) => self.reference(reference, section, at),
            MaybeRef::Item(inner) => item(self, inner, at),
        }
    }

    fn document(&mut self, document: &Document) {
        let root = JsonPointer::root();
        for (section, items) in [
            ("paths", document.paths.as_ref().map(|paths| &paths.items)),
            ("webhooks", document.webhooks.as_ref()),
        ] {
            let at = root.child(section);
            for (key, item) in items.into_iter().flatten() {
                let at = at.child(key.clone());
                self.maybe_ref(item, Section::PathItems, &at, Self::path_item);
            }
        }
        if let Some(components) = document.components.as_ref() {
            self.components(components);
        }
    }

    fn components(&mut self, components: &Components) {
        let at = JsonPointer::root().child("components");
        for (name, item) in components.responses.iter().flatten() {
            let at = at.child("responses").child(name.clone());
            self.maybe_ref(item, Section::Responses, &at, Self::response);
        }
        for (name, item) in components.parameters.iter().flatten() {
            let at = at.child("parameters").child(name.clone());
            self.maybe_ref(item, Section::Parameters, &at, Self::parameter);
        }
        for (name, item) in components.headers.iter().flatten() {
            let at = at.child("headers").child(name.clone());
            self.maybe_ref(item, Section::Headers, &at, Self::header);
        }
        for (name, item) in components.request_bodies.iter().flatten() {
            let at = at.child("requestBodies").child(name.clone());
            self.maybe_ref(item, Section::RequestBodies, &at, Self::request_body);
        }
        for (name, item) in components.callbacks.iter().flatten() {
            let at = at.child("callbacks").child(name.clone());
            self.maybe_ref(item, Section::Callbacks, &at, Self::callback);
        }
        for (name, item) in components.path_items.iter().flatten() {
            let at = at.child("pathItems").child(name.clone());
            self.maybe_ref(item, Section::PathItems, &at, Self::path_item);
        }
        for (name, item) in components.examples.iter().flatten() {
            let at = at.child("examples").child(name.clone());
            self.maybe_ref(item, Section::Examples, &at, |_, _, _| {});
        }
        for (name, item) in components.links.iter().flatten() {
            let at = at.child("links").child(name.clone());
            self.maybe_ref(item, Section::Links, &at, |_, _, _| {});
        }
        for (name, item) in components.security_schemes.iter().flatten() {
            let at = at.child("securitySchemes").child(name.clone());
            self.maybe_ref(item, Section::SecuritySchemes, &at, |_, _, _| {});
        }
    }

    fn path_item(&mut self, item: &PathItem, at: &JsonPointer) {
        self.parameters(item.parameters.as_deref(), at);
        for (method, operation) in item.operations() {
            self.operation(operation, &at.child(method.slug()));
        }
    }

    fn operation(&mut self, operation: &Operation, at: &JsonPointer) {
        self.parameters(operation.parameters.as_deref(), at);
        if let Some(body) = &operation.request_body {
            let at = at.child("requestBody");
            self.maybe_ref(body, Section::RequestBodies, &at, Self::request_body);
        }
        if let Some(responses) = &operation.responses {
            let at = at.child("responses");
            for (status, response) in responses
                .statuses
                .iter()
                .map(|(status, response)| (status.as_str(), response))
                .chain(responses.default.as_ref().map(|it| ("default", it)))
            {
                let at = at.child(status);
                self.maybe_ref(response, Section::Responses, &at, Self::response);
            }
        }
        for (name, callback) in operation.callbacks.iter().flatten() {
            let at = at.child("callbacks").child(name.clone());
            self.maybe_ref(callback, Section::Callbacks, &at, Self::callback);
        }
    }

    fn parameters(&mut self, parameters: Option<&[MaybeRef<Parameter>]>, at: &JsonPointer) {
        let at = at.child("parameters");
        for (index, parameter) in parameters.into_iter().flatten().enumerate() {
            let at = at.child(index.to_string());
            self.maybe_ref(parameter, Section::Parameters, &at, Self::parameter);
        }
        self.repeated_parameters(parameters.unwrap_or_default(), &at);
    }

    /// Each parameter a list declares again by the same name and location, which OpenAPI says a
    /// list must not do.
    ///
    /// Reported here, where each list is walked once at the position it is written, rather than
    /// where an operation merges its path item's parameters with its own, which sees a shared list
    /// once per operation and a referenced path item's list at the referencing position.
    /// The last declaration is the one the list contributes, so each earlier one is reported.
    fn repeated_parameters(&mut self, parameters: &[MaybeRef<Parameter>], at: &JsonPointer) {
        let identities: Vec<Option<(String, String)>> = parameters
            .iter()
            .map(|parameter| {
                self.identity(parameter)
                    .map(|(name, location)| (name.to_owned(), location.to_owned()))
            })
            .collect();
        let mut last: BTreeMap<&(String, String), usize> = BTreeMap::new();
        for (index, identity) in identities.iter().enumerate() {
            if let Some(identity) = identity {
                last.insert(identity, index);
            }
        }
        for (index, identity) in identities.iter().enumerate() {
            let Some(identity) = identity else {
                continue;
            };
            let Some(&kept) = last.get(identity).filter(|&&kept| kept != index) else {
                continue;
            };
            let (name, location) = identity;
            self.ctx.report(Diagnostic::new(
                BreakageClass::RepeatedParameter,
                Action::Degrade,
                at.child(index.to_string()),
                format!(
                    "the `{name}` {location} parameter is declared again in this list, at `{}`, \
                     which OpenAPI forbids; that last declaration is the one this list gives, and \
                     this one is discarded",
                    at.child(kept.to_string())
                ),
            ));
        }
    }

    /// A parameter's name and location, through the component the walk resolved its reference to;
    /// `None` for one that has no name, or whose reference addresses no parameter, which is
    /// reported where it is read.
    fn identity<'p>(&'p self, parameter: &'p MaybeRef<Parameter>) -> Option<(&'p str, &'p str)> {
        let parameter = match parameter {
            MaybeRef::Item(parameter) => parameter,
            MaybeRef::Reference(reference) => {
                let written = reference.target.clone()?;
                let name = self.targets.get(&(Section::Parameters, written))?;
                match self.components?.parameters.as_ref()?.get(name)? {
                    MaybeRef::Item(parameter) => parameter,
                    MaybeRef::Reference(_) => return None,
                }
            }
        };
        let name = parameter.name.as_deref().filter(|name| !name.is_empty())?;
        Some((name, parameter.location.as_deref()?))
    }

    fn parameter(&mut self, parameter: &Parameter, at: &JsonPointer) {
        self.examples(parameter.examples.as_ref(), at);
        self.content(parameter.content.as_ref(), at);
    }

    fn header(&mut self, header: &Header, at: &JsonPointer) {
        self.examples(header.examples.as_ref(), at);
        self.content(header.content.as_ref(), at);
    }

    fn request_body(&mut self, body: &RequestBody, at: &JsonPointer) {
        self.content(body.content.as_ref(), at);
    }

    fn response(&mut self, response: &Response, at: &JsonPointer) {
        self.headers(response.headers.as_ref(), at);
        self.content(response.content.as_ref(), at);
        for (name, link) in response.links.iter().flatten() {
            let at = at.child("links").child(name.clone());
            self.maybe_ref(link, Section::Links, &at, |_, _, _| {});
        }
    }

    fn callback(&mut self, callback: &Callback, at: &JsonPointer) {
        for (expression, item) in &callback.expressions {
            let at = at.child(expression.clone());
            self.maybe_ref(item, Section::PathItems, &at, Self::path_item);
        }
    }

    fn headers(&mut self, headers: Option<&BTreeMap<String, MaybeRef<Header>>>, at: &JsonPointer) {
        let at = at.child("headers");
        for (name, header) in headers.into_iter().flatten() {
            let at = at.child(name.clone());
            self.maybe_ref(header, Section::Headers, &at, Self::header);
        }
    }

    fn examples(
        &mut self,
        examples: Option<&BTreeMap<String, MaybeRef<Example>>>,
        at: &JsonPointer,
    ) {
        let at = at.child("examples");
        for (name, example) in examples.into_iter().flatten() {
            let at = at.child(name.clone());
            self.maybe_ref(example, Section::Examples, &at, |_, _, _| {});
        }
    }

    fn content(&mut self, content: Option<&BTreeMap<String, MediaType>>, at: &JsonPointer) {
        let at = at.child("content");
        for (media_type, entry) in content.into_iter().flatten() {
            let at = at.child(media_type.clone());
            self.examples(entry.examples.as_ref(), &at);
            for (name, encoding) in entry.encoding.iter().flatten() {
                let at = at.child("encoding").child(name.clone());
                self.headers(encoding.headers.as_ref(), &at);
            }
        }
    }
}

/// Whether a section holds this name, and whether what it holds is another reference.
fn step<'a, T>(section: Option<&'a BTreeMap<String, MaybeRef<T>>>, name: &str) -> Step<'a> {
    match section.and_then(|entries| entries.get(name)) {
        Some(MaybeRef::Item(_)) => Step::Item,
        Some(MaybeRef::Reference(reference)) => match reference.target.as_deref() {
            Some(target) => Step::Indirect(target),
            None => Step::Absent,
        },
        None => Step::Absent,
    }
}

/// The component name a document-level reference addresses, if it addresses one at all.
///
/// Document-level references are `#/components/{section}/{name}` and nothing else: unlike a
/// schema, a Response Object has no addressable interior, so a pointer into one is not a
/// reference progeny can honour.
fn component_name(written: &str, section: Section) -> Option<&str> {
    let fragment = written.strip_prefix("#")?;
    let mut tokens = fragment.strip_prefix('/')?.split('/');
    if tokens.next()? != "components" || tokens.next()? != section.name() {
        return None;
    }
    let name = tokens.next()?;
    // A deeper pointer addresses something inside a component, which has no meaning here.
    if tokens.next().is_some() {
        return None;
    }
    Some(name)
}

#[cfg(test)]
mod tests {
    use color_eyre::eyre::{self, OptionExt as _};
    use serde_json::{Value, json};

    use super::{ResolvedDocument, resolve};
    use crate::diag::{Action, BreakageClass, Ctx, Diagnostic};
    use crate::doc::parse as doc_parse;
    use crate::normalize;
    use crate::schema::{Schema, TypeName};

    fn resolve_document(document: Value) -> eyre::Result<(ResolvedDocument, Vec<Diagnostic>)> {
        let mut ctx = Ctx::new();
        let normalized = normalize::normalize(document, &mut ctx)?;
        let parsed = doc_parse::document(normalized, &mut ctx);
        let resolved = resolve(parsed, &mut ctx);
        Ok((resolved, ctx.into_diagnostics()))
    }

    /// A document whose `components.schemas` are exactly these.
    fn with_schemas(schemas: Value) -> Value {
        // Built member by member rather than with `json!`, which would only borrow `schemas`.
        let mut components = serde_json::Map::new();
        components.insert("schemas".to_owned(), schemas);
        let mut root = serde_json::Map::new();
        root.insert("openapi".to_owned(), Value::String("3.1.0".to_owned()));
        root.insert("paths".to_owned(), Value::Object(serde_json::Map::new()));
        root.insert("components".to_owned(), Value::Object(components));
        Value::Object(root)
    }

    fn schema_named<'a>(resolved: &'a ResolvedDocument, name: &str) -> eyre::Result<&'a Schema> {
        let id = resolved
            .document()
            .components
            .as_ref()
            .and_then(|components| components.schemas.as_ref())
            .and_then(|schemas| schemas.get(name))
            .copied()
            .ok_or_eyre("test fixture should contain the named schema")?;
        Ok(resolved.schema(id))
    }

    fn id_of(resolved: &ResolvedDocument, name: &str) -> eyre::Result<crate::schema::SchemaId> {
        resolved
            .document()
            .components
            .as_ref()
            .and_then(|components| components.schemas.as_ref())
            .and_then(|schemas| schemas.get(name))
            .copied()
            .ok_or_eyre("test fixture should contain the named schema")
    }

    #[test_util::test]
    fn a_pointer_into_a_section_openapi_does_not_define_reads_the_node_as_a_schema() {
        let (resolved, diagnostics) = resolve_document(json!({
            "openapi": "3.1.0",
            "paths": {},
            "components": {
                "attributes": {"tone": {"type": "string", "enum": ["warm", "cool"]}},
                "schemas": {
                    "Paint": {
                        "type": "object",
                        "properties": {"tone": {"$ref": "#/components/attributes/tone"}},
                    },
                },
            },
        }))?;
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].class(), BreakageClass::DanglingRef);
        assert_eq!(diagnostics[0].action(), Action::Repair);
        assert_eq!(resolved.counts().dangling, 0);
        assert_eq!(resolved.counts().resolved, 1);
        // The position keeps its own name, so the generated type is `Tone` rather than one named
        // after the pointer that reached it.
        assert_eq!(
            resolved
                .materialized()
                .iter()
                .map(|(_, name)| name.as_str())
                .collect::<Vec<_>>(),
            ["tone"]
        );

        let tone = match schema_named(&resolved, "Paint")? {
            Schema::Object(object) => object
                .properties
                .as_ref()
                .ok_or_eyre("test fixture should contain this value")?["tone"],
            Schema::Bool(_) => panic!("expected an object schema"),
        };
        let target = resolved
            .follow(tone)
            .ok_or_eyre("the reference should resolve to the materialized schema")?;
        match resolved.schema(target) {
            Schema::Object(object) => assert_eq!(
                object.enumeration.as_deref(),
                Some(&[json!("warm"), json!("cool")][..])
            ),
            Schema::Bool(_) => panic!("expected an object schema"),
        }
    }

    #[test_util::test]
    fn a_pointer_at_a_node_that_is_not_a_schema_stays_dangling() {
        let (resolved, diagnostics) = resolve_document(json!({
            "openapi": "3.1.0",
            "paths": {},
            "components": {
                "attributes": {"tone": "warm"},
                "schemas": {
                    "Paint": {
                        "type": "object",
                        "properties": {"tone": {"$ref": "#/components/attributes/tone"}},
                    },
                },
            },
        }))?;
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].class(), BreakageClass::DanglingRef);
        assert_eq!(diagnostics[0].action(), Action::Degrade);
        assert_eq!(resolved.counts().dangling, 1);
        assert_eq!(resolved.materialized(), []);
    }

    #[test_util::test]
    fn a_materialized_schema_is_normalized_for_the_dialect_the_document_declares() {
        let (resolved, _) = resolve_document(json!({
            "openapi": "3.0.3",
            "paths": {},
            "components": {
                "attributes": {"tone": {"type": "string", "nullable": true}},
                "schemas": {
                    "Paint": {
                        "type": "object",
                        "properties": {"tone": {"$ref": "#/components/attributes/tone"}},
                    },
                },
            },
        }))?;
        let (id, _) = resolved
            .materialized()
            .first()
            .ok_or_eyre("the reference should have materialized a schema")?;
        match resolved.schema(*id) {
            Schema::Object(object) => assert_eq!(
                object
                    .types
                    .as_ref()
                    .map(|types| types.iter().cloned().collect::<Vec<_>>()),
                Some(vec![TypeName::String, TypeName::Null])
            ),
            Schema::Bool(_) => panic!("expected an object schema"),
        }
    }

    #[test_util::test]
    fn a_pointer_into_this_document_resolves() {
        let (resolved, diagnostics) = resolve_document(with_schemas(json!({
            "Pet": {"type": "object", "properties": {"friend": {"$ref": "#/components/schemas/Pet"}}},
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let counts = resolved.counts();
        assert_eq!(counts.references, 1);
        assert_eq!(counts.resolved, 1);
        assert_eq!(counts.dangling, 0);

        let pet = id_of(&resolved, "Pet")?;
        let friend = match schema_named(&resolved, "Pet")? {
            Schema::Object(object) => object
                .properties
                .as_ref()
                .ok_or_eyre("test fixture should contain this value")?["friend"],
            Schema::Bool(_) => panic!("expected an object schema"),
        };
        assert_eq!(resolved.follow(friend), Some(pet));
    }

    #[test_util::test]
    fn a_cycle_through_a_reference_is_counted() {
        let (resolved, _) = resolve_document(with_schemas(json!({
            "A": {"properties": {"b": {"$ref": "#/components/schemas/B"}}},
            "B": {"properties": {"a": {"$ref": "#/components/schemas/A"}}},
            "C": {"type": "string"},
        })))?;
        assert_eq!(resolved.counts().recursive_groups, 1);
        assert_eq!(resolved.counts().largest_recursive_group, 4);
    }

    #[test_util::test]
    fn a_chain_of_references_resolves_link_by_link() {
        let (resolved, _) = resolve_document(with_schemas(json!({
            "A": {"$ref": "#/components/schemas/B"},
            "B": {"$ref": "#/components/schemas/C"},
            "C": {"type": "string"},
        })))?;
        let b = resolved
            .follow(id_of(&resolved, "A")?)
            .ok_or_eyre("test fixture should contain this value")?;
        assert_eq!(b, id_of(&resolved, "B")?);
        assert_eq!(resolved.follow(b), Some(id_of(&resolved, "C")?));
    }

    #[test_util::test]
    fn a_pointer_into_a_subschema_resolves() {
        let (resolved, diagnostics) = resolve_document(with_schemas(json!({
            "Pet": {"properties": {"tag": {"type": "string"}}},
            "Tag": {"$ref": "#/components/schemas/Pet/properties/tag"},
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let target = resolved
            .follow(id_of(&resolved, "Tag")?)
            .ok_or_eyre("test fixture should contain this value")?;
        assert!(matches!(
            resolved.schema(target),
            Schema::Object(object) if object.types.is_some()
        ));
    }

    #[test_util::test]
    fn the_two_observed_misspellings_are_repaired() {
        for (written,) in [("Pet",), ("#/components/schemas/pet",)] {
            let (resolved, diagnostics) = resolve_document(with_schemas(json!({
                "Pet": {"type": "object"},
                "Other": {"$ref": written},
            })))?;
            assert_eq!(resolved.counts().repaired, 1, "{written}");
            assert_eq!(
                resolved.follow(id_of(&resolved, "Other")?),
                Some(id_of(&resolved, "Pet")?),
                "{written}"
            );
            assert_eq!(diagnostics.len(), 1);
            assert_eq!(diagnostics[0].class(), BreakageClass::DanglingRef);
            assert_eq!(diagnostics[0].action(), Action::Repair);
        }
    }

    #[test_util::test]
    fn a_reference_to_nothing_degrades_and_says_so() {
        let (resolved, diagnostics) = resolve_document(with_schemas(json!({
            "A": {"$ref": "#/components/schemas/Nope"},
        })))?;
        assert_eq!(resolved.counts().dangling, 1);
        assert_eq!(resolved.follow(id_of(&resolved, "A")?), None);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].action(), Action::Degrade);
        assert!(diagnostics[0].detail().contains("accepts anything"));
    }

    #[test_util::test]
    fn a_reference_to_another_file_is_out_of_scope_and_counted_separately() {
        let (resolved, diagnostics) = resolve_document(with_schemas(json!({
            "A": {"$ref": "common.yaml#/components/schemas/Pet"},
        })))?;
        assert_eq!(resolved.counts().external, 1);
        assert_eq!(resolved.counts().dangling, 0);
        assert!(diagnostics[0].detail().contains("another document"));
    }

    #[test_util::test]
    fn a_nested_id_becomes_a_base_for_the_references_that_name_it() {
        let (resolved, diagnostics) = resolve_document(with_schemas(json!({
            "Pet": {
                "$id": "https://example.test/pet",
                "properties": {"tag": {"type": "string"}},
            },
            "Tag": {"$ref": "https://example.test/pet#/properties/tag"},
            "Whole": {"$ref": "https://example.test/pet"},
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(resolved.counts().resolved, 2);
        assert_eq!(
            resolved.follow(id_of(&resolved, "Whole")?),
            Some(id_of(&resolved, "Pet")?)
        );
        let tag = resolved
            .follow(id_of(&resolved, "Tag")?)
            .ok_or_eyre("test fixture should contain this value")?;
        assert_eq!(
            resolved.schemas().address(tag).to_string(),
            "/components/schemas/Pet/properties/tag"
        );
    }

    /// A pointer written inside a nested `$id` names what that scope holds there, as JSON Schema
    /// reads it, and what the document root holds where the scope holds nothing.
    #[test_util::test]
    fn a_pointer_inside_a_nested_id_reads_the_scope_where_it_names_something() {
        let (resolved, diagnostics) = resolve_document(with_schemas(json!({
            "T": {"type": "string", "enum": ["a", "b"]},
            "Tag": {
                "$id": "https://example.test/tag",
                "$defs": {"T": {"const": "a"}},
                "properties": {
                    "own": {"$ref": "#/$defs/T"},
                    "root": {"$ref": "#/components/schemas/T"},
                },
            },
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let address = |member: &str| -> eyre::Result<String> {
            let at = resolved
                .schemas()
                .iter()
                .find(|(id, _)| {
                    resolved.schemas().address(*id).to_string()
                        == format!("/components/schemas/Tag/properties/{member}")
                })
                .map(|(id, _)| id)
                .ok_or_eyre("the member is in the fixture")?;
            let target = resolved.follow(at).ok_or_eyre("the member resolves")?;
            Ok(resolved.schemas().address(target).to_string())
        };
        assert_eq!(address("own")?, "/components/schemas/Tag/$defs/T");
        assert_eq!(address("root")?, "/components/schemas/T");
    }

    #[test_util::test]
    fn an_anchor_resolves_and_a_duplicate_one_does_not() {
        let (resolved, diagnostics) = resolve_document(with_schemas(json!({
            "Pet": {"$anchor": "pet", "type": "object"},
            "A": {"$ref": "#pet"},
        })))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(
            resolved.follow(id_of(&resolved, "A")?),
            Some(id_of(&resolved, "Pet")?)
        );

        let (resolved, diagnostics) = resolve_document(with_schemas(json!({
            "Pet": {"$anchor": "twice", "type": "object"},
            "Dog": {"$anchor": "twice", "type": "object"},
            "A": {"$ref": "#twice"},
        })))?;
        assert_eq!(resolved.counts().dangling, 1);
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.detail().contains("more than once"))
        );
    }

    #[test_util::test]
    fn a_dynamic_reference_resolves_as_a_plain_one() {
        let (resolved, _) = resolve_document(with_schemas(json!({
            "Pet": {"$dynamicAnchor": "node", "type": "object"},
            "A": {"$dynamicRef": "#node"},
        })))?;
        assert_eq!(resolved.counts().dynamic, 1);
        assert_eq!(
            resolved.follow(id_of(&resolved, "A")?),
            Some(id_of(&resolved, "Pet")?)
        );
    }

    #[test_util::test]
    fn a_component_reference_resolves_through_a_chain() {
        let (resolved, diagnostics) = resolve_document(json!({
            "openapi": "3.1.0",
            "paths": {
                "/a": {"get": {"responses": {"200": {"$ref": "#/components/responses/Alias"}}}},
            },
            "components": {
                "responses": {
                    "Alias": {"$ref": "#/components/responses/Real"},
                    "Real": {"description": "the real one"},
                },
            },
        }))?;
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(resolved.counts().component_references, 2);
        let responses = resolved
            .document()
            .paths
            .as_ref()
            .ok_or_eyre("test fixture should contain this value")?
            .items
            .get("/a")
            .ok_or_eyre("test fixture should contain this value")?;
        let crate::doc::MaybeRef::Item(path) = responses else {
            panic!("expected a path item")
        };
        let arm = path
            .get
            .as_ref()
            .ok_or_eyre("test fixture should contain this value")?
            .responses
            .as_ref()
            .ok_or_eyre("test fixture should contain this value")?
            .statuses
            .get("200")
            .ok_or_eyre("test fixture should contain this value")?;
        assert_eq!(
            resolved
                .response(arm)
                .and_then(|it| it.description.as_deref()),
            Some("the real one")
        );
    }

    #[test_util::test]
    fn a_component_reference_to_nothing_is_reported() {
        let (resolved, diagnostics) = resolve_document(json!({
            "openapi": "3.1.0",
            "paths": {
                "/a": {"get": {"responses": {"200": {"$ref": "#/components/responses/Nope"}}}},
            },
        }))?;
        assert_eq!(resolved.counts().dangling_components, 1);
        assert_eq!(diagnostics.len(), 1);
        assert!(diagnostics[0].detail().contains("#/components/responses"));
    }

    #[test_util::test]
    fn one_reference_string_used_from_two_sections_is_two_questions() {
        // The same `$ref` string, read as a parameter (legal) and as a response header (a
        // different section). Registering the string once, unkeyed by section, suppressed the
        // header side's dangling diagnostic — and with a same-named entry under
        // `components.headers` the header read silently answered with the *wrong section's*
        // node.
        let (resolved, diagnostics) = resolve_document(json!({
            "openapi": "3.1.0",
            "paths": {
                "/a": {"get": {
                    "parameters": [{"$ref": "#/components/parameters/Trace"}],
                    "responses": {"200": {
                        "description": "ok",
                        "headers": {"X": {"$ref": "#/components/parameters/Trace"}},
                    }},
                }},
            },
            "components": {
                "parameters": {
                    "Trace": {"name": "trace", "in": "query", "schema": {"type": "string"}},
                },
                "headers": {
                    "Trace": {"schema": {"type": "integer"}},
                },
            },
        }))?;
        assert_eq!(resolved.counts().dangling_components, 1);
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.detail().contains("#/components/headers")),
            "{diagnostics:?}"
        );
    }

    #[test_util::test]
    fn a_component_reference_into_the_wrong_section_does_not_resolve() {
        let (resolved, _) = resolve_document(json!({
            "openapi": "3.1.0",
            "paths": {
                "/a": {"get": {"responses": {"200": {"$ref": "#/components/schemas/Pet"}}}},
            },
            "components": {"schemas": {"Pet": {"type": "object"}}},
        }))?;
        // A Response Object cannot be a schema, so this is a dangling reference and not a
        // silently-wrong one.
        assert_eq!(resolved.counts().dangling_components, 1);
    }
}

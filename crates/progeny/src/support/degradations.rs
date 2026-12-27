//! The degradation report: where a lenient decode deviated from the description, and how.
//!
//! Shipped into generated crates verbatim and compiled here, like the decoder it serves.
//! Kept apart from the decoder because the client runtime carries it whichever way
//! responses are decoded: a strictly decoded response has an empty report, and the shape
//! of what a client returns does not change with the configuration.
//!
//! A report is **keyed by place in the description** rather than by place in the payload, so a
//! page of two hundred records with the same drift is one entry rather than two hundred, and the
//! entry names the pointer an override would use.

#![cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "shipped into generated crates; compiled here to keep its source checked"
    )
)]

use std::collections::BTreeMap;
use std::fmt;

/// Where in the description a degradation happened.
///
/// A generated type and one of its members, by the names the description uses: the Rust
/// type, the pointer it was generated from, and the member's wire name.
/// Equality is by these three, which is what folds every occurrence of one drift across a
/// payload into one entry.
///
/// Only the generated crate spells one. Every type a report can name carries its sites as
/// associated constants — `read::Pet::SITE` for the type itself, `read::Pet::SITE_NAME` for one
/// of its members — so a consumer reads a site, compares it, and asks a report about it, and
/// never restates a pointer the description owns.
///
/// The type's own `SITE` is a `Site`, whose member is `None`.
/// Each `SITE_<MEMBER>` is a [`MemberSite`] instead, because it always names a member: its
/// wire name is a plain `&'static str`, and [`MemberSite::site`] gives the `Site` a report keys
/// the member's entries at.
/// A report holds and is asked with `Site`s, since one entry may be about the type and the next
/// about a member.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Site {
    type_name: &'static str,
    origin: &'static str,
    member: Option<&'static str>,
    declared_in: Option<&'static str>,
}

impl Site {
    /// One site, as the generated crate spells it.
    #[doc(hidden)]
    #[must_use]
    pub const fn new(
        type_name: &'static str,
        origin: &'static str,
        member: Option<&'static str>,
    ) -> Self {
        Self {
            type_name,
            origin,
            member,
            declared_in: None,
        }
    }

    /// The root of a value decoded standalone whose type names no site: a scalar, a tuple.
    #[doc(hidden)]
    pub const UNNAMED: Self = Self::new("value", "", None);

    /// The generated type — or, for a response body's root, the operation that received it.
    #[must_use]
    pub const fn type_name(self) -> &'static str {
        self.type_name
    }

    /// Where the type is written in the description, as a JSON Pointer.
    ///
    /// One generated type has one origin. An inline schema written identically in more than one
    /// place is generated once, so a report about it names the place the type was generated
    /// from, which may be another operation's copy of the same schema.
    #[must_use]
    pub const fn origin(self) -> &'static str {
        self.origin
    }

    /// The member, by its wire name, or `None` for the type itself.
    #[must_use]
    pub const fn member(self) -> Option<&'static str> {
        self.member
    }

    /// The JSON Pointer of the member's schema, which is what an override would be keyed by.
    #[must_use]
    pub fn pointer(&self) -> String {
        match self.member() {
            Some(member) => {
                let escaped = member.replace('~', "~0").replace('/', "~1");
                let object = self.declared_in.unwrap_or(self.origin);
                format!("{object}/properties/{escaped}")
            }
            None => self.origin().to_owned(),
        }
    }
}

impl fmt::Display for Site {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.member() {
            Some(member) => write!(formatter, "{}.{member}", self.type_name()),
            None => formatter.write_str(self.type_name()),
        }
    }
}

/// The site of one member a generated type declares: a [`Site`] whose member is always there.
///
/// Every `SITE_<MEMBER>` constant has this type, so a consumer that needs the member's wire
/// name — to index a raw document, or to name what a write sends — reads it without a `None`
/// that cannot happen.
/// The type's own `SITE` stays a [`Site`], because it names no member.
///
/// A report keys a member's entries at the [`Site`] that [`site`](Self::site) returns, so a
/// report is asked about a member with `report.at(Pet::SITE_NAME.site())`, and a reported entry
/// is compared with `entry.site == Pet::SITE_NAME.site()`.
/// A member site and its [`Site`] print the same and have the same [`pointer`](Self::pointer),
/// and converting keeps the order between member sites.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MemberSite {
    type_name: &'static str,
    origin: &'static str,
    member: &'static str,
    declared_in: Option<&'static str>,
}

impl MemberSite {
    /// One member's site, as the generated crate spells it.
    #[doc(hidden)]
    #[must_use]
    pub const fn new(type_name: &'static str, origin: &'static str, member: &'static str) -> Self {
        Self {
            type_name,
            origin,
            member,
            declared_in: None,
        }
    }

    /// The same member, which another object than the type's own declares: the pointer of a schema
    /// the type extends.
    #[doc(hidden)]
    #[must_use]
    pub const fn declared_in(self, object: &'static str) -> Self {
        Self {
            declared_in: Some(object),
            ..self
        }
    }

    /// The generated type that declares the member.
    #[must_use]
    pub const fn type_name(self) -> &'static str {
        self.type_name
    }

    /// Where the declaring type is written in the description, as a JSON Pointer; see
    /// [`Site::origin`].
    #[must_use]
    pub const fn origin(self) -> &'static str {
        self.origin
    }

    /// The member, by its wire name.
    #[must_use]
    pub const fn member(self) -> &'static str {
        self.member
    }

    /// The general site, which is what a report keys this member's entries at.
    #[must_use]
    pub const fn site(self) -> Site {
        Site {
            type_name: self.type_name,
            origin: self.origin,
            member: Some(self.member),
            declared_in: self.declared_in,
        }
    }

    /// The JSON Pointer of the member's schema, which is what an override would be keyed by.
    #[must_use]
    pub fn pointer(&self) -> String {
        self.site().pointer()
    }
}

impl From<MemberSite> for Site {
    fn from(site: MemberSite) -> Self {
        site.site()
    }
}

impl fmt::Display for MemberSite {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.site(), formatter)
    }
}

/// What a lenient decode tolerated at one site.
///
/// Open to growth: a kind the decoder learns to record later must not break a consumer's
/// match, so a match on it keeps a wildcard arm.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DegradationKind {
    /// A member the description requires was not there.
    RequiredAbsent,
    /// A member was `null` where the description, overrides included, does not allow it.
    NullNotAllowed,
    /// A member was present and could not be read as the type the description declares.
    Undecodable,
    /// A string enum carried a value the description does not list.
    UnknownEnumValue,
    /// A union carried a payload whose tag names no variant, or that fits no variant's shape.
    UnknownUnionValue,
    /// An element of a list, or an entry of a map, could not be read and was left out.
    SkippedElement,
    /// A member the description does not declare.
    UndeclaredMember,
}

impl DegradationKind {
    /// The kind in words, for a report a person reads.
    #[must_use]
    pub fn describe(self) -> &'static str {
        match self {
            Self::RequiredAbsent => "a required member was absent",
            Self::NullNotAllowed => "null where the description does not allow it",
            Self::Undecodable => "a member could not be read as its declared type",
            Self::UnknownEnumValue => "an enum value the description does not list",
            Self::UnknownUnionValue => "a union payload that names no declared variant",
            Self::SkippedElement => "an element could not be read and was left out",
            Self::UndeclaredMember => "a member the description does not declare",
        }
    }

    /// Whether a strict decode would have refused the payload over this, for the kinds that
    /// say so on their own.
    ///
    /// An unlisted enum value or an unrecognized union payload is accepted by the strict
    /// decode too — the types are open under both — so they never count.
    /// A member that is absent or `null` counts only when the strict form reads it as a plain
    /// `T` rather than an `Option<T>`, and an undeclared member only when the strict type
    /// denies unknown members; the recorder knows both and says so when it records.
    fn strict_refuses(self) -> bool {
        match self {
            Self::Undecodable | Self::SkippedElement => true,
            Self::RequiredAbsent
            | Self::NullNotAllowed
            | Self::UnknownEnumValue
            | Self::UnknownUnionValue
            | Self::UndeclaredMember => false,
        }
    }
}

impl fmt::Display for DegradationKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.describe())
    }
}

/// How many times one kind of degradation happened at one site, with a few examples.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Tally {
    count: u32,
    samples: Vec<String>,
}

/// How many examples a tally keeps: enough to see the shape of a drift, few enough that a page
/// of a thousand distinct values costs nothing.
const SAMPLES: usize = 4;

impl Tally {
    /// Keep a sample, until enough distinct ones are kept.
    fn note(&mut self, sample: Option<String>) {
        let Some(sample) = sample else {
            return;
        };
        if self.samples.len() < SAMPLES && !self.samples.contains(&sample) {
            self.samples.push(sample);
        }
    }
}

/// Everything a lenient decode tolerated, aggregated by site and kind.
///
/// Empty for a payload that matched the description exactly.
/// Ordered by site, so a report reads in the description's order rather than the payload's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Degradations {
    entries: BTreeMap<(Site, DegradationKind), Tally>,
    /// Whether a strict decode would have refused the payload: the question an untagged union
    /// asks of each variant when it decides which one a payload is.
    strict_refuses: bool,
    /// What the payload this report describes was decoded as.
    root: Site,
}

/// One line of a report: one kind of degradation at one site.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Degradation<'a> {
    /// Where.
    pub site: Site,
    /// What.
    pub kind: DegradationKind,
    /// How many times, across the whole payload.
    pub count: u32,
    /// A few of the values or messages involved, in arrival order.
    pub samples: &'a [String],
}

impl Default for Degradations {
    /// An empty report of a payload nothing named, which is what [`Degradations::new`] is.
    ///
    /// Written out rather than derived because a [`Site`] has no default: one is always the
    /// generated crate's word about a place in the description.
    fn default() -> Self {
        Self::new()
    }
}

impl Degradations {
    /// An empty report, keyed at the unnamed root.
    #[must_use]
    pub fn new() -> Self {
        Self::rooted(Site::UNNAMED)
    }

    /// An empty report of a payload decoded at `root`.
    #[doc(hidden)]
    #[must_use]
    pub const fn rooted(root: Site) -> Self {
        Self {
            entries: BTreeMap::new(),
            strict_refuses: false,
            root,
        }
    }

    /// Whether the payload matched the description exactly.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// How many distinct site and kind pairs were recorded.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// How many degradations were recorded in total, occurrences included.
    #[must_use]
    pub fn total(&self) -> u32 {
        self.entries.values().map(|tally| tally.count).sum()
    }

    /// Every entry, in site order.
    pub fn iter(&self) -> impl Iterator<Item = Degradation<'_>> {
        self.entries
            .iter()
            .map(|((site, kind), tally)| Degradation {
                site: *site,
                kind: *kind,
                count: tally.count,
                samples: &tally.samples,
            })
    }

    /// The entries recorded at exactly this site: `at(read::Pet::SITE_NAME.site())` for one
    /// member, `at(read::Pet::SITE)` for what the type itself tolerated.
    pub fn at(&self, site: Site) -> impl Iterator<Item = Degradation<'_>> {
        self.iter().filter(move |entry| entry.site == site)
    }

    /// Whether anything was recorded at exactly this site.
    #[must_use]
    pub fn touches(&self, site: Site) -> bool {
        self.at(site).next().is_some()
    }

    /// Every entry of one type, its members included: `within(read::Pet::SITE)`.
    ///
    /// The member a site names is ignored, so asking with a member's site answers about the
    /// type that declares it.
    pub fn within(&self, site: Site) -> impl Iterator<Item = Degradation<'_>> {
        self.iter().filter(move |entry| {
            entry.site.type_name() == site.type_name() && entry.site.origin() == site.origin()
        })
    }

    /// The root this report was decoded at: the operation's response in the client, the type's
    /// own site (or the unnamed root) for [`Decoded::from_json`].
    #[must_use]
    pub const fn root(&self) -> Site {
        self.root
    }

    /// Record one occurrence.
    ///
    /// `strict_refuses` says whether the strict decode of the same payload would have failed
    /// here, for the kinds where the recorder knows more than the kind does: an undeclared
    /// member is refused only by a type that denies them.
    #[doc(hidden)]
    pub fn record(
        &mut self,
        site: Site,
        kind: DegradationKind,
        sample: Option<String>,
        strict_refuses: bool,
    ) {
        let tally = self.entries.entry((site, kind)).or_default();
        tally.count = tally.count.saturating_add(1);
        tally.note(sample);
        self.strict_refuses |= strict_refuses || kind.strict_refuses();
    }

    /// Fold another report into this one, keeping this one's root.
    #[doc(hidden)]
    pub fn merge(&mut self, other: Self) {
        for ((site, kind), tally) in other.entries {
            let mine = self.entries.entry((site, kind)).or_default();
            mine.count = mine.count.saturating_add(tally.count);
            for sample in tally.samples {
                if mine.samples.len() < SAMPLES && !mine.samples.contains(&sample) {
                    mine.samples.push(sample);
                }
            }
        }
        self.strict_refuses |= other.strict_refuses;
    }

    /// Fold in another report's findings, as ones a strict decode would not have refused.
    ///
    /// For a value whose strict decode keeps what it cannot read in an open arm: what reading it
    /// further tolerated is still said, but the value as a whole was never refused.
    #[doc(hidden)]
    pub(crate) fn merge_tolerated(&mut self, other: Self) {
        let refused = self.strict_refuses;
        self.merge(other);
        self.strict_refuses = refused;
    }

    /// Whether a strict decode of the payload this report describes would have failed.
    #[doc(hidden)]
    #[must_use]
    pub fn strict_refuses(&self) -> bool {
        self.strict_refuses
    }
}

impl fmt::Display for Degradations {
    /// One line per entry: the site, the kind, the count, a few samples, and the pointer.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, entry) in self.iter().enumerate() {
            if index > 0 {
                formatter.write_str("\n")?;
            }
            write!(
                formatter,
                "{}: {} ×{}",
                entry.site,
                entry.kind.describe(),
                entry.count
            )?;
            if !entry.samples.is_empty() {
                write!(formatter, ", e.g. {}", entry.samples.join(", "))?;
            }
            write!(formatter, " ({})", entry.site.pointer())?;
        }
        Ok(())
    }
}

/// A value read leniently, and what reading it tolerated.
///
/// The ways to make one are on the decoder's side of the module wall, in `lenient.rs`:
/// `Decoded::from_json` and `Decoded::from_deserializer`. Only this accessor is here, so that a
/// strictly decoded crate — which ships the report and not the decoder — still has it on the
/// `Decoded` a response hands back.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Decoded<T> {
    /// The value, as far as the payload allowed.
    pub value: T,
    /// What did not match the description on the way.
    pub degradations: Degradations,
}

impl<T> Decoded<T> {
    /// Whether reading the value tolerated anything.
    #[must_use]
    pub fn is_degraded(&self) -> bool {
        !self.degradations.is_empty()
    }
}

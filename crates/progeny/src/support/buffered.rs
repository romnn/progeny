//! Runtime support for the hand-written `Deserialize` implementations.
//!
//! This file is shipped into generated crates verbatim, and it is also compiled and unit-tested as
//! part of progeny itself — the same source in both places, so a change cannot pass the tests here
//! and break there.
//!
//! The machinery is monomorphic and lives once per generated crate; the per-type code is two thin
//! function bodies that call into it. That ratio is the whole point: the serde derive expands to
//! about nine bodies per struct, and the cost of compiling a generated crate is dominated by
//! function bodies rather than by type count.
//!
//! Three behaviours here are not conveniences but requirements, each one a bug the predecessor had:
//!
//! * **Members are held in an association list, never a map.** A map would silently keep the last
//!   of two members with the same name; the serde derive rejects that, so this has to as well.
//! * **A bare `Option<T>` accepts an absent member**, with no `default` attribute. serde routes a
//!   missing member through a deserializer whose `deserialize_option` answers `visit_none`, and
//!   [`Missing`] mirrors that exactly. Getting it wrong would reject valid responses.
//! * **Replaying a buffered member reports the same error the format would have.** The error type is
//!   the format's own, so `invalid type` and `unknown variant` read the way they always do.

#![expect(
    dead_code,
    reason = "this file is shipped into generated crates; inside progeny it exists to be compiled and tested"
)]

use std::fmt;

use serde::de::{
    self, Deserialize, DeserializeSeed, Deserializer, EnumAccess, IntoDeserializer, MapAccess,
    SeqAccess, VariantAccess, Visitor,
};

// Carried-tag unions hold an unrecognized payload as arbitrary JSON, and this file is shipped
// into crates that always depend on `serde_json`.
use serde_json::Value;

/// One buffered value, in whatever form the format handed it over.
///
/// Borrowed where the format allows it (`Str`, `Bytes`) so that reading a member out of the buffer
/// does not copy a string that the input already holds.
///
/// `pub` rather than crate-visible because the lenient decoder's trait takes one, and that trait
/// is implemented on a generated crate's public types; the support module itself is hidden.
#[derive(Debug, Clone, PartialEq)]
pub enum Content<'de> {
    Bool(bool),
    I64(i64),
    U64(u64),
    F64(f64),
    /// A number `serde_json`'s `arbitrary_precision` handed over as its digits, kept as written
    /// because neither a 64-bit integer nor a float holds it exactly.
    Number(String),
    Str(&'de str),
    String(String),
    Bytes(&'de [u8]),
    ByteBuf(Vec<u8>),
    Unit,
    None,
    Some(Box<Content<'de>>),
    Seq(Vec<Content<'de>>),
    Map(Vec<(Content<'de>, Content<'de>)>),
    Newtype(Box<Content<'de>>),
}

impl Content<'_> {
    /// What this value is, for an `invalid type` message.
    pub(crate) fn unexpected(&self) -> de::Unexpected<'_> {
        match self {
            Content::Bool(value) => de::Unexpected::Bool(*value),
            Content::I64(value) => de::Unexpected::Signed(*value),
            Content::U64(value) => de::Unexpected::Unsigned(*value),
            Content::F64(value) => de::Unexpected::Float(*value),
            Content::Number(_) => de::Unexpected::Other("number"),
            Content::Str(value) => de::Unexpected::Str(value),
            Content::String(value) => de::Unexpected::Str(value),
            Content::Bytes(value) => de::Unexpected::Bytes(value),
            Content::ByteBuf(value) => de::Unexpected::Bytes(value),
            Content::Unit => de::Unexpected::Unit,
            Content::None | Content::Some(_) => de::Unexpected::Option,
            Content::Seq(_) => de::Unexpected::Seq,
            Content::Map(_) => de::Unexpected::Map,
            Content::Newtype(_) => de::Unexpected::NewtypeStruct,
        }
    }

    /// The text of a member name, when the value is one.
    pub(crate) fn as_str(&self) -> Option<&str> {
        match self {
            Content::Str(value) => Some(value),
            Content::String(value) => Some(value),
            Content::Bytes(value) => std::str::from_utf8(value).ok(),
            Content::ByteBuf(value) => std::str::from_utf8(value).ok(),
            _ => None,
        }
    }
}

impl<'de> Deserialize<'de> for Content<'de> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(ContentVisitor)
    }
}

struct ContentVisitor;

impl<'de> Visitor<'de> for ContentVisitor {
    type Value = Content<'de>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("any value")
    }

    fn visit_bool<E>(self, value: bool) -> Result<Self::Value, E> {
        Ok(Content::Bool(value))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E> {
        Ok(Content::I64(value))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E> {
        Ok(Content::U64(value))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E> {
        Ok(Content::F64(value))
    }

    fn visit_str<E>(self, value: &str) -> Result<Self::Value, E> {
        Ok(Content::String(value.to_owned()))
    }

    fn visit_borrowed_str<E>(self, value: &'de str) -> Result<Self::Value, E> {
        Ok(Content::Str(value))
    }

    fn visit_string<E>(self, value: String) -> Result<Self::Value, E> {
        Ok(Content::String(value))
    }

    fn visit_bytes<E>(self, value: &[u8]) -> Result<Self::Value, E> {
        Ok(Content::ByteBuf(value.to_vec()))
    }

    fn visit_borrowed_bytes<E>(self, value: &'de [u8]) -> Result<Self::Value, E> {
        Ok(Content::Bytes(value))
    }

    fn visit_byte_buf<E>(self, value: Vec<u8>) -> Result<Self::Value, E> {
        Ok(Content::ByteBuf(value))
    }

    fn visit_unit<E>(self) -> Result<Self::Value, E> {
        Ok(Content::Unit)
    }

    fn visit_none<E>(self) -> Result<Self::Value, E> {
        Ok(Content::None)
    }

    fn visit_some<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        Deserialize::deserialize(deserializer).map(|content| Content::Some(Box::new(content)))
    }

    fn visit_newtype_struct<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        Deserialize::deserialize(deserializer).map(|content| Content::Newtype(Box::new(content)))
    }

    fn visit_seq<A>(self, mut access: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut items = Vec::with_capacity(access.size_hint().unwrap_or(0));
        while let Some(item) = access.next_element()? {
            items.push(item);
        }
        Ok(Content::Seq(items))
    }

    fn visit_map<A>(self, mut access: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut members = Vec::with_capacity(access.size_hint().unwrap_or(0));
        while let Some(entry) = access.next_entry()? {
            members.push(entry);
        }
        // serde_json's `arbitrary_precision` spells every number it cannot hand over as a
        // primitive — floats, and integers past 64 bits — as a one-entry map keyed by its
        // private token, delivered through `deserialize_any` exactly like a real map. Kept as
        // a map, the replay hands a float visitor a `Map` and every `type: number` member
        // stops decoding the moment *any* crate in the consumer's build graph turns the
        // feature on. The token is stable public behavior: serde_json's own
        // `Number::deserialize` matches on it the same way.
        if let [(key, value)] = members.as_slice() {
            let token = match key {
                Content::Str(text) => Some(*text),
                Content::String(text) => Some(text.as_str()),
                _ => None,
            };
            if token == Some(NUMBER_TOKEN) {
                let digits = match value {
                    Content::Str(text) => Some(*text),
                    Content::String(text) => Some(text.as_str()),
                    _ => None,
                };
                if let Some(digits) = digits {
                    if let Ok(number) = digits.parse::<u64>() {
                        return Ok(Content::U64(number));
                    }
                    if let Ok(number) = digits.parse::<i64>() {
                        return Ok(Content::I64(number));
                    }
                    // A float holds the value of any decimal of at most 15 significant digits,
                    // and every visitor takes a float, serde's own untagged and flattened
                    // buffering included. A longer number a float would change, so it is
                    // replayed as the same token it arrived as, which keeps it exact for a
                    // `serde_json::Number`.
                    if let Ok(number) = digits.parse::<f64>()
                        && number.is_finite()
                        && significant_digits(digits) <= 15
                    {
                        return Ok(Content::F64(number));
                    }
                    return Ok(Content::Number(digits.to_owned()));
                }
            }
        }
        Ok(Content::Map(members))
    }
}

/// A deserializer that replays one buffered value.
pub(crate) struct ContentDeserializer<'de, E> {
    content: Content<'de>,
    error: std::marker::PhantomData<E>,
}

impl<'de, E> ContentDeserializer<'de, E> {
    pub(crate) fn new(content: Content<'de>) -> Self {
        Self {
            content,
            error: std::marker::PhantomData,
        }
    }
}

impl<'de, E> Deserializer<'de> for ContentDeserializer<'de, E>
where
    E: de::Error,
{
    type Error = E;

    fn deserialize_any<V>(self, visitor: V) -> Result<V::Value, E>
    where
        V: Visitor<'de>,
    {
        match self.content {
            Content::Bool(value) => visitor.visit_bool(value),
            Content::I64(value) => visitor.visit_i64(value),
            Content::U64(value) => visitor.visit_u64(value),
            Content::F64(value) => visitor.visit_f64(value),
            Content::Number(digits) => {
                let entry = std::iter::once((NUMBER_TOKEN, digits));
                let mut map = de::value::MapDeserializer::new(entry);
                let value = visitor.visit_map(&mut map)?;
                map.end()?;
                Ok(value)
            }
            Content::Str(value) => visitor.visit_borrowed_str(value),
            Content::String(value) => visitor.visit_string(value),
            Content::Bytes(value) => visitor.visit_borrowed_bytes(value),
            Content::ByteBuf(value) => visitor.visit_byte_buf(value),
            Content::Unit => visitor.visit_unit(),
            Content::None => visitor.visit_none(),
            Content::Some(value) => visitor.visit_some(ContentDeserializer::new(*value)),
            // `end()` is the arity check, and it is not optional. A visitor asked for a fixed
            // arity — a tuple, a `[T; N]` — stops as soon as it has that many and never asks
            // again, so without this the leftovers are dropped **silently**. When the format reads
            // the sequence itself the format notices (`serde_json` answers a three-element array
            // read as a pair with a trailing-characters error); replay makes progeny the format,
            // and it has to notice on its own behalf. serde's own `SeqDeserializer::deserialize_any`
            // does exactly this, and handing the access straight to the visitor is what skips it.
            Content::Seq(items) => {
                let mut sequence =
                    de::value::SeqDeserializer::new(items.into_iter().map(
                        |item| -> ContentDeserializer<'de, E> { ContentDeserializer::new(item) },
                    ));
                let value = visitor.visit_seq(&mut sequence)?;
                sequence.end()?;
                Ok(value)
            }
            Content::Map(members) => {
                let mut map =
                    de::value::MapDeserializer::new(members.into_iter().map(|(key, value)| {
                        (
                            ContentDeserializer::<'de, E>::new(key),
                            ContentDeserializer::<'de, E>::new(value),
                        )
                    }));
                let value = visitor.visit_map(&mut map)?;
                map.end()?;
                Ok(value)
            }
            Content::Newtype(value) => {
                visitor.visit_newtype_struct(ContentDeserializer::new(*value))
            }
        }
    }

    /// An absent member and an explicit `null` both answer `visit_none`, which is what the derive
    /// does and therefore what this must do.
    fn deserialize_option<V>(self, visitor: V) -> Result<V::Value, E>
    where
        V: Visitor<'de>,
    {
        match self.content {
            Content::None | Content::Unit => visitor.visit_none(),
            Content::Some(value) => visitor.visit_some(ContentDeserializer::new(*value)),
            other => visitor.visit_some(ContentDeserializer::new(other)),
        }
    }

    /// A string, and only a string, as the format itself reads one.
    ///
    /// Forwarding to [`Self::deserialize_any`] would hand a sequence to a visitor that also reads
    /// one: a `uuid` codec reads its compact form from an array of numbers, so a string branch of
    /// a union would take a list meant for a later branch.
    /// `serde_json` refuses anything but a string here, so the replay does too.
    fn deserialize_str<V>(self, visitor: V) -> Result<V::Value, E>
    where
        V: Visitor<'de>,
    {
        match self.content {
            Content::Str(_) | Content::String(_) | Content::Bytes(_) | Content::ByteBuf(_) => {
                self.deserialize_any(visitor)
            }
            Content::Some(inner) | Content::Newtype(inner) => {
                ContentDeserializer::<E>::new(*inner).deserialize_str(visitor)
            }
            other => Err(de::Error::invalid_type(other.unexpected(), &visitor)),
        }
    }

    fn deserialize_string<V>(self, visitor: V) -> Result<V::Value, E>
    where
        V: Visitor<'de>,
    {
        self.deserialize_str(visitor)
    }

    fn deserialize_newtype_struct<V>(self, _name: &'static str, visitor: V) -> Result<V::Value, E>
    where
        V: Visitor<'de>,
    {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_enum<V>(
        self,
        _name: &'static str,
        _variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, E>
    where
        V: Visitor<'de>,
    {
        let (variant, value) = match self.content {
            Content::Map(mut members) if members.len() == 1 => match members.pop() {
                Some((variant, value)) => (variant, Some(value)),
                None => (Content::Unit, None),
            },
            content @ (Content::Str(_) | Content::String(_)) => (content, None),
            other => {
                return Err(de::Error::invalid_type(
                    other.unexpected(),
                    &"string or map",
                ));
            }
        };
        visitor.visit_enum(EnumReplay {
            variant,
            value,
            error: std::marker::PhantomData,
        })
    }

    fn deserialize_f64<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, E> {
        self.number(visitor, Wide::No)
    }

    fn deserialize_f32<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, E> {
        self.number(visitor, Wide::No)
    }

    fn deserialize_i8<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, E> {
        self.number(visitor, Wide::No)
    }

    fn deserialize_i16<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, E> {
        self.number(visitor, Wide::No)
    }

    fn deserialize_i32<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, E> {
        self.number(visitor, Wide::No)
    }

    fn deserialize_i64<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, E> {
        self.number(visitor, Wide::No)
    }

    fn deserialize_i128<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, E> {
        self.number(visitor, Wide::Signed)
    }

    fn deserialize_u8<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, E> {
        self.number(visitor, Wide::No)
    }

    fn deserialize_u16<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, E> {
        self.number(visitor, Wide::No)
    }

    fn deserialize_u32<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, E> {
        self.number(visitor, Wide::No)
    }

    fn deserialize_u64<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, E> {
        self.number(visitor, Wide::No)
    }

    fn deserialize_u128<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, E> {
        self.number(visitor, Wide::Unsigned)
    }

    serde::forward_to_deserialize_any! {
        bool char bytes byte_buf
        unit unit_struct seq tuple tuple_struct map struct identifier ignored_any
    }
}

/// How many significant digits a JSON number spells: its mantissa without sign, point, or the
/// zeros at either end.
fn significant_digits(number: &str) -> usize {
    let mantissa = number.split(['e', 'E']).next().unwrap_or(number);
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    digits.trim_start_matches('0').trim_end_matches('0').len()
}

/// The member name `serde_json`'s `arbitrary_precision` hands a number over under, as the one
/// entry of a map.
///
/// The token is stable public behavior: `serde_json`'s own `Number::deserialize` matches on it.
const NUMBER_TOKEN: &str = "$serde_json::private::Number";

impl<'de, E> ContentDeserializer<'de, E>
where
    E: de::Error,
{
    /// A number kept as its digits, read by a visitor that asked for one primitive.
    ///
    /// A 128-bit integer reads the digits exactly where they fit one.
    /// Otherwise the number is the float it always read as, which a visitor that cannot take a
    /// float refuses as `serde_json` does; any other value is replayed as usual.
    fn number<V>(self, visitor: V, wide: Wide) -> Result<V::Value, E>
    where
        V: Visitor<'de>,
    {
        let Content::Number(digits) = self.content else {
            return self.deserialize_any(visitor);
        };
        match wide {
            Wide::Signed => {
                if let Ok(value) = digits.parse() {
                    return visitor.visit_i128(value);
                }
            }
            Wide::Unsigned => {
                if let Ok(value) = digits.parse() {
                    return visitor.visit_u128(value);
                }
            }
            Wide::No => {}
        }
        match digits.parse() {
            Ok(value) => visitor.visit_f64(value),
            Err(_) => Err(de::Error::invalid_value(
                de::Unexpected::Str(&digits),
                &visitor,
            )),
        }
    }
}

/// Which 128-bit integer a primitive visitor reads, if it reads one.
#[derive(Clone, Copy)]
enum Wide {
    Signed,
    Unsigned,
    No,
}

impl<'de, E> IntoDeserializer<'de, E> for ContentDeserializer<'de, E>
where
    E: de::Error,
{
    type Deserializer = Self;

    fn into_deserializer(self) -> Self {
        self
    }
}

/// Replays a buffered enum.
struct EnumReplay<'de, E> {
    variant: Content<'de>,
    value: Option<Content<'de>>,
    error: std::marker::PhantomData<E>,
}

impl<'de, E> EnumAccess<'de> for EnumReplay<'de, E>
where
    E: de::Error,
{
    type Error = E;
    type Variant = Self;

    fn variant_seed<V>(mut self, seed: V) -> Result<(V::Value, Self), E>
    where
        V: DeserializeSeed<'de>,
    {
        let variant = std::mem::replace(&mut self.variant, Content::Unit);
        let value = seed.deserialize(ContentDeserializer::new(variant))?;
        Ok((value, self))
    }
}

impl<'de, E> VariantAccess<'de> for EnumReplay<'de, E>
where
    E: de::Error,
{
    type Error = E;

    fn unit_variant(self) -> Result<(), E> {
        match self.value {
            None => Ok(()),
            Some(value) => Err(de::Error::invalid_type(value.unexpected(), &"unit variant")),
        }
    }

    fn newtype_variant_seed<T>(self, seed: T) -> Result<T::Value, E>
    where
        T: DeserializeSeed<'de>,
    {
        match self.value {
            Some(value) => seed.deserialize(ContentDeserializer::new(value)),
            None => Err(de::Error::invalid_type(
                de::Unexpected::UnitVariant,
                &"newtype variant",
            )),
        }
    }

    fn tuple_variant<V>(self, _len: usize, visitor: V) -> Result<V::Value, E>
    where
        V: Visitor<'de>,
    {
        match self.value {
            Some(value) => ContentDeserializer::new(value).deserialize_any(visitor),
            None => Err(de::Error::invalid_type(
                de::Unexpected::UnitVariant,
                &"tuple variant",
            )),
        }
    }

    fn struct_variant<V>(self, _fields: &'static [&'static str], visitor: V) -> Result<V::Value, E>
    where
        V: Visitor<'de>,
    {
        match self.value {
            Some(value) => ContentDeserializer::new(value).deserialize_any(visitor),
            None => Err(de::Error::invalid_type(
                de::Unexpected::UnitVariant,
                &"struct variant",
            )),
        }
    }
}

/// The deserializer a member that was not there is read from.
///
/// `deserialize_option` answers `visit_none`, which is exactly why a bare `Option<T>` field accepts
/// an absent member without `#[serde(default)]`. Everything else reports the member as missing.
pub(crate) struct Missing<E> {
    name: &'static str,
    error: std::marker::PhantomData<E>,
}

impl<E> Missing<E> {
    pub(crate) fn new(name: &'static str) -> Self {
        Self {
            name,
            error: std::marker::PhantomData,
        }
    }
}

impl<'de, E> Deserializer<'de> for Missing<E>
where
    E: de::Error,
{
    type Error = E;

    fn deserialize_any<V>(self, _visitor: V) -> Result<V::Value, E>
    where
        V: Visitor<'de>,
    {
        Err(de::Error::missing_field(self.name))
    }

    fn deserialize_option<V>(self, visitor: V) -> Result<V::Value, E>
    where
        V: Visitor<'de>,
    {
        visitor.visit_none()
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf
        unit unit_struct newtype_struct seq tuple tuple_struct map struct enum identifier
        ignored_any
    }
}

/// What to do with a member the type does not declare.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unknown {
    Ignore,
    Deny,
    /// Keep it, for the type's capture member to take with [`Buffer::take_rest`].
    Capture,
}

/// The members of one object, buffered by name.
pub(crate) struct Buffer<'de> {
    members: Vec<(&'static str, Content<'de>)>,
    /// The members no declared name claimed, in arrival order, under [`Unknown::Capture`].
    rest: Vec<(Content<'de>, Content<'de>)>,
}

impl<'de> Buffer<'de> {
    /// The members no declared name claimed, replayed into the type's capture member.
    ///
    /// A map keyed by `String`, typed as the schema's `additionalProperties` says or as arbitrary
    /// JSON when it says nothing: the capture member has no wire name of its own, so it is read
    /// last, from whatever the declared members left.
    pub(crate) fn take_rest<T, E>(&mut self) -> Result<T, E>
    where
        T: Deserialize<'de>,
        E: de::Error,
    {
        let rest = std::mem::take(&mut self.rest);
        T::deserialize(ContentDeserializer::new(Content::Map(rest)))
    }

    /// Read a declared member out of the buffer.
    ///
    /// The scan is linear over a field list that is known and short at compile time, which is both
    /// faster than hashing and the reason duplicates are detectable at all.
    pub(crate) fn take<T, E>(&mut self, name: &'static str) -> Result<T, E>
    where
        T: Deserialize<'de>,
        E: de::Error,
    {
        match self.position(name) {
            Some(content) => T::deserialize(ContentDeserializer::new(content)),
            None => T::deserialize(Missing::new(name)),
        }
    }

    fn position(&mut self, name: &'static str) -> Option<Content<'de>> {
        let at = self
            .members
            .iter()
            .position(|(member, _)| *member == name)?;
        // `swap_remove` rather than `remove`: order does not matter once the names are known, and
        // every member is taken exactly once.
        Some(self.members.swap_remove(at).1)
    }
}

/// A type the buffered path can assemble from a buffer of its members.
///
/// A trait rather than a closure because the assembling has to be generic over the format's error
/// type, and a closure cannot be. That is not a detail: assembling has to happen **inside** the
/// visitor, so that the format sees the error come out of `visit_map` and attaches its own position
/// to it. Doing it afterwards produces a "missing field" message with no position, where the derive
/// produces one ending "at line 1 column 14"; the differential harness is what found that out.
pub(crate) trait Assemble<'de>: Sized {
    /// The struct's name, as the format is told it.
    const NAME: &'static str;
    /// Every member's wire name, in declaration order.
    const FIELDS: &'static [&'static str];

    /// Build the value from its buffered members.
    fn assemble<E>(buffer: &mut Buffer<'de>) -> Result<Self, E>
    where
        E: de::Error;
}

/// Buffers an object's members, checking for duplicates and unknown names, then assembles it.
///
/// It reads an object and nothing else.
/// The serde derive also reads a struct from a sequence, by position, which no JSON Schema object
/// describes; inside an untagged union that let an object branch take a list meant for a later
/// one.
/// Under the derive, [`Object`] refuses a sequence the same way.
pub(crate) struct BufferVisitor<T> {
    unknown: Unknown,
    value: std::marker::PhantomData<T>,
}

impl<T> BufferVisitor<T> {
    pub(crate) fn new(unknown: Unknown) -> Self {
        Self {
            unknown,
            value: std::marker::PhantomData,
        }
    }
}

impl<'de, T> Visitor<'de> for BufferVisitor<T>
where
    T: Assemble<'de>,
{
    type Value = T;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "struct {}", T::NAME)
    }

    fn visit_map<A>(self, mut access: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let fields = T::FIELDS;
        let mut buffer = Buffer {
            members: Vec::with_capacity(fields.len()),
            rest: Vec::new(),
        };
        while let Some(key) = access.next_key::<Content<'de>>()? {
            let declared = key
                .as_str()
                .and_then(|name| fields.iter().find(|field| **field == name).copied());
            match declared {
                Some(field) => {
                    if buffer.members.iter().any(|(member, _)| *member == field) {
                        return Err(de::Error::duplicate_field(field));
                    }
                    buffer.members.push((field, access.next_value()?));
                }
                None => match self.unknown {
                    Unknown::Ignore => {
                        access.next_value::<de::IgnoredAny>()?;
                    }
                    Unknown::Deny => {
                        let name = key.as_str().unwrap_or_default().to_owned();
                        return Err(de::Error::unknown_field(&name, fields));
                    }
                    Unknown::Capture => {
                        buffer.rest.push((key, access.next_value()?));
                    }
                },
            }
        }
        T::assemble(&mut buffer)
    }
}

/// A deserializer that hands a struct's derived visitor an object and nothing else.
///
/// A derived struct's `Deserialize` goes through this, so that it refuses a sequence as
/// [`BufferVisitor`] does, with the same message.
/// Asking the format for a map is not enough on its own, because a replay may answer any request
/// from what it holds, so the visitor refuses a sequence too.
pub(crate) struct Object<D>(pub(crate) D);

impl<'de, D> Deserializer<'de> for Object<D>
where
    D: Deserializer<'de>,
{
    type Error = D::Error;

    fn deserialize_any<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: Visitor<'de>,
    {
        self.0.deserialize_any(Members(visitor))
    }

    fn deserialize_map<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: Visitor<'de>,
    {
        self.0.deserialize_map(Members(visitor))
    }

    fn deserialize_struct<V>(
        self,
        name: &'static str,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Self::Error>
    where
        V: Visitor<'de>,
    {
        self.0.deserialize_struct(name, fields, Members(visitor))
    }

    fn is_human_readable(&self) -> bool {
        self.0.is_human_readable()
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf
        option unit unit_struct newtype_struct seq tuple tuple_struct enum identifier ignored_any
    }
}

/// A visitor that passes an object on and refuses everything else, a sequence included.
struct Members<V>(V);

impl<'de, V> Visitor<'de> for Members<V>
where
    V: Visitor<'de>,
{
    type Value = V::Value;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.expecting(formatter)
    }

    fn visit_map<A>(self, access: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        self.0.visit_map(access)
    }
}

/// Resolves a carried-tag enum: reads the tag member of a buffered payload and replays the whole
/// payload — tag included — into the variant type it names.
///
/// The variant types of such an enum declare the tag member themselves, which is why nothing is
/// taken out of the payload before the replay: the type keeps the member and writes it back when
/// serialized, so a value round-trips with its tag where the wire had it.
///
/// The resolver receives the position of the matched name in `variants`, always in range.
/// `variants` lists every spelling of every variant, so several positions can name one variant.
/// Several variants may list one spelling too, in a union that tells those apart by shape: each
/// variant listing the payload's spelling is then tried in order, the first whose type reads the
/// payload is the value, and a payload none of them reads goes to `unknown`, however many there
/// are.
/// A payload without the tag member is the variant at `absent`, and one whose tag is `null` is
/// the variant at `null`, where the description names one.
/// A payload that names no variant — no tag or a `null` one where nothing is named for it, a tag
/// that is not a string, a tag the description does not list, or no object at all — goes to
/// `unknown` as arbitrary JSON instead: the union is open, and the value was already on the wire.
/// The generated match binds its last variant with a `_` arm on the strength of the range
/// guarantee, which is what keeps the match total without a dead error arm.
pub(crate) fn dispatch<'de, T, E, F, U>(
    tag: &'static str,
    variants: &'static [&'static str],
    absent: Option<usize>,
    null: Option<usize>,
    payload: Content<'de>,
    mut resolve: F,
    unknown: U,
) -> Result<T, E>
where
    E: de::Error,
    F: FnMut(usize, ContentDeserializer<'de, E>) -> Result<T, E>,
    U: FnOnce(Value) -> T,
{
    let Some(choice) = choice(&payload, tag, variants, absent, null)? else {
        return Deserialize::deserialize(ContentDeserializer::<'de, E>::new(payload)).map(unknown);
    };
    let repeated = variants
        .iter()
        .enumerate()
        .any(|(at, name)| variants.iter().skip(at + 1).any(|other| other == name));
    if !repeated {
        return resolve(choice, ContentDeserializer::new(payload));
    }
    for position in sharing(variants, choice) {
        if let Ok(value) = resolve(position, ContentDeserializer::new(payload.clone())) {
            return Ok(value);
        }
    }
    Deserialize::deserialize(ContentDeserializer::<'de, E>::new(payload)).map(unknown)
}

/// Every position at or after `choice` that spells the name `choice` does, `choice` first.
pub(crate) fn sharing(variants: &[&str], choice: usize) -> Vec<usize> {
    let Some(name) = variants.get(choice) else {
        return vec![choice];
    };
    (choice..variants.len())
        .filter(|&position| variants.get(position) == Some(name))
        .collect()
}

/// Whether a payload is an object with a member named `name`.
///
/// A carried-tag union tries a payload without its tag member against the variants no tag names
/// before it reads the tag.
pub(crate) fn has_member(payload: &Content<'_>, name: &str) -> bool {
    matches!(payload, Content::Map(members) if members.iter().any(|(key, _)| key.as_str() == Some(name)))
}

/// Which variant a payload names in its tag member, or `None` when it names none.
///
/// A missing member is the variant at `absent` and a `null` one the variant at `null`, as
/// [`dispatch`] describes.
/// Only a payload that writes the tag twice is refused: it has said two things, and neither
/// reading is the open arm.
pub(crate) fn choice<E>(
    payload: &Content<'_>,
    tag: &'static str,
    variants: &'static [&'static str],
    absent: Option<usize>,
    null: Option<usize>,
) -> Result<Option<usize>, E>
where
    E: de::Error,
{
    let Content::Map(members) = payload else {
        return Ok(None);
    };
    let mut member: Option<&Content<'_>> = None;
    for (key, value) in members {
        if key.as_str() != Some(tag) {
            continue;
        }
        // Refused here rather than left to the replay so that a payload writing two tags fails
        // the same way whichever variant implementation would have read it second — and
        // whether or not the first one was a string, so the order of the two cannot decide it.
        if member.is_some() {
            return Err(de::Error::duplicate_field(tag));
        }
        member = Some(value);
    }
    Ok(match member {
        // No tag member at all
        None => absent,
        // An explicit `null`, which is not the member being absent
        Some(Content::Unit | Content::None) => null,
        // A tag spelled as text, or a value of another kind that names nothing
        Some(value) => value
            .as_str()
            .and_then(|text| variants.iter().position(|variant| *variant == text)),
    })
}

/// Which variant of a keyed union a payload names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeyedChoice {
    /// A listed string, by position among the unit variants.
    Unit(usize),
    /// A single-member object whose key is listed, by position among the data variants.
    Data(usize),
    /// Anything else, which the open arm keeps.
    Other,
}

/// Which variant a keyed union's payload names: a listed string, or an object whose one member
/// has a listed key.
///
/// An object with other members beside a listed key names no variant and stays whole.
/// Only a payload that writes a listed key twice is refused: it has said two things, and neither
/// reading is the open arm.
pub(crate) fn keyed_choice<E>(
    content: &Content<'_>,
    units: &'static [&'static str],
    keys: &'static [&'static str],
) -> Result<KeyedChoice, E>
where
    E: de::Error,
{
    // A string names a unit variant, or nothing.
    if let Some(text) = content.as_str() {
        return Ok(units
            .iter()
            .position(|unit| *unit == text)
            .map_or(KeyedChoice::Other, KeyedChoice::Unit));
    }
    // Anything but a string or an object names nothing.
    let Content::Map(members) = content else {
        return Ok(KeyedChoice::Other);
    };
    // A listed key written twice, wherever the two sit.
    for (index, (key, _)) in members.iter().enumerate() {
        let Some(listed) = keys.iter().find(|listed| key.as_str() == Some(**listed)) else {
            continue;
        };
        let repeated = members
            .iter()
            .skip(index + 1)
            .any(|(other, _)| other.as_str() == Some(*listed));
        if repeated {
            return Err(de::Error::duplicate_field(listed));
        }
    }
    // Only an object with exactly one member is named by its key.
    let [(key, _)] = members.as_slice() else {
        return Ok(KeyedChoice::Other);
    };
    Ok(key
        .as_str()
        .and_then(|key| keys.iter().position(|listed| *listed == key))
        .map_or(KeyedChoice::Other, KeyedChoice::Data))
}

/// Reads a keyed union: a listed string through `unit`, a named payload through `data`, and
/// anything else — or a named payload `data` cannot read — whole through `unknown`.
///
/// `unit` answers `None` for a position it does not hold, which only a union without unit
/// variants has.
pub(crate) fn keyed<'de, T, E, U, F, O>(
    payload: Content<'de>,
    units: &'static [&'static str],
    keys: &'static [&'static str],
    unit: U,
    data: F,
    unknown: O,
) -> Result<T, E>
where
    E: de::Error,
    U: FnOnce(usize) -> Option<T>,
    F: FnOnce(usize, ContentDeserializer<'de, E>) -> Result<T, E>,
    O: FnOnce(Value) -> T,
{
    let read = match keyed_choice::<E>(&payload, units, keys)? {
        KeyedChoice::Unit(index) => unit(index),
        // The member's value is read from a copy, so the envelope is still whole for the open
        // arm if the payload's type refuses it.
        KeyedChoice::Data(index) => match &payload {
            Content::Map(members) => members
                .first()
                .and_then(|(_, value)| data(index, ContentDeserializer::new(value.clone())).ok()),
            _ => None,
        },
        KeyedChoice::Other => None,
    };
    match read {
        Some(value) => Ok(value),
        // Open arm: the envelope exactly as it arrived.
        None => Deserialize::deserialize(ContentDeserializer::<'de, E>::new(payload)).map(unknown),
    }
}

/// Resolves an open string enum from the string alone.
///
/// Read with `deserialize_str` rather than `deserialize_enum`: the wire carries a string, the
/// description says so, and a string the description does not list is the fallback variant
/// rather than an error. No buffering, so this keeps working with formats that are not
/// self-describing and reports the format's own error positions.
pub(crate) struct OpenVariants<T> {
    name: &'static str,
    resolve: fn(&str) -> Option<T>,
    fallback: fn(String) -> T,
}

impl<T> OpenVariants<T> {
    pub(crate) fn new(
        name: &'static str,
        resolve: fn(&str) -> Option<T>,
        fallback: fn(String) -> T,
    ) -> Self {
        Self {
            name,
            resolve,
            fallback,
        }
    }
}

impl<T> Visitor<'_> for OpenVariants<T> {
    type Value = T;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "a string, for enum {}", self.name)
    }

    fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok((self.resolve)(value).unwrap_or_else(|| (self.fallback)(value.to_owned())))
    }

    fn visit_string<E>(self, value: String) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok((self.resolve)(&value).unwrap_or_else(|| (self.fallback)(value)))
    }

    fn visit_bytes<E>(self, value: &[u8]) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        match std::str::from_utf8(value) {
            Ok(text) => self.visit_str(text),
            Err(_) => Err(de::Error::invalid_type(de::Unexpected::Bytes(value), &self)),
        }
    }
}

/// Serialize a carried-tag variant with its tag member guaranteed on the wire.
///
/// The enum variant is the tag's source of truth: a hand-built payload may hold nothing, or a
/// stale value, in its own tag member, and the wire must name the arm the caller chose — the
/// same arm this deserializer would dispatch back to. The member is written with the variant's
/// value whatever the payload holds.
pub fn serialize_carried<T, S>(
    value: &T,
    tag: &'static str,
    variant: &str,
    serializer: S,
) -> Result<S::Ok, S::Error>
where
    T: serde::Serialize,
    S: serde::Serializer,
{
    value.serialize(TagInjector {
        inner: serializer,
        tag,
        written: Written::First(variant),
    })
}

/// The ways a carried-tag variant may be named on the wire, where it may be named by more than
/// its one written value.
pub struct Spellings {
    /// Every spelling of the variant's tag, the one written for a tag that names another variant
    /// first.
    pub names: &'static [&'static str],
    /// Whether a payload without the tag member is this variant.
    pub absent: bool,
    /// Whether a payload whose tag is `null` is this variant.
    pub null: bool,
}

/// Serialize a carried-tag variant whose own tag member may keep its spelling.
///
/// Like [`serialize_carried`], the wire names the arm the caller chose.
/// It differs in what it keeps: a tag the payload spells as one of this variant's names, or
/// leaves out or sets to `null` where that names this variant, is written as the payload has
/// it, because rewriting an alias or filling in an absent tag changes what was sent.
/// Any other tag is written as the first name, in the payload's own position, or after its
/// other members when the payload has none.
pub fn serialize_carried_as<T, S>(
    value: &T,
    tag: &'static str,
    spellings: &'static Spellings,
    serializer: S,
) -> Result<S::Ok, S::Error>
where
    T: serde::Serialize,
    S: serde::Serializer,
{
    value.serialize(TagInjector {
        inner: serializer,
        tag,
        written: Written::Kept(spellings),
    })
}

/// How a [`TagInjector`] writes the tag.
#[derive(Clone, Copy)]
enum Written<'a> {
    /// First, with this value, whatever the payload holds.
    First(&'a str),
    /// Where the payload has it, kept when it names this variant.
    Kept(&'static Spellings),
}

/// A serializer that writes one payload as a map with its tag entry rewritten.
///
/// With [`Written::First`] the tag goes out first with the variant's value; the payload's own
/// entry for that key — set, unset, or stale — is dropped.
/// With [`Written::Kept`] the payload's own entry is written in its place, as the payload has it
/// where that names the variant and as the first name otherwise.
/// Forwarding field by field is what keeps the payload's values the serializer's own problem: a
/// detour through `serde_json::Value` turned a non-finite float into `null` where direct
/// serialization errors, and re-spelled every number through `Value`'s model, which under
/// `arbitrary_precision` is not the identity.
struct TagInjector<'a, S> {
    inner: S,
    tag: &'static str,
    written: Written<'a>,
}

/// The map underway, with the tag already written or still to settle.
struct TaggedMap<M> {
    inner: M,
    tag: &'static str,
    /// What to do with the payload's own tag entry.
    entry: TagEntry,
    /// Set between a key that matched the tag and its value.
    at_tag_value: bool,
}

/// What a [`TaggedMap`] does with the payload's own tag entry.
enum TagEntry {
    /// Drop it, because the tag was written first.
    Dropped,
    /// Keep it when it names this variant, and know whether it has been seen.
    Kept {
        spellings: &'static Spellings,
        seen: bool,
    },
}

impl<M: serde::ser::SerializeMap> TaggedMap<M> {
    /// Write the payload's own tag value, or the first name in its place when it names another
    /// variant.
    fn write_kept_value<T: serde::Serialize + ?Sized>(
        &mut self,
        spellings: &'static Spellings,
        value: &T,
    ) -> Result<(), M::Error> {
        let keeps = value
            .serialize(TextProbe {
                names: spellings.names,
                null: spellings.null,
            })
            .unwrap_or(false);
        if keeps {
            return self.inner.serialize_value(value);
        }
        match spellings.names.first() {
            Some(name) => self.inner.serialize_value(name),
            None => Err(serde::ser::Error::custom(
                "a carried tag has no name to write",
            )),
        }
    }

    /// Finish the map, writing the first name when the payload had no tag and leaving it out
    /// names another variant.
    fn finish(mut self) -> Result<M::Ok, M::Error> {
        // The payload had no tag, and leaving it out names another variant
        if let TagEntry::Kept {
            spellings,
            seen: false,
        } = self.entry
            && !spellings.absent
        {
            let Some(name) = spellings.names.first() else {
                return Err(serde::ser::Error::custom(
                    "a carried tag has no name to write",
                ));
            };
            self.inner.serialize_entry(self.tag, name)?;
        }
        self.inner.end()
    }

    /// Mark the payload's own tag entry seen, refusing a second one, which would put the tag on
    /// the wire twice where the decoder refuses it.
    fn see_kept(seen: &mut bool) -> Result<(), M::Error> {
        if std::mem::replace(seen, true) {
            return Err(serde::ser::Error::custom(
                "the payload writes its tag member twice",
            ));
        }
        Ok(())
    }
}

impl<S: serde::Serializer> serde::Serializer for TagInjector<'_, S> {
    type Ok = S::Ok;
    type Error = S::Error;
    type SerializeSeq = serde::ser::Impossible<S::Ok, S::Error>;
    type SerializeTuple = serde::ser::Impossible<S::Ok, S::Error>;
    type SerializeTupleStruct = serde::ser::Impossible<S::Ok, S::Error>;
    type SerializeTupleVariant = serde::ser::Impossible<S::Ok, S::Error>;
    type SerializeMap = TaggedMap<S::SerializeMap>;
    type SerializeStruct = TaggedMap<S::SerializeMap>;
    type SerializeStructVariant = serde::ser::Impossible<S::Ok, S::Error>;

    fn serialize_map(self, _len: Option<usize>) -> Result<Self::SerializeMap, Self::Error> {
        // No length hint on purpose: dropping the payload's tag entry and adding this one can
        // move the count in either direction, and a self-describing format never needs it.
        let mut inner = self.inner.serialize_map(None)?;
        let entry = match self.written {
            Written::First(variant) => {
                serde::ser::SerializeMap::serialize_entry(&mut inner, self.tag, variant)?;
                TagEntry::Dropped
            }
            Written::Kept(spellings) => TagEntry::Kept {
                spellings,
                seen: false,
            },
        };
        Ok(TaggedMap {
            inner,
            tag: self.tag,
            entry,
            at_tag_value: false,
        })
    }

    fn serialize_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStruct, Self::Error> {
        self.serialize_map(None)
    }

    fn serialize_newtype_struct<T: serde::Serialize + ?Sized>(
        self,
        _name: &'static str,
        value: &T,
    ) -> Result<Self::Ok, Self::Error> {
        value.serialize(self)
    }

    fn serialize_some<T: serde::Serialize + ?Sized>(
        self,
        value: &T,
    ) -> Result<Self::Ok, Self::Error> {
        value.serialize(self)
    }

    fn is_human_readable(&self) -> bool {
        self.inner.is_human_readable()
    }

    // Everything below is unreachable through the generator — `refuse_outright` admits only
    // struct payloads into a carried-tag union — and refuses out loud rather than writing a
    // tagless value if that ever stopped being true.
    fn serialize_bool(self, _value: bool) -> Result<Self::Ok, Self::Error> {
        Err(not_an_object())
    }
    fn serialize_i8(self, _value: i8) -> Result<Self::Ok, Self::Error> {
        Err(not_an_object())
    }
    fn serialize_i16(self, _value: i16) -> Result<Self::Ok, Self::Error> {
        Err(not_an_object())
    }
    fn serialize_i32(self, _value: i32) -> Result<Self::Ok, Self::Error> {
        Err(not_an_object())
    }
    fn serialize_i64(self, _value: i64) -> Result<Self::Ok, Self::Error> {
        Err(not_an_object())
    }
    fn serialize_u8(self, _value: u8) -> Result<Self::Ok, Self::Error> {
        Err(not_an_object())
    }
    fn serialize_u16(self, _value: u16) -> Result<Self::Ok, Self::Error> {
        Err(not_an_object())
    }
    fn serialize_u32(self, _value: u32) -> Result<Self::Ok, Self::Error> {
        Err(not_an_object())
    }
    fn serialize_u64(self, _value: u64) -> Result<Self::Ok, Self::Error> {
        Err(not_an_object())
    }
    fn serialize_f32(self, _value: f32) -> Result<Self::Ok, Self::Error> {
        Err(not_an_object())
    }
    fn serialize_f64(self, _value: f64) -> Result<Self::Ok, Self::Error> {
        Err(not_an_object())
    }
    fn serialize_char(self, _value: char) -> Result<Self::Ok, Self::Error> {
        Err(not_an_object())
    }
    fn serialize_str(self, _value: &str) -> Result<Self::Ok, Self::Error> {
        Err(not_an_object())
    }
    fn serialize_bytes(self, _value: &[u8]) -> Result<Self::Ok, Self::Error> {
        Err(not_an_object())
    }
    fn serialize_none(self) -> Result<Self::Ok, Self::Error> {
        Err(not_an_object())
    }
    fn serialize_unit(self) -> Result<Self::Ok, Self::Error> {
        Err(not_an_object())
    }
    fn serialize_unit_struct(self, _name: &'static str) -> Result<Self::Ok, Self::Error> {
        Err(not_an_object())
    }
    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _index: u32,
        _variant: &'static str,
    ) -> Result<Self::Ok, Self::Error> {
        Err(not_an_object())
    }
    fn serialize_newtype_variant<T: serde::Serialize + ?Sized>(
        self,
        _name: &'static str,
        _index: u32,
        _variant: &'static str,
        _value: &T,
    ) -> Result<Self::Ok, Self::Error> {
        Err(not_an_object())
    }
    fn serialize_seq(self, _len: Option<usize>) -> Result<Self::SerializeSeq, Self::Error> {
        Err(not_an_object())
    }
    fn serialize_tuple(self, _len: usize) -> Result<Self::SerializeTuple, Self::Error> {
        Err(not_an_object())
    }
    fn serialize_tuple_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleStruct, Self::Error> {
        Err(not_an_object())
    }
    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleVariant, Self::Error> {
        Err(not_an_object())
    }
    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStructVariant, Self::Error> {
        Err(not_an_object())
    }
}

fn not_an_object<E: serde::ser::Error>() -> E {
    E::custom("a carried-tag payload must serialize as an object")
}

impl<M: serde::ser::SerializeMap> serde::ser::SerializeStruct for TaggedMap<M> {
    type Ok = M::Ok;
    type Error = M::Error;

    fn serialize_field<T: serde::Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), Self::Error> {
        if key != self.tag {
            return self.inner.serialize_entry(key, value);
        }
        match &mut self.entry {
            // Written first already
            TagEntry::Dropped => Ok(()),
            // Written here, as the payload has it or as the first name
            TagEntry::Kept { spellings, seen } => {
                let spellings = *spellings;
                Self::see_kept(seen)?;
                self.inner.serialize_key(key)?;
                self.write_kept_value(spellings, value)
            }
        }
    }

    fn end(self) -> Result<Self::Ok, Self::Error> {
        self.finish()
    }
}

impl<M: serde::ser::SerializeMap> serde::ser::SerializeMap for TaggedMap<M> {
    type Ok = M::Ok;
    type Error = M::Error;

    fn serialize_key<T: serde::Serialize + ?Sized>(&mut self, key: &T) -> Result<(), Self::Error> {
        // A payload with a captured or flattened member serializes as a map, so the key is a
        // value rather than a `&'static str`; the probe answers whether it spells the tag
        // without committing anything to the inner serializer.
        let names = std::slice::from_ref(&self.tag);
        if !key
            .serialize(TextProbe { names, null: false })
            .unwrap_or(false)
        {
            return self.inner.serialize_key(key);
        }
        self.at_tag_value = true;
        match &mut self.entry {
            // Written first already, so the key and its value are skipped
            TagEntry::Dropped => Ok(()),
            // Written here, so the key goes out now and the value is settled next
            TagEntry::Kept { seen, .. } => {
                Self::see_kept(seen)?;
                self.inner.serialize_key(key)
            }
        }
    }

    fn serialize_value<T: serde::Serialize + ?Sized>(
        &mut self,
        value: &T,
    ) -> Result<(), Self::Error> {
        if !std::mem::take(&mut self.at_tag_value) {
            return self.inner.serialize_value(value);
        }
        match self.entry {
            TagEntry::Dropped => Ok(()),
            TagEntry::Kept { spellings, .. } => self.write_kept_value(spellings, value),
        }
    }

    fn end(self) -> Result<Self::Ok, Self::Error> {
        self.finish()
    }
}

/// Write a flattened member's entries into the map a struct is writing.
///
/// The member is the union declared beside the struct's own members, and every variant of it is an
/// object, so its entries sit among the struct's the way the derive's `flatten` writes them.
/// An entry whose key a declared member writes is left out, which is the rule the capture map
/// follows too: the declared member is the type's statement about that key, and writing both
/// would put the same key on the wire twice.
pub(crate) fn serialize_flattened<M, T>(
    value: &T,
    map: &mut M,
    declared: &'static [&'static str],
) -> Result<(), M::Error>
where
    M: serde::ser::SerializeMap,
    T: serde::Serialize + ?Sized,
{
    value.serialize(Flattened { map, declared })
}

/// Serializes one value as entries of a map underway, which only an object can be.
struct Flattened<'a, M> {
    map: &'a mut M,
    declared: &'static [&'static str],
}

/// The entries of one flattened object, written into the map underway and never ending it.
struct FlattenedMap<'a, M> {
    map: &'a mut M,
    declared: &'static [&'static str],
    /// Set between a key a declared member writes and its value, which is left out with it.
    skipping: bool,
}

impl<'a, M: serde::ser::SerializeMap> serde::Serializer for Flattened<'a, M> {
    type Ok = ();
    type Error = M::Error;
    type SerializeSeq = serde::ser::Impossible<(), M::Error>;
    type SerializeTuple = serde::ser::Impossible<(), M::Error>;
    type SerializeTupleStruct = serde::ser::Impossible<(), M::Error>;
    type SerializeTupleVariant = serde::ser::Impossible<(), M::Error>;
    type SerializeMap = FlattenedMap<'a, M>;
    type SerializeStruct = FlattenedMap<'a, M>;
    type SerializeStructVariant = serde::ser::Impossible<(), M::Error>;

    fn serialize_map(self, _len: Option<usize>) -> Result<Self::SerializeMap, Self::Error> {
        Ok(FlattenedMap {
            map: self.map,
            declared: self.declared,
            skipping: false,
        })
    }

    fn serialize_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStruct, Self::Error> {
        self.serialize_map(None)
    }

    fn serialize_newtype_struct<T: serde::Serialize + ?Sized>(
        self,
        _name: &'static str,
        value: &T,
    ) -> Result<Self::Ok, Self::Error> {
        value.serialize(self)
    }

    fn serialize_some<T: serde::Serialize + ?Sized>(
        self,
        value: &T,
    ) -> Result<Self::Ok, Self::Error> {
        value.serialize(self)
    }

    /// A keyed union's variant is an object with one member, its key, holding its payload.
    fn serialize_newtype_variant<T: serde::Serialize + ?Sized>(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<Self::Ok, Self::Error> {
        if self.declared.contains(&variant) {
            return Ok(());
        }
        self.map.serialize_entry(variant, value)
    }

    // Everything below is a value that is not an object, which the generator never flattens:
    // every branch of a flattened union is an object, and its fallback holds the object it read.
    // A fallback built by hand around anything else is refused out loud rather than dropped.
    fn serialize_bool(self, _value: bool) -> Result<Self::Ok, Self::Error> {
        Err(not_flattenable())
    }
    fn serialize_i8(self, _value: i8) -> Result<Self::Ok, Self::Error> {
        Err(not_flattenable())
    }
    fn serialize_i16(self, _value: i16) -> Result<Self::Ok, Self::Error> {
        Err(not_flattenable())
    }
    fn serialize_i32(self, _value: i32) -> Result<Self::Ok, Self::Error> {
        Err(not_flattenable())
    }
    fn serialize_i64(self, _value: i64) -> Result<Self::Ok, Self::Error> {
        Err(not_flattenable())
    }
    fn serialize_u8(self, _value: u8) -> Result<Self::Ok, Self::Error> {
        Err(not_flattenable())
    }
    fn serialize_u16(self, _value: u16) -> Result<Self::Ok, Self::Error> {
        Err(not_flattenable())
    }
    fn serialize_u32(self, _value: u32) -> Result<Self::Ok, Self::Error> {
        Err(not_flattenable())
    }
    fn serialize_u64(self, _value: u64) -> Result<Self::Ok, Self::Error> {
        Err(not_flattenable())
    }
    fn serialize_f32(self, _value: f32) -> Result<Self::Ok, Self::Error> {
        Err(not_flattenable())
    }
    fn serialize_f64(self, _value: f64) -> Result<Self::Ok, Self::Error> {
        Err(not_flattenable())
    }
    fn serialize_char(self, _value: char) -> Result<Self::Ok, Self::Error> {
        Err(not_flattenable())
    }
    fn serialize_str(self, _value: &str) -> Result<Self::Ok, Self::Error> {
        Err(not_flattenable())
    }
    fn serialize_bytes(self, _value: &[u8]) -> Result<Self::Ok, Self::Error> {
        Err(not_flattenable())
    }
    fn serialize_none(self) -> Result<Self::Ok, Self::Error> {
        Err(not_flattenable())
    }
    fn serialize_unit(self) -> Result<Self::Ok, Self::Error> {
        Err(not_flattenable())
    }
    fn serialize_unit_struct(self, _name: &'static str) -> Result<Self::Ok, Self::Error> {
        Err(not_flattenable())
    }
    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _index: u32,
        _variant: &'static str,
    ) -> Result<Self::Ok, Self::Error> {
        Err(not_flattenable())
    }
    fn serialize_seq(self, _len: Option<usize>) -> Result<Self::SerializeSeq, Self::Error> {
        Err(not_flattenable())
    }
    fn serialize_tuple(self, _len: usize) -> Result<Self::SerializeTuple, Self::Error> {
        Err(not_flattenable())
    }
    fn serialize_tuple_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleStruct, Self::Error> {
        Err(not_flattenable())
    }
    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleVariant, Self::Error> {
        Err(not_flattenable())
    }
    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStructVariant, Self::Error> {
        Err(not_flattenable())
    }
}

fn not_flattenable<E: serde::ser::Error>() -> E {
    E::custom("a flattened member must serialize as an object")
}

impl<M: serde::ser::SerializeMap> serde::ser::SerializeMap for FlattenedMap<'_, M> {
    type Ok = ();
    type Error = M::Error;

    fn serialize_key<T: serde::Serialize + ?Sized>(&mut self, key: &T) -> Result<(), Self::Error> {
        self.skipping = key
            .serialize(TextProbe {
                names: self.declared,
                null: false,
            })
            .unwrap_or(false);
        if self.skipping {
            return Ok(());
        }
        self.map.serialize_key(key)
    }

    fn serialize_value<T: serde::Serialize + ?Sized>(
        &mut self,
        value: &T,
    ) -> Result<(), Self::Error> {
        if std::mem::replace(&mut self.skipping, false) {
            return Ok(());
        }
        self.map.serialize_value(value)
    }

    fn end(self) -> Result<(), Self::Error> {
        Ok(())
    }
}

impl<M: serde::ser::SerializeMap> serde::ser::SerializeStruct for FlattenedMap<'_, M> {
    type Ok = ();
    type Error = M::Error;

    fn serialize_field<T: serde::Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), Self::Error> {
        if self.declared.contains(&key) {
            return Ok(());
        }
        self.map.serialize_entry(key, value)
    }

    fn end(self) -> Result<(), Self::Error> {
        Ok(())
    }
}

/// Answers whether a value serializes as exactly one of `names`, or as `null` where `null` is set.
///
/// Read for a map's keys, to find the tag among them, and for a kept tag's value.
/// Every compound value answers no at once, so probing a value instantiates its `Serialize` one
/// level deep and no further.
struct TextProbe<'a> {
    names: &'a [&'a str],
    null: bool,
}

#[derive(Debug)]
struct NotText;

impl fmt::Display for NotText {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("not a text key")
    }
}

// The derive would make a types crate that ships this file and has no error type of its own
// declare `thiserror` for this one.
// ast-grep-ignore: prefer-thiserror
impl std::error::Error for NotText {}

impl serde::ser::Error for NotText {
    fn custom<T: fmt::Display>(_message: T) -> Self {
        Self
    }
}

impl serde::Serializer for TextProbe<'_> {
    type Ok = bool;
    type Error = NotText;
    type SerializeSeq = serde::ser::Impossible<bool, NotText>;
    type SerializeTuple = serde::ser::Impossible<bool, NotText>;
    type SerializeTupleStruct = serde::ser::Impossible<bool, NotText>;
    type SerializeTupleVariant = serde::ser::Impossible<bool, NotText>;
    type SerializeMap = serde::ser::Impossible<bool, NotText>;
    type SerializeStruct = serde::ser::Impossible<bool, NotText>;
    type SerializeStructVariant = serde::ser::Impossible<bool, NotText>;

    fn serialize_str(self, value: &str) -> Result<bool, NotText> {
        Ok(self.names.contains(&value))
    }

    fn serialize_char(self, value: char) -> Result<bool, NotText> {
        let mut buffer = [0u8; 4];
        let text: &str = value.encode_utf8(&mut buffer);
        Ok(self.names.contains(&text))
    }

    fn serialize_none(self) -> Result<bool, NotText> {
        Ok(self.null)
    }

    fn serialize_unit(self) -> Result<bool, NotText> {
        Ok(self.null)
    }

    fn serialize_some<T: serde::Serialize + ?Sized>(self, value: &T) -> Result<bool, NotText> {
        value.serialize(self)
    }

    fn serialize_newtype_struct<T: serde::Serialize + ?Sized>(
        self,
        _name: &'static str,
        value: &T,
    ) -> Result<bool, NotText> {
        value.serialize(self)
    }

    fn serialize_bool(self, _value: bool) -> Result<bool, NotText> {
        Err(NotText)
    }
    fn serialize_i8(self, _value: i8) -> Result<bool, NotText> {
        Err(NotText)
    }
    fn serialize_i16(self, _value: i16) -> Result<bool, NotText> {
        Err(NotText)
    }
    fn serialize_i32(self, _value: i32) -> Result<bool, NotText> {
        Err(NotText)
    }
    fn serialize_i64(self, _value: i64) -> Result<bool, NotText> {
        Err(NotText)
    }
    fn serialize_u8(self, _value: u8) -> Result<bool, NotText> {
        Err(NotText)
    }
    fn serialize_u16(self, _value: u16) -> Result<bool, NotText> {
        Err(NotText)
    }
    fn serialize_u32(self, _value: u32) -> Result<bool, NotText> {
        Err(NotText)
    }
    fn serialize_u64(self, _value: u64) -> Result<bool, NotText> {
        Err(NotText)
    }
    fn serialize_f32(self, _value: f32) -> Result<bool, NotText> {
        Err(NotText)
    }
    fn serialize_f64(self, _value: f64) -> Result<bool, NotText> {
        Err(NotText)
    }
    fn serialize_bytes(self, _value: &[u8]) -> Result<bool, NotText> {
        Err(NotText)
    }
    fn serialize_unit_struct(self, _name: &'static str) -> Result<bool, NotText> {
        Err(NotText)
    }
    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _index: u32,
        _variant: &'static str,
    ) -> Result<bool, NotText> {
        Err(NotText)
    }
    fn serialize_newtype_variant<T: serde::Serialize + ?Sized>(
        self,
        _name: &'static str,
        _index: u32,
        _variant: &'static str,
        _value: &T,
    ) -> Result<bool, NotText> {
        Err(NotText)
    }
    fn serialize_seq(self, _len: Option<usize>) -> Result<Self::SerializeSeq, NotText> {
        Err(NotText)
    }
    fn serialize_tuple(self, _len: usize) -> Result<Self::SerializeTuple, NotText> {
        Err(NotText)
    }
    fn serialize_tuple_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleStruct, NotText> {
        Err(NotText)
    }
    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleVariant, NotText> {
        Err(NotText)
    }
    fn serialize_map(self, _len: Option<usize>) -> Result<Self::SerializeMap, NotText> {
        Err(NotText)
    }
    fn serialize_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStruct, NotText> {
        Err(NotText)
    }
    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStructVariant, NotText> {
        Err(NotText)
    }
}

#[cfg(test)]
mod tests {
    use color_eyre::eyre::{self, OptionExt as _};

    /// A value read the way a `uuid` codec reads one: a string, or its compact form as a sequence
    /// of numbers, through `deserialize_str`.
    #[derive(Debug, PartialEq)]
    struct Codec(String);

    impl<'de> serde::Deserialize<'de> for Codec {
        fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            struct Either;
            impl<'de> serde::de::Visitor<'de> for Either {
                type Value = Codec;
                fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                    formatter.write_str("a string or a sequence")
                }
                fn visit_str<E>(self, value: &str) -> Result<Codec, E> {
                    Ok(Codec(value.to_owned()))
                }
                fn visit_seq<A: serde::de::SeqAccess<'de>>(
                    self,
                    mut seq: A,
                ) -> Result<Codec, A::Error> {
                    while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {}
                    Ok(Codec("sequence".to_owned()))
                }
            }
            deserializer.deserialize_str(Either)
        }
    }

    /// A buffered value replayed for a string is read only if it is one, as `serde_json` reads it,
    /// so a codec that also reads a sequence cannot take a list meant for a later branch.
    #[test_util::test]
    fn a_replayed_string_is_only_ever_a_string() {
        let replay = |content: super::Content<'static>| {
            serde::Deserialize::deserialize(super::ContentDeserializer::<serde_json::Error>::new(
                content,
            ))
        };
        let read: Codec = replay(super::Content::String("abc".to_owned()))?;
        assert_eq!(read, Codec("abc".to_owned()));
        let sequence = super::Content::Seq(vec![super::Content::U64(1), super::Content::U64(2)]);
        assert!(replay(sequence).map(|_: Codec| ()).is_err());
        // The same answer the format gives.
        assert!(serde_json::from_str::<Codec>("[1, 2]").is_err());
    }

    /// A struct beside a flattened union, written the way the renderer writes one: its own
    /// members as entries, then the union's into the same map.
    struct Image<U> {
        detail: &'static str,
        source: U,
    }

    impl<U: serde::Serialize> serde::Serialize for Image<U> {
        fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            use serde::ser::SerializeMap as _;
            const DECLARED: &[&str] = &["detail"];
            let mut state = serializer.serialize_map(None)?;
            state.serialize_entry("detail", self.detail)?;
            super::serialize_flattened(&self.source, &mut state, DECLARED)?;
            state.end()
        }
    }

    /// Every way a union writes an object lands among the struct's members, and a key the struct
    /// declares is written once, by the struct.
    #[test_util::test]
    fn a_flattened_union_writes_its_members_beside_the_structs() {
        #[derive(serde::Serialize)]
        struct Url {
            url: &'static str,
        }
        #[derive(serde::Serialize)]
        #[serde(untagged)]
        enum Untagged {
            Url(Url),
        }
        #[derive(serde::Serialize)]
        #[serde(tag = "kind")]
        enum Tagged {
            #[serde(rename = "url")]
            Url(Url),
        }
        #[derive(serde::Serialize)]
        enum Keyed {
            #[serde(rename = "fileId")]
            FileId(&'static str),
        }
        let untagged = Image {
            detail: "high",
            source: Untagged::Url(Url { url: "u" }),
        };
        assert_eq!(
            serde_json::to_string(&untagged)?,
            r#"{"detail":"high","url":"u"}"#
        );
        let tagged = Image {
            detail: "high",
            source: Tagged::Url(Url { url: "u" }),
        };
        assert_eq!(
            serde_json::to_string(&tagged)?,
            r#"{"detail":"high","kind":"url","url":"u"}"#
        );
        let keyed = Image {
            detail: "high",
            source: Keyed::FileId("f"),
        };
        assert_eq!(
            serde_json::to_string(&keyed)?,
            r#"{"detail":"high","fileId":"f"}"#
        );
        // A fallback holding the object it read writes it back, less what the struct declares.
        let fallback = Image {
            detail: "high",
            source: serde_json::json!({"detail": "stale", "path": "/a"}),
        };
        assert_eq!(
            serde_json::to_string(&fallback)?,
            r#"{"detail":"high","path":"/a"}"#
        );
        // Anything that is not an object has no members to sit beside the struct's.
        let scalar = Image {
            detail: "high",
            source: 3,
        };
        assert!(serde_json::to_string(&scalar).is_err());
    }

    #[test]
    fn a_carried_tag_is_written_whatever_the_payload_holds() {
        #[derive(serde::Serialize)]
        struct Payment {
            kind: Option<String>,
            amount: u32,
        }
        // Unset in the payload: the variant's value is inserted.
        let unset = Payment {
            kind: None,
            amount: 5,
        };
        let written =
            super::serialize_carried(&unset, "kind", "card", serde_json::value::Serializer)
                .unwrap_or(serde_json::Value::Null);
        assert_eq!(
            written.get("kind").and_then(serde_json::Value::as_str),
            Some("card")
        );
        assert_eq!(
            written.get("amount").and_then(serde_json::Value::as_u64),
            Some(5)
        );
        // Stale in the payload: the variant's value wins, because the variant chose the arm.
        let stale = Payment {
            kind: Some("cash".to_owned()),
            amount: 7,
        };
        let written =
            super::serialize_carried(&stale, "kind", "card", serde_json::value::Serializer)
                .unwrap_or(serde_json::Value::Null);
        assert_eq!(
            written.get("kind").and_then(serde_json::Value::as_str),
            Some("card")
        );
    }

    #[test]
    fn a_flattened_payload_serializes_as_a_map_and_still_carries_its_tag() {
        // A payload with a captured member serializes through `serialize_map`, where keys are
        // values rather than static strings; the tag has to win there too.
        #[derive(serde::Serialize)]
        struct Card {
            kind: Option<String>,
            #[serde(flatten)]
            extra: std::collections::BTreeMap<String, serde_json::Value>,
        }
        let payload = Card {
            kind: Some("stale".to_owned()),
            extra: [("note".to_owned(), serde_json::json!("kept"))]
                .into_iter()
                .collect(),
        };
        let written =
            super::serialize_carried(&payload, "kind", "card", serde_json::value::Serializer)
                .unwrap_or(serde_json::Value::Null);
        assert_eq!(
            written.get("kind").and_then(serde_json::Value::as_str),
            Some("card")
        );
        assert_eq!(
            written.get("note").and_then(serde_json::Value::as_str),
            Some("kept")
        );
    }

    /// A variant named several ways keeps the spelling its payload has where that names it, and
    /// otherwise writes its first name, as `serialize_carried` would.
    #[test]
    fn a_kept_tag_is_written_as_the_payload_has_it_when_it_names_the_variant() {
        #[derive(serde::Serialize)]
        struct Search {
            #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
            kind: Option<String>,
            name: &'static str,
        }
        static SEARCH: super::Spellings = super::Spellings {
            names: &["search_20251119", "search"],
            absent: false,
            null: false,
        };
        static CUSTOM: super::Spellings = super::Spellings {
            names: &["custom"],
            absent: true,
            null: true,
        };
        let write = |kind: Option<&str>, spellings: &'static super::Spellings| {
            let payload = Search {
                kind: kind.map(str::to_owned),
                name: "web",
            };
            super::serialize_carried_as(&payload, "type", spellings, serde_json::value::Serializer)
                .unwrap_or(serde_json::Value::Null)
        };

        // An alias names the variant, so it is kept rather than rewritten to the dated name.
        assert_eq!(
            write(Some("search"), &SEARCH),
            serde_json::json!({"type": "search", "name": "web"})
        );
        // Another variant's name, and a missing tag where that names another variant, are
        // written as the first name, so the wire still names the arm the caller chose.
        assert_eq!(
            write(Some("bash"), &SEARCH),
            serde_json::json!({"type": "search_20251119", "name": "web"})
        );
        assert_eq!(
            write(None, &SEARCH),
            serde_json::json!({"name": "web", "type": "search_20251119"})
        );
        // A missing tag where that names this variant stays missing.
        assert_eq!(write(None, &CUSTOM), serde_json::json!({"name": "web"}));
    }

    /// A `null` tag is kept only by the variant a `null` tag names.
    #[test]
    fn a_kept_null_tag_is_written_only_where_null_names_the_variant() {
        #[derive(serde::Serialize)]
        struct Tool {
            #[serde(rename = "type")]
            kind: Option<String>,
        }
        static NULLABLE: super::Spellings = super::Spellings {
            names: &["custom"],
            absent: false,
            null: true,
        };
        static NOT_NULLABLE: super::Spellings = super::Spellings {
            names: &["custom"],
            absent: true,
            null: false,
        };
        let write = |null: &'static super::Spellings| {
            super::serialize_carried_as(
                &Tool { kind: None },
                "type",
                null,
                serde_json::value::Serializer,
            )
            .unwrap_or(serde_json::Value::Bool(false))
        };
        assert_eq!(write(&NULLABLE), serde_json::json!({"type": null}));
        assert_eq!(write(&NOT_NULLABLE), serde_json::json!({"type": "custom"}));
    }

    /// A payload with a captured member serializes as a map, where the tag arrives as a key and
    /// a value in two calls, and is kept or replaced the same way.
    #[test]
    fn a_kept_tag_in_a_flattened_payload_is_settled_the_same_way() {
        #[derive(serde::Serialize)]
        struct Search {
            #[serde(rename = "type")]
            kind: String,
            #[serde(flatten)]
            extra: std::collections::BTreeMap<String, serde_json::Value>,
        }
        static SEARCH: super::Spellings = super::Spellings {
            names: &["search_20251119", "search"],
            absent: false,
            null: false,
        };
        let write = |kind: &str| {
            let payload = Search {
                kind: kind.to_owned(),
                extra: [("note".to_owned(), serde_json::json!("kept"))]
                    .into_iter()
                    .collect(),
            };
            super::serialize_carried_as(&payload, "type", &SEARCH, serde_json::value::Serializer)
                .unwrap_or(serde_json::Value::Null)
        };
        assert_eq!(
            write("search"),
            serde_json::json!({"type": "search", "note": "kept"})
        );
        assert_eq!(
            write("stale"),
            serde_json::json!({"type": "search_20251119", "note": "kept"})
        );
    }

    /// A kept tag that the payload writes twice, once as its field and once in its capture map,
    /// is refused rather than written twice, which the union's decoder would refuse to read back.
    #[test]
    fn a_kept_tag_written_twice_is_refused() {
        #[derive(serde::Serialize)]
        struct Search {
            #[serde(rename = "type")]
            kind: String,
            #[serde(flatten)]
            extra: std::collections::BTreeMap<String, serde_json::Value>,
        }
        static SEARCH: super::Spellings = super::Spellings {
            names: &["search_20251119", "search"],
            absent: false,
            null: false,
        };
        let payload = Search {
            kind: "search".to_owned(),
            extra: [("type".to_owned(), serde_json::json!("search"))]
                .into_iter()
                .collect(),
        };
        // Written as text, where a map would quietly keep one of two duplicate keys.
        let mut written = Vec::new();
        let result = super::serialize_carried_as(
            &payload,
            "type",
            &SEARCH,
            &mut serde_json::Serializer::new(&mut written),
        );
        assert!(
            result.is_err(),
            "wrote {}",
            String::from_utf8_lossy(&written)
        );
    }

    /// This workspace builds with `serde_json/arbitrary_precision` on, so the test fails the
    /// moment the token handling regresses: under the feature, `1.5` arrives through
    /// `deserialize_any` as a one-entry map keyed `$serde_json::private::Number`, and an
    /// unconverted capture replays it into `f64::deserialize` as "invalid type: map".
    #[test_util::test]
    fn a_float_survives_the_buffered_path_under_arbitrary_precision() {
        let captured: Content =
            serde_json::from_str(r#"{"amount": 1.5, "count": 3, "big": 18446744073709551615}"#)?;
        let Content::Map(members) = captured else {
            eyre::bail!("a JSON object captures as a map");
        };
        let read = |wanted: &str| {
            members
                .iter()
                .find(|(key, _)| {
                    matches!(key, Content::Str(text) if *text == wanted)
                        || matches!(key, Content::String(text) if text == wanted)
                })
                .map(|(_, value)| value.clone())
                .ok_or_eyre("the member exists")
        };
        let amount = f64::deserialize(ContentDeserializer::<serde_json::Error>::new(read(
            "amount",
        )?))?;
        assert!((amount - 1.5).abs() < f64::EPSILON);
        let count = u64::deserialize(ContentDeserializer::<serde_json::Error>::new(read(
            "count",
        )?))?;
        assert_eq!(count, 3);
        let big = u64::deserialize(ContentDeserializer::<serde_json::Error>::new(read("big")?))?;
        assert_eq!(big, u64::MAX);
    }

    /// A number neither a 64-bit integer nor a float holds keeps its digits through the buffer:
    /// arbitrary JSON reads it as written, a 128-bit integer reads it exactly, and a float still
    /// reads it as a float.
    /// Without `arbitrary_precision`, `serde_json` hands such a number over as a float itself.
    #[cfg(feature = "exact-numbers")]
    #[test_util::test]
    fn a_number_keeps_its_digits_through_the_buffered_path_under_arbitrary_precision() {
        #[derive(Debug, PartialEq, Deserialize)]
        #[serde(untagged)]
        enum Amount {
            Numeric(f64),
            Other(serde_json::Value),
        }

        let replay =
            |json: &'static str| -> eyre::Result<ContentDeserializer<'static, serde_json::Error>> {
                let captured: Content<'static> = serde_json::from_str(json)?;
                Ok(ContentDeserializer::new(captured))
            };
        for written in [
            "12345678901234567890123",
            "0.12345678901234567890",
            "-340282366920938463463374607431768211455",
        ] {
            let value = serde_json::Value::deserialize(replay(written)?)?;
            assert_eq!(value.to_string(), written);
        }
        assert_eq!(
            u128::deserialize(replay("12345678901234567890123")?)?,
            12_345_678_901_234_567_890_123
        );
        assert_eq!(
            i128::deserialize(replay("-12345678901234567890123")?)?,
            -12_345_678_901_234_567_890_123
        );
        // A number a float holds stays a float, which serde's own untagged buffering reads as
        // one.
        assert_eq!(Amount::deserialize(replay("1.5")?)?, Amount::Numeric(1.5));
        assert_eq!(
            Amount::deserialize(replay("19.90")?)?,
            Amount::Numeric(19.9)
        );
        let float = f64::deserialize(replay("1.10")?)?;
        assert!((float - 1.1).abs() < f64::EPSILON);
        assert!(u64::deserialize(replay("1.10")?).is_err());
    }

    use super::{Content, ContentDeserializer};
    use std::fmt;

    use serde::de::{MapAccess, Visitor};
    use serde::{Deserialize, Deserializer};

    #[derive(Debug)]
    struct FirstMember;

    impl<'de> Deserialize<'de> for FirstMember {
        fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
        where
            D: Deserializer<'de>,
        {
            deserializer.deserialize_map(FirstMemberVisitor)
        }
    }

    struct FirstMemberVisitor;

    impl<'de> Visitor<'de> for FirstMemberVisitor {
        type Value = FirstMember;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a map with at least one member")
        }

        fn visit_map<A>(self, mut access: A) -> Result<Self::Value, A::Error>
        where
            A: MapAccess<'de>,
        {
            let _: Option<(String, u64)> = access.next_entry()?;
            Ok(FirstMember)
        }
    }

    /// Replaying a buffered sequence into a fixed-arity target must reject the extra elements.
    ///
    /// The trailing-element bug class, and the reason it is specific to *buffered* replay: when the
    /// format reads a tuple directly, the format itself notices the leftovers — `serde_json` answers
    /// a three-element array read as a pair with a trailing-characters error. Replay makes progeny
    /// the format, and a `SeqAccess` that stops after the arity it was asked for and never looks
    /// again drops what is left **silently**, which is the one failure mode this project forbids.
    /// serde's own `SeqDeserializer` exposes `end()` for exactly this and `deserialize_any` calls
    /// it; a visitor handed the access directly skips it.
    #[test]
    fn a_buffered_sequence_replayed_into_a_shorter_tuple_is_refused() {
        let content = Content::Seq(vec![Content::U64(1), Content::U64(2), Content::U64(3)]);
        let deserializer = ContentDeserializer::<serde::de::value::Error>::new(content);
        let read = <(u64, u64)>::deserialize(deserializer);
        assert!(read.is_err(), "read {read:?} instead of refusing the third");
    }

    #[test]
    fn a_buffered_sequence_replayed_into_a_shorter_array_is_refused() {
        let content = Content::Seq(vec![Content::U64(1), Content::U64(2), Content::U64(3)]);
        let deserializer = ContentDeserializer::<serde::de::value::Error>::new(content);
        let read = <[u64; 2]>::deserialize(deserializer);
        assert!(read.is_err(), "read {read:?} instead of refusing the third");
    }

    /// The arity it was promised still works, so the check above is not just a refusal.
    #[test]
    fn a_buffered_sequence_of_the_right_length_is_read() {
        let content = Content::Seq(vec![Content::U64(1), Content::U64(2)]);
        let deserializer = ContentDeserializer::<serde::de::value::Error>::new(content);
        assert_eq!(<(u64, u64)>::deserialize(deserializer), Ok((1, 2)));
    }

    #[test]
    fn a_buffered_map_cannot_silently_drop_members_a_visitor_did_not_read() {
        let direct = serde_json::from_str::<FirstMember>(r#"{"first":1,"second":2}"#);
        assert!(direct.is_err(), "the format itself accepted {direct:?}");

        let content = Content::Map(vec![
            (Content::String("first".to_owned()), Content::U64(1)),
            (Content::String("second".to_owned()), Content::U64(2)),
        ]);
        let deserializer = ContentDeserializer::<serde::de::value::Error>::new(content);
        let replayed = FirstMember::deserialize(deserializer);
        assert!(
            replayed.is_err(),
            "replay accepted {replayed:?} and silently dropped the second member"
        );
    }

    /// A keyed enum, written the way the generator writes one: `Serialize` is serde's derive, and
    /// `Deserialize` names the variant by the string or the one key.
    mod keyed {
        use color_eyre::eyre;
        use serde::{Deserialize, Deserializer};

        use super::super::{Content, keyed};

        #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
        struct Denied {
            rejection: String,
        }

        #[derive(Debug, PartialEq, serde::Serialize)]
        enum Decision {
            #[serde(rename = "approved")]
            Approved,
            #[serde(rename = "abort")]
            Abort,
            #[serde(rename = "denied")]
            Denied(Box<Denied>),
            #[serde(untagged)]
            Unknown(Box<serde_json::Value>),
        }

        impl<'de> Deserialize<'de> for Decision {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                const UNITS: &[&str] = &["approved", "abort"];
                const KEYS: &[&str] = &["denied"];
                let payload: Content<'de> = Deserialize::deserialize(deserializer)?;
                keyed(
                    payload,
                    UNITS,
                    KEYS,
                    |unit| {
                        Some(match unit {
                            0usize => Self::Approved,
                            _ => Self::Abort,
                        })
                    },
                    |_, payload| {
                        Deserialize::deserialize(payload).map(|value| Self::Denied(Box::new(value)))
                    },
                    |value| Self::Unknown(Box::new(value)),
                )
            }
        }

        /// The value a wire reads as, after checking it writes back byte for byte.
        fn round_trip(wire: &str) -> eyre::Result<Decision> {
            let decision: Decision = serde_json::from_str(wire)?;
            assert_eq!(serde_json::to_string(&decision)?, wire, "{decision:?}");
            Ok(decision)
        }

        #[test_util::test]
        fn a_string_or_one_key_names_the_variant() {
            assert_eq!(round_trip(r#""abort""#)?, Decision::Abort);
            assert_eq!(
                round_trip(r#"{"denied":{"rejection":"no"}}"#)?,
                Decision::Denied(Box::new(Denied {
                    rejection: "no".to_owned()
                }))
            );
        }

        /// Everything the description does not name, and a named payload its type refuses, is
        /// kept whole and written back as it arrived.
        #[test_util::test]
        fn anything_else_is_kept_whole() {
            for wire in [
                r#""later""#,
                r#"{"maybe":1}"#,
                r#"{"denied":{"rejection":"no"},"note":1}"#,
                r#"{"denied":7}"#,
                // An object naming a unit variant is not that variant.
                r#"{"approved":null}"#,
                "3",
            ] {
                assert!(
                    matches!(round_trip(wire)?, Decision::Unknown(_)),
                    "{wire} named a variant"
                );
            }
        }

        #[test_util::test]
        fn a_key_written_twice_is_refused() {
            let refused = serde_json::from_str::<Decision>(r#"{"denied":{},"denied":{}}"#);
            assert!(refused.is_err(), "{refused:?}");
        }
    }

    /// A carried-tag enum whose variants share a spelling, written the way the generator writes
    /// one: the variants listing the payload's spelling are tried in order, and a payload none of
    /// them reads is kept whole.
    mod shared {
        use super::super::{Content, dispatch};
        use serde::{Deserialize, Deserializer};

        #[derive(Debug, PartialEq, serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Choice {
            r#type: String,
            options: Vec<String>,
        }

        #[derive(Debug, PartialEq, serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Text {
            r#type: String,
            format: Option<String>,
        }

        #[derive(Debug, PartialEq, serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Number {
            r#type: String,
        }

        #[derive(Debug, PartialEq)]
        enum Field {
            Choice(Choice),
            Text(Text),
            Number(Number),
            Unknown(Box<serde_json::Value>),
        }

        impl<'de> Deserialize<'de> for Field {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                const TAG: &str = "type";
                const VARIANTS: &[&str] = &["string", "string", "number", "integer"];
                let payload: Content<'de> = Deserialize::deserialize(deserializer)?;
                dispatch(
                    TAG,
                    VARIANTS,
                    None,
                    None,
                    payload,
                    |variant, replay| match variant {
                        0usize => Deserialize::deserialize(replay).map(Self::Choice),
                        1usize => Deserialize::deserialize(replay).map(Self::Text),
                        _ => Deserialize::deserialize(replay).map(Self::Number),
                    },
                    |value| Self::Unknown(Box::new(value)),
                )
            }
        }

        fn read(wire: &str) -> Field {
            match serde_json::from_str(wire) {
                Ok(field) => field,
                Err(err) => panic!("{wire} was refused: {err}"),
            }
        }

        #[test]
        fn the_variants_sharing_a_spelling_are_tried_in_order() {
            // Both list `string`, and only the second reads a payload without `options`.
            assert!(matches!(
                read(r#"{"type":"string","options":["a"]}"#),
                Field::Choice(_)
            ));
            assert!(matches!(
                read(r#"{"type":"string","format":"email"}"#),
                Field::Text(_)
            ));
            // A spelling one variant lists is that variant's, as in any carried union.
            assert!(matches!(read(r#"{"type":"integer"}"#), Field::Number(_)));
        }

        #[test]
        fn a_payload_no_variant_listing_its_spelling_reads_is_kept_whole() {
            // A spelling one variant lists is that one's to read, and kept whole where it cannot.
            for wire in [
                r#"{"type":"string","size":1}"#,
                r#"{"type":"boolean"}"#,
                r#"{"type":"number","size":1}"#,
            ] {
                let field = read(wire);
                let Field::Unknown(value) = field else {
                    panic!("{wire} was read as {field:?}");
                };
                assert_eq!(
                    *value,
                    serde_json::from_str::<serde_json::Value>(wire).unwrap_or_default()
                );
            }
        }
    }

    /// A carried-tag enum, written the way the generator writes one: the variant types declare
    /// the tag member and keep it, deserializing dispatches on it without taking it out, and
    /// serializing is the variant as it is.
    mod carried {
        use super::super::{Content, dispatch};
        use serde::{Deserialize, Deserializer};

        #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
        struct Card {
            kind: String,
            number: String,
        }

        #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
        struct Cash {
            kind: String,
        }

        #[derive(Debug, PartialEq)]
        enum Payment {
            Card(Card),
            Cash(Cash),
            Unknown(Box<serde_json::Value>),
        }

        impl<'de> Deserialize<'de> for Payment {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                const TAG: &str = "kind";
                const VARIANTS: &[&str] = &["card", "cash"];
                let payload: Content<'de> = Deserialize::deserialize(deserializer)?;
                dispatch(
                    TAG,
                    VARIANTS,
                    None,
                    None,
                    payload,
                    |variant, replay| match variant {
                        0usize => Deserialize::deserialize(replay).map(Self::Card),
                        _ => Deserialize::deserialize(replay).map(Self::Cash),
                    },
                    |value| Self::Unknown(Box::new(value)),
                )
            }
        }

        impl serde::Serialize for Payment {
            fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
            where
                S: serde::Serializer,
            {
                match self {
                    Self::Card(value) => serde::Serialize::serialize(value, serializer),
                    Self::Cash(value) => serde::Serialize::serialize(value, serializer),
                    Self::Unknown(value) => serde::Serialize::serialize(value, serializer),
                }
            }
        }

        fn read(wire: &str) -> Payment {
            match serde_json::from_str(wire) {
                Ok(payment) => payment,
                Err(err) => panic!("{wire} was refused: {err}"),
            }
        }

        fn refusal(wire: &str) -> String {
            match serde_json::from_str::<Payment>(wire) {
                Ok(payment) => panic!("{wire} was accepted as {payment:?}"),
                Err(err) => err.to_string(),
            }
        }

        #[test]
        fn a_payload_round_trips_with_its_tag_where_the_wire_had_it() {
            let wire = r#"{"kind":"card","number":"4"}"#;
            let payment = read(wire);
            assert_eq!(
                payment,
                Payment::Card(Card {
                    kind: "card".to_owned(),
                    number: "4".to_owned(),
                })
            );
            let written = match serde_json::to_string(&payment) {
                Ok(written) => written,
                Err(err) => panic!("{payment:?} did not serialize: {err}"),
            };
            assert_eq!(written, wire);
        }

        #[test]
        fn the_tag_decides_the_variant_even_when_another_would_accept_the_payload() {
            // `Card` ignores unknown members and every member of this payload it declares is
            // present, so structural matching would happily read it as a `Card`. The tag says
            // otherwise, and the tag is what dispatches.
            let payment = read(r#"{"kind":"cash","number":"4"}"#);
            assert_eq!(
                payment,
                Payment::Cash(Cash {
                    kind: "cash".to_owned(),
                })
            );
        }

        /// The union is open: every payload that names no variant is kept as arbitrary JSON
        /// and written back exactly as it arrived.
        #[test]
        fn a_payload_naming_no_variant_is_kept_whole_and_round_trips() {
            for wire in [
                r#"{"number":"4"}"#,
                r#"{"kind":"cheque"}"#,
                r#""card""#,
                r#"{"kind":4}"#,
            ] {
                let payment = read(wire);
                assert!(
                    matches!(payment, Payment::Unknown(_)),
                    "{wire} read as {payment:?}"
                );
                let written = match serde_json::to_string(&payment) {
                    Ok(written) => written,
                    Err(err) => panic!("{payment:?} did not serialize: {err}"),
                };
                assert_eq!(written, wire);
            }
        }

        #[test]
        fn a_payload_writing_the_tag_twice_is_refused() {
            // `serde_json` itself keeps the last of two duplicate members, so the duplicate has
            // to be refused from the buffer, where both survive — and two tags is a payload that
            // said two things, which the open arm must not paper over.
            let message = refusal(r#"{"kind":"card","kind":"cash"}"#);
            assert!(message.contains("duplicate"), "{message}");
            // Whichever of the two is not a string: the order of the copies cannot decide it.
            let message = refusal(r#"{"kind":7,"kind":"cash"}"#);
            assert!(message.contains("duplicate"), "{message}");
            let message = refusal(r#"{"kind":"cash","kind":7}"#);
            assert!(message.contains("duplicate"), "{message}");
        }

        /// A tag that names a variant whose body then does not read is still an error: the
        /// payload said what it is, and the open arm is for payloads that did not.
        #[test]
        fn a_named_variant_that_cannot_read_its_payload_is_refused() {
            let message = refusal(r#"{"kind":"card","number":4}"#);
            assert!(message.contains("invalid type"), "{message}");
        }
    }

    /// A carried-tag union whose custom variant is what a payload without a tag, or with a `null`
    /// one, is, and whose search variant has two spellings, the way the generator writes one.
    mod routed {
        use super::super::{Content, dispatch};
        use serde::{Deserialize, Deserializer};

        #[derive(Debug, PartialEq, serde::Deserialize)]
        struct Custom {
            #[serde(rename = "type")]
            kind: Option<String>,
        }

        #[derive(Debug, PartialEq, serde::Deserialize)]
        struct Search {
            #[serde(rename = "type")]
            kind: String,
        }

        #[derive(Debug, PartialEq)]
        enum Tool {
            Custom(Custom),
            Search(Search),
            Unknown(Box<serde_json::Value>),
        }

        impl<'de> Deserialize<'de> for Tool {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                const TAG: &str = "type";
                const VARIANTS: &[&str] = &["custom", "search_20251119", "search"];
                let payload: Content<'de> = Deserialize::deserialize(deserializer)?;
                dispatch(
                    TAG,
                    VARIANTS,
                    Some(0),
                    Some(0),
                    payload,
                    |variant, replay| match variant {
                        0usize => Deserialize::deserialize(replay).map(Self::Custom),
                        _ => Deserialize::deserialize(replay).map(Self::Search),
                    },
                    |value| Self::Unknown(Box::new(value)),
                )
            }
        }

        fn read(wire: &str) -> Tool {
            match serde_json::from_str(wire) {
                Ok(tool) => tool,
                Err(err) => panic!("{wire} was refused: {err}"),
            }
        }

        #[test]
        fn a_missing_or_null_tag_is_the_variant_named_for_it() {
            assert_eq!(read("{}"), Tool::Custom(Custom { kind: None }));
            assert_eq!(
                read(r#"{"type":null}"#),
                Tool::Custom(Custom { kind: None })
            );
            assert_eq!(
                read(r#"{"type":"custom"}"#),
                Tool::Custom(Custom {
                    kind: Some("custom".to_owned())
                })
            );
        }

        #[test]
        fn every_spelling_of_a_tag_names_its_variant() {
            for spelling in ["search_20251119", "search"] {
                assert_eq!(
                    read(&format!(r#"{{"type":"{spelling}"}}"#)),
                    Tool::Search(Search {
                        kind: spelling.to_owned()
                    })
                );
            }
        }

        /// A tag that is neither missing, `null`, nor a listed string names no variant, even
        /// though a missing one would.
        #[test]
        fn a_tag_of_another_kind_or_an_unlisted_one_names_no_variant() {
            for wire in [r#"{"type":7}"#, r#"{"type":false}"#, r#"{"type":"bash"}"#] {
                assert!(
                    matches!(read(wire), Tool::Unknown(_)),
                    "{wire} named a variant"
                );
            }
        }
    }
}

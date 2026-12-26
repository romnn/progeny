//! Parameter serialization, one function per location.
//!
//! Shipped into generated crates and compiled here, so the table is unit-tested in the progeny
//! workspace rather than only in whatever a consumer happens to generate.
//!
//! Everything takes a `serde_json::Value` rather than being generic over the parameter type. That
//! is a compile-cost decision and a correctness one at once: one non-generic body per style row
//! instead of one per (row × parameter type), and one place where each row's rule lives, so the
//! rule cannot drift between two instantiations of it.

#![cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "shipped into generated crates; compiled here to keep its source checked"
    )
)]

use std::fmt::Write as _;

use serde_json::Value;

/// A serialization style OpenAPI names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Form,
    Simple,
    Label,
    Matrix,
    SpaceDelimited,
    PipeDelimited,
    DeepObject,
}

/// The query pairs one parameter contributes.
///
/// Returned as pairs rather than as an assembled string so the HTTP client does the percent
/// encoding: a query encoder that is right about `+` and `&` is not worth writing twice.
#[must_use]
pub fn query_pairs(
    name: &str,
    value: &Value,
    style: Style,
    explode: bool,
) -> Vec<(String, String)> {
    match value {
        Value::Null => Vec::new(),
        Value::Array(items) => match (style, explode) {
            // One `name=` per element: the default, and what every server understands.
            (Style::Form, true) => items
                .iter()
                .filter(|item| !item.is_null())
                .map(|item| (name.to_owned(), scalar(item)))
                .collect(),
            (Style::SpaceDelimited, false) => joined(name, items, " "),
            (Style::PipeDelimited, false) => joined(name, items, "|"),
            // `spaceDelimited` and `pipeDelimited` with `explode: true` are indistinguishable from
            // exploded `form`, which is what the specification says they become. Spelled out
            // rather than wildcarded: a style added to the enum and not to this table would
            // otherwise be silently encoded as `form`, which is a request line the document did
            // not ask for.
            (
                Style::Simple
                | Style::Label
                | Style::Matrix
                | Style::SpaceDelimited
                | Style::PipeDelimited
                | Style::DeepObject,
                true,
            ) => items
                .iter()
                .filter(|item| !item.is_null())
                .map(|item| (name.to_owned(), scalar(item)))
                .collect(),
            (
                Style::Form | Style::Simple | Style::Label | Style::Matrix | Style::DeepObject,
                false,
            ) => joined(name, items, ","),
        },
        Value::Object(members) => match (style, explode) {
            // `a[x]=1`: the one style that keeps the member names addressable.
            (Style::DeepObject, _) => bracketed(name, members),
            // Exploded form drops the parameter name entirely: each member becomes its own pair.
            (
                Style::Form
                | Style::Simple
                | Style::Label
                | Style::Matrix
                | Style::SpaceDelimited
                | Style::PipeDelimited,
                true,
            ) => members
                .iter()
                .filter(|(_, value)| !value.is_null())
                .map(|(key, value)| (key.clone(), scalar(value)))
                .collect(),
            (
                Style::Form
                | Style::Simple
                | Style::Label
                | Style::Matrix
                | Style::SpaceDelimited
                | Style::PipeDelimited,
                false,
            ) => {
                let flat: Vec<String> = members
                    .iter()
                    .flat_map(|(key, value)| [key.clone(), scalar(value)])
                    .collect();
                if flat.is_empty() {
                    Vec::new()
                } else {
                    vec![(name.to_owned(), flat.join(","))]
                }
            }
        },
        scalar_value => vec![(name.to_owned(), scalar(scalar_value))],
    }
}

/// The members of an object as `name[key]`, and those of an object among them as `name[key][inner]`.
///
/// A list has no such spelling that every server reads, so it goes as its JSON text, and so does an
/// object with nothing in it, which has no key to write.
fn bracketed(name: &str, members: &serde_json::Map<String, Value>) -> Vec<(String, String)> {
    members
        .iter()
        .filter(|(_, value)| !value.is_null())
        .flat_map(|(key, value)| {
            let name = format!("{name}[{key}]");
            let inner = match value {
                Value::Object(inner) => bracketed(&name, inner),
                other => return vec![(name, scalar(other))],
            };
            if inner.is_empty() {
                return vec![(name, "{}".to_owned())];
            }
            inner
        })
        .collect()
}

/// What the document said about one member of a form body, when it said anything.
///
/// `encoding` on an `application/x-www-form-urlencoded` body is declared exactly once in the whole
/// corpus, and it sets `style` and `explode` — which is why those are the two fields here and there
/// is no third.
#[derive(Debug, Clone, Copy)]
pub struct FormSpec {
    pub name: &'static str,
    pub style: Style,
    pub explode: bool,
    /// Whether the member's schema declares an array, which the wire alone cannot say.
    ///
    /// `None` where the schema allows both a scalar and an array, or does not declare the member:
    /// an `encoding` entry can name one it only captures through `additionalProperties`.
    /// What arrives then decides, as it does without a row.
    pub array: Option<bool>,
    /// Whether the member's schema declares an object, which a non-exploded `form` row spells as
    /// its alternating names and values; `None` where the schema does not declare the member.
    pub object: Option<bool>,
}

/// An `application/x-www-form-urlencoded` body.
///
/// The same encoder the query string uses, because they are the same encoding: a form body *is* a
/// query string in the body position. Writing it twice would be two chances to disagree about
/// arrays, and the style table already has the row.
///
/// Space becomes `%20` rather than `+`. Both are accepted everywhere — `+` is the older form and
/// `%20` is what percent-encoding means — and reusing one encoder is worth more than matching a
/// convention that has no reader which rejects the alternative.
#[must_use]
pub fn form_body(value: &Value, specs: &[FormSpec]) -> String {
    let Some(members) = value.as_object() else {
        // A form body that is not an object has no member names, and inventing one would be
        // inventing the wire format. An empty body says what actually happened.
        return String::new();
    };
    let mut pairs: Vec<(String, String)> = Vec::new();
    for (name, member) in members {
        // The default for a form body is exploded `form`, which is the same default a query
        // parameter has and for the same reason.
        let (style, explode) = specs
            .iter()
            .find(|spec| spec.name == name)
            .map_or((Style::Form, true), |spec| (spec.style, spec.explode));
        // An object-valued member goes as one `name=<json>` pair rather than through the query
        // rule. Exploding an object is *spec'd* behaviour for a query parameter — the erasure of
        // the parameter's name is what `explode` means there — but as a default for a body member
        // it writes the member's contents under bare keys no reader can ever reassemble, which the
        // wire probe demonstrated on `posthog`'s `Table`: three nested members exploded into each
        // other. JSON text is the one spelling whose reader is exact, and it is the same rule a
        // compound query element already follows. `deepObject` keeps its addressable form, and a
        // member the schema declares an object, under a row that asks for non-exploded `form`,
        // gets the flat `k,v` spelling it names; the reader rebuilds it knowing the same.
        let flat = style == Style::Form
            && !explode
            && specs
                .iter()
                .find(|spec| spec.name == name)
                .and_then(|spec| spec.object)
                == Some(true);
        if matches!(member, Value::Object(_)) && style != Style::DeepObject && !flat {
            pairs.push((name.clone(), scalar(member)));
            continue;
        }
        pairs.extend(query_pairs(name, member, style, explode));
    }
    pairs
        .iter()
        .map(|(name, value)| format!("{}={}", encode(name), encode(value)))
        .collect::<Vec<_>>()
        .join("&")
}

/// How the description serializes one query parameter: the row [`from_query`] reads it by.
#[derive(Debug, Clone, Copy)]
pub struct QueryRow {
    pub style: Style,
    pub explode: bool,
    /// Whether the schema declares an array, which the wire alone cannot say, or `None` where it
    /// allows both a scalar and an array, so that what arrives decides.
    pub array: Option<bool>,
    /// `allowReserved`, whose `+` is the character itself rather than a space.
    pub reserved: bool,
    /// Whether the schema declares an object, whose members a flat spelling alternates.
    pub object: bool,
}

/// Read one parameter back out of a query string.
///
/// The inverse of [`query_pairs`], and it lives beside it for the reason the encoder lives in one
/// place: a client that writes `a=1&a=2` and a server that reads it are two halves of one row, and
/// two files would be two chances for the row to be read differently at each end. The round-trip is
/// asserted per row in this module's tests.
///
/// `None` means the query string did not carry the parameter at all, which is a different answer
/// from "carried it empty" and the caller decides what each costs.
///
/// Under `allowReserved`, [`reserved_pair`] writes a `+` in the value as itself, so it is read back
/// as itself rather than as a space.
#[must_use]
pub fn from_query(query: &str, name: &str, row: QueryRow) -> Option<Value> {
    let QueryRow {
        style,
        explode,
        array,
        reserved,
        object,
    } = row;
    let pairs = split_query(query, !reserved);
    if style == Style::DeepObject {
        return deep_object(&pairs, name);
    }
    // A non-exploded `form` object is one pair alternating `k,v,k2,v2`; an exploded one names no
    // pair after the parameter, and the model reports it as unservable.
    if object && style == Style::Form && !explode {
        let (_, value) = pairs.iter().find(|(key, _)| key == name)?;
        return Some(flat_pairs(value.split(',').map(ToOwned::to_owned)));
    }
    let mine: Vec<&str> = pairs
        .iter()
        .filter(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
        .collect();
    read_values(&mine, style, explode, array)
}

/// A query string as its decoded pairs, in wire order — the one place the splitting happens.
///
/// `plus` reads a `+` in a value as a space, the form-encoded spelling.
fn split_query(query: &str, plus: bool) -> Vec<(String, String)> {
    query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| match pair.split_once('=') {
            Some((key, value)) => (decode(key, true), decode(value, plus)),
            None => (decode(pair, true), String::new()),
        })
        .collect()
}

/// `a[x]=1`: the members are addressable, so the object is rebuilt from the keys.
fn deep_object(pairs: &[(String, String)], name: &str) -> Option<Value> {
    let mut members = serde_json::Map::new();
    let mut room = BRACKET_OBJECTS;
    for (key, value) in pairs {
        if let Some(path) = bracket_path(key, name) {
            insert_at(&mut members, path, value, &mut room);
        }
    }
    (!members.is_empty()).then_some(Value::Object(members))
}

/// The keys a bracketed `key` of the parameter `name` leads through, as in `x][y` for `a[x][y]`.
fn bracket_path<'a>(key: &'a str, name: &str) -> Option<&'a str> {
    key.strip_prefix(name)?.strip_prefix('[')?.strip_suffix(']')
}

/// How many objects within each other a bracketed key can ask for.
///
/// The sender writes the key, and dropping a value nested as deeply as a request is long would
/// overflow the stack.
/// The rest of a longer key is the name of its last member.
pub(crate) const BRACKET_LEVELS: usize = 32;

/// How many objects the bracketed keys of one request can ask for beside the first.
///
/// An object takes some hundred times the memory of the two brackets that ask for it.
/// The keys that come after these name members of the first one.
const BRACKET_OBJECTS: usize = 10_000;

/// Puts `value` where `path` leads, over whatever an earlier pair put there, with `room` for that
/// many more objects.
fn insert_at(
    members: &mut serde_json::Map<String, Value>,
    path: &str,
    value: &str,
    room: &mut usize,
) {
    let mut members = members;
    let levels = BRACKET_LEVELS.min(room.saturating_add(1));
    let mut keys = path.splitn(levels, "][").peekable();
    while let Some(key) = keys.next() {
        if keys.peek().is_none() {
            members.insert(key.to_owned(), Value::String(value.to_owned()));
            return;
        }
        let member = members.entry(key).or_insert(Value::Null);
        if !member.is_object() {
            *member = Value::Object(serde_json::Map::new());
            *room = room.saturating_sub(1);
        }
        let Value::Object(inner) = member else { return };
        members = inner;
    }
}

/// One name's occurrences as the value its row spells.
fn read_values(values: &[&str], style: Style, explode: bool, array: Option<bool>) -> Option<Value> {
    let first = values.first()?;
    // The schema decides *whether* this is an array and the row decides *how* one is spelled —
    // neither alone is enough, which the wire probe proved on `jellyfin`: `ids=a,b` under
    // `style: form, explode: false` is byte-identical to a scalar that contains a comma, so a
    // reader working from the row alone either splits scalars it must not or returns arrays as
    // one joined string, and this returned the string. The same shape-blindness made a
    // single-element exploded array — `ids=a`, one occurrence — indistinguishable from a scalar.
    // A URL carries no types; the schema supplies them, here as everywhere.
    let is_scalar = match array {
        Some(array) => !array,
        // The schema allows both, and one occurrence is the scalar.
        None => values.len() == 1,
    };
    Some(match (is_scalar, array, style) {
        // A scalar is the first occurrence's text, commas and all.
        (true, ..) => Value::String((*first).to_owned()),
        (false, Some(_), Style::SpaceDelimited) if !explode => split_one(first, ' '),
        (false, Some(_), Style::PipeDelimited) if !explode => split_one(first, '|'),
        // `simple`, `label` and `matrix` do not reach a query string, but the row is data a caller
        // supplies; comma-joined is what each of them does to an array elsewhere.
        (false, Some(_), _) if !explode => split_one(first, ','),
        // Exploded: one occurrence per element, however many arrived — a one-element array
        // reaches the handler as a one-element array, not as its element.
        (false, ..) => Value::Array(
            values
                .iter()
                .map(|value| Value::String((*value).to_owned()))
                .collect(),
        ),
    })
}

fn split_one(value: &str, separator: char) -> Value {
    Value::Array(
        value
            .split(separator)
            .map(|part| Value::String(part.to_owned()))
            .collect(),
    )
}

/// Undo the percent-encoding a query string carries, and with `plus`, the `+` for a space.
fn decode(text: &str, plus: bool) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes.get(index) {
            // `+` is the older spelling of a space in a form-encoded query. progeny writes `%20`,
            // but it reads both: what arrives was written by somebody else's client.
            Some(b'+') if plus => out.push(b' '),
            Some(b'%') => {
                let hex = text
                    .get(index + 1..index + 3)
                    .and_then(|hex| u8::from_str_radix(hex, 16).ok());
                match hex {
                    Some(byte) => {
                        out.push(byte);
                        index += 3;
                        continue;
                    }
                    // A stray `%` that is not an escape is a literal `%`, which is what every
                    // lenient reader does and the only alternative to refusing the request.
                    None => out.push(b'%'),
                }
            }
            Some(byte) => out.push(*byte),
            None => break,
        }
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Read a whole form-urlencoded body back into an object.
///
/// The inverse of [`form_body`], member by member, through the same rows. Every member arrives as
/// text — a form body has no types either — and the caller asks serde for the shape afterwards.
#[must_use]
pub fn query_object(query: &str, specs: &[FormSpec]) -> Value {
    // Split, decoded and grouped exactly once; every member's read drives off the same pass.
    // Re-parsing the whole body per distinct name made a form body an unauthenticated
    // CPU-exhaustion vector: a hundred thousand one-byte members cost a hundred thousand full
    // decodes — before any type check ran and inside the byte ceiling.
    let pairs = split_query(query, true);
    let mut grouped: std::collections::BTreeMap<&str, Vec<&str>> =
        std::collections::BTreeMap::new();
    let mut members = serde_json::Map::new();
    let mut room = BRACKET_OBJECTS;
    for (key, value) in &pairs {
        // `meta[k]` is a key of the member `meta`, which only its row can say.
        let mut rows = specs.iter().filter(|spec| spec.style == Style::DeepObject);
        let deep = match key.ends_with(']') {
            true => rows.find_map(|spec| Some((spec.name, bracket_path(key, spec.name)?))),
            false => None,
        };
        let Some((name, path)) = deep else {
            grouped.entry(key).or_default().push(value);
            continue;
        };
        let member = members
            .entry(name)
            .or_insert_with(|| Value::Object(serde_json::Map::new()));
        if let Value::Object(member) = member {
            insert_at(member, path, value, &mut room);
        }
    }
    for (name, values) in grouped {
        if members.contains_key(name) {
            continue;
        }
        let spec = specs.iter().find(|spec| spec.name == name);
        let (style, explode) = spec.map_or((Style::Form, true), |spec| (spec.style, spec.explode));
        if style == Style::Form
            && !explode
            && spec.and_then(|spec| spec.object) == Some(true)
            && let Some(first) = values.first()
        {
            members.insert(
                name.to_owned(),
                flat_pairs(first.split(',').map(ToOwned::to_owned)),
            );
            continue;
        }
        // The spec table carries every declared member's shape, derived from the body's own
        // contract — the wire probe caught the cost of guessing on `posthog`, where a
        // one-element array member is byte-identical to a scalar.
        let array = spec.and_then(|spec| spec.array);
        if let Some(value) = read_values(&values, style, explode, array) {
            members.insert(name.to_owned(), value);
        }
    }
    Value::Object(members)
}

/// What one parameter puts in a path segment, already percent-encoded.
#[must_use]
pub fn path_segment(value: &Value, style: Style, explode: bool) -> String {
    let (prefix, separator, pair) = match style {
        Style::Label => (".", if explode { "." } else { "," }, explode),
        Style::Matrix => (";", if explode { ";" } else { "," }, true),
        // `simple`, and anything else that reaches a path: bare, comma separated.
        Style::Form
        | Style::Simple
        | Style::SpaceDelimited
        | Style::PipeDelimited
        | Style::DeepObject => ("", ",", explode),
    };
    let body = match value {
        Value::Null => String::new(),
        Value::Array(items) => items
            .iter()
            .map(|item| encode(&scalar(item)))
            .collect::<Vec<_>>()
            .join(separator),
        Value::Object(members) => members
            .iter()
            .map(|(key, value)| {
                if pair {
                    format!("{}={}", encode(key), encode(&scalar(value)))
                } else {
                    format!("{},{}", encode(key), encode(&scalar(value)))
                }
            })
            .collect::<Vec<_>>()
            .join(separator),
        other => encode(&scalar(other)),
    };
    format!("{prefix}{body}")
}

/// A matrix-style segment names the parameter; every other style does not.
#[must_use]
pub fn matrix_segment(name: &str, value: &Value, explode: bool) -> String {
    match value {
        Value::Array(items) if explode => {
            let mut out = String::new();
            for item in items {
                let _ = write!(out, ";{}={}", encode(name), encode(&scalar(item)));
            }
            out
        }
        Value::Object(members) if explode => {
            let mut out = String::new();
            for (key, value) in members {
                let _ = write!(out, ";{}={}", encode(key), encode(&scalar(value)));
            }
            out
        }
        Value::Null => format!(";{}", encode(name)),
        other => {
            let body = path_segment(other, Style::Simple, false);
            format!(";{}={body}", encode(name))
        }
    }
}

/// What one parameter puts in a header value.
///
/// Headers carry no brackets and no repetition rules, so this is `simple` and nothing else — which
/// is exactly what the style classifier admits for the location.
#[must_use]
pub fn header_value(value: &Value, explode: bool) -> String {
    match value {
        Value::Null => String::new(),
        Value::Array(items) => items.iter().map(scalar).collect::<Vec<_>>().join(","),
        Value::Object(members) => members
            .iter()
            .map(|(key, value)| {
                if explode {
                    format!("{key}={}", scalar(value))
                } else {
                    format!("{key},{}", scalar(value))
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        other => scalar(other),
    }
}

/// One `name=value` pair for the `Cookie` header.
///
/// RFC 6265 forbids `;`, `,`, whitespace and control bytes in a cookie value, and caller data is
/// in no position to change that: every element is percent-encoded, which keeps one parameter
/// from spelling another (`"safe; admin=true"` stays one value) and keeps the element-separating
/// commas the encoding's own. [`from_cookie`] decodes. `explode` never reaches this wire — one
/// crumb carries the whole parameter either way — so only the shape decides the spelling.
#[must_use]
pub fn cookie_pair(name: &str, value: &Value) -> String {
    let body = match value {
        Value::Null => String::new(),
        Value::Array(items) => items
            .iter()
            .map(|item| encode(&scalar(item)))
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(members) => members
            .iter()
            .flat_map(|(key, value)| [encode(key), encode(&scalar(value))])
            .collect::<Vec<_>>()
            .join(","),
        other => encode(&scalar(other)),
    };
    format!("{}={body}", encode(name))
}

/// A path segment as the value its row spells: the inverse of [`path_segment`] and
/// [`matrix_segment`], reading the text axum captured.
///
/// The capture arrives percent-decoded once, whole — axum's `RawPathParams` decodes before
/// anything here can run — so an encoded separator inside an element (`%2C` in a `simple` array
/// element) is indistinguishable from a real one by the time it is readable. That is the same
/// compromise [`from_query`] documents for `ids=a,b`, taken in the same direction: the row's
/// separator always splits.
#[must_use]
pub fn from_path(
    text: &str,
    name: &str,
    style: Style,
    explode: bool,
    array: bool,
    object: bool,
) -> Value {
    match style {
        Style::Matrix => {
            // `;name=a,b` — or, exploded, `;name=a;name=b` for arrays and `;x=1;y=2` for
            // objects.
            let crumbs: Vec<(&str, &str)> = text
                .split(';')
                .filter(|part| !part.is_empty())
                .map(|part| match part.split_once('=') {
                    Some((key, value)) => (key, value),
                    None => (part, ""),
                })
                .collect();
            if object && explode {
                return exploded_pairs(
                    crumbs
                        .iter()
                        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned())),
                );
            }
            if array && explode {
                return Value::Array(
                    crumbs
                        .iter()
                        .filter(|(key, _)| *key == name)
                        .map(|(_, value)| Value::String((*value).to_owned()))
                        .collect(),
                );
            }
            let body = crumbs
                .iter()
                .find(|(key, _)| *key == name)
                .map_or("", |(_, value)| *value);
            shaped(body, ',', array, object, false)
        }
        Style::Label => {
            let body = text.strip_prefix('.').unwrap_or(text);
            if explode && (array || object) {
                return shaped(body, '.', array, object, false);
            }
            shaped(body, ',', array, object, false)
        }
        // `simple`, and anything else that reaches a path: bare, comma separated.
        Style::Form
        | Style::Simple
        | Style::SpaceDelimited
        | Style::PipeDelimited
        | Style::DeepObject => shaped(text, ',', array, object, false),
    }
}

/// A header's text as the value its row spells: the inverse of [`header_value`]. `simple` by
/// construction, because the classifier admits nothing else for the location.
///
/// Elements are trimmed: progeny's own client writes `a,b`, but RFC 7230's list syntax lets a
/// foreign client write `a, b`, and a typed reader keeping the space rejects a legal request.
#[must_use]
pub fn from_header(text: &str, explode: bool, array: bool, object: bool) -> Value {
    let _ = explode;
    shaped(text, ',', array, object, true)
}

/// A cookie crumb's value as the value its row spells: the inverse of [`cookie_pair`],
/// percent-decoding what the writer encoded.
#[must_use]
pub fn from_cookie(text: &str, array: bool, object: bool) -> Value {
    if object {
        return flat_pairs(text.split(',').map(decode_percent));
    }
    if array {
        return Value::Array(
            text.split(',')
                .map(|element| Value::String(decode_percent(element)))
                .collect(),
        );
    }
    Value::String(decode_percent(text))
}

/// One text as the shape the schema gives it: `simple`-family splitting over one separator.
fn shaped(text: &str, separator: char, array: bool, object: bool, trim: bool) -> Value {
    let element = |part: &str| {
        if trim {
            part.trim().to_owned()
        } else {
            part.to_owned()
        }
    };
    if object {
        // The exploded spelling is `k=v<sep>k2=v2` and the flat one alternates `k,v,k2,v2`;
        // `=` in the element tells them apart more reliably than the explode flag a foreign
        // client may not have honored, and the two cannot collide: a flat spelling has no `=`.
        let elements: Vec<String> = text.split(separator).map(element).collect();
        if elements.iter().any(|part| part.contains('=')) {
            return exploded_pairs(elements.iter().map(|part| match part.split_once('=') {
                Some((key, value)) => (key.to_owned(), value.to_owned()),
                None => (part.clone(), String::new()),
            }));
        }
        return flat_pairs(elements);
    }
    if array {
        return Value::Array(
            text.split(separator)
                .map(|part| Value::String(element(part)))
                .collect(),
        );
    }
    Value::String(element(text))
}

/// The flat spelling's alternating `k,v,k2,v2` as an object.
///
/// A trailing key with no value is dropped: the row it would name has nothing to hold, and a
/// member spelled with only half a pair is not one the description declared.
fn flat_pairs(elements: impl IntoIterator<Item = String>) -> Value {
    let mut elements = elements.into_iter();
    exploded_pairs(std::iter::from_fn(move || {
        match (elements.next(), elements.next()) {
            (Some(key), Some(value)) => Some((key, value)),
            _ => None,
        }
    }))
}

fn exploded_pairs(pairs: impl Iterator<Item = (String, String)>) -> Value {
    Value::Object(
        pairs
            .map(|(key, value)| (key, Value::String(value)))
            .collect(),
    )
}

/// Undo percent-encoding alone: the cookie rule, where a literal `+` is a `+`.
fn decode_percent(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes.get(index) {
            Some(b'%') => {
                let hex = text
                    .get(index + 1..index + 3)
                    .and_then(|hex| u8::from_str_radix(hex, 16).ok());
                match hex {
                    Some(byte) => {
                        out.push(byte);
                        index += 3;
                        continue;
                    }
                    None => out.push(b'%'),
                }
            }
            Some(byte) => out.push(*byte),
            None => break,
        }
        index += 1;
    }
    String::from_utf8(out)
        .unwrap_or_else(|refused| String::from_utf8_lossy(refused.as_bytes()).into_owned())
}

/// A scalar as the text it has on the wire.
///
/// A string contributes its own characters, not its JSON quoting: `?tag="cat"` is a different
/// request from `?tag=cat`, and only the second is what the document asked for.
fn scalar(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn joined(name: &str, items: &[Value], separator: &str) -> Vec<(String, String)> {
    if items.is_empty() {
        return Vec::new();
    }
    let joined = items.iter().map(scalar).collect::<Vec<_>>().join(separator);
    vec![(name.to_owned(), joined)]
}

/// Percent-encode everything a path segment may not contain literally.
///
/// The unreserved set of RFC 3986 plus the sub-delimiters a segment is allowed to carry, which is
/// deliberately conservative: encoding a character that did not need it is a request that still
/// works, and failing to encode one that did is a request that goes somewhere else.
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(*byte));
            continue;
        }
        percent(&mut out, *byte);
    }
    out
}

fn percent(out: &mut String, byte: u8) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    out.push('%');
    // `.get` rather than indexing: the shifts already prove both indices are below 16, and a
    // shipped file has no business being the one place a generated crate can panic.
    for nibble in [byte >> 4, byte & 0x0f] {
        if let Some(digit) = HEX.get(usize::from(nibble)) {
            out.push(char::from(*digit));
        }
    }
}

/// One `name=value` query pair under `allowReserved: true`.
///
/// RFC 6570's reserved expansion, which is what the flag asks for: the value's RFC 3986
/// reserved characters reach the wire unencoded, along with `%` so an already-encoded triplet is
/// not encoded twice.
/// OpenAPI 3.1.1 keeps the exceptions a query string needs: `[`, `]` and `#`, which a query
/// cannot carry, and `&` and `+`, which form encoding reads as a pair boundary and a space, are
/// still encoded, so the value reads back as written.
/// The name is an ordinary component and keeps the conservative encoding.
pub fn reserved_pair(name: &str, value: &str) -> String {
    let mut out = encode(name);
    out.push('=');
    for byte in value.as_bytes() {
        let literal = byte.is_ascii_alphanumeric()
            || matches!(
                byte,
                b'-' | b'.'
                    | b'_'
                    | b'~'
                    | b':'
                    | b'/'
                    | b'?'
                    | b'@'
                    | b'!'
                    | b'$'
                    | b'\''
                    | b'('
                    | b')'
                    | b'*'
                    | b','
                    | b';'
                    | b'='
                    | b'%'
            );
        if literal {
            out.push(char::from(*byte));
        } else {
            percent(&mut out, *byte);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use color_eyre::eyre::{self, OptionExt as _};
    use serde_json::json;

    use std::collections::BTreeMap;

    const DEEP: QueryRow = QueryRow {
        style: Style::DeepObject,
        explode: true,
        array: Some(false),
        reserved: false,
        object: true,
    };

    use super::super::serve::{Reading, typed};
    use super::{
        FormSpec, QueryRow, Style, cookie_pair, encode, form_body, from_query, header_value,
        matrix_segment, path_segment, query_object, query_pairs,
    };

    #[test]
    fn a_reserved_value_keeps_its_reserved_characters_and_nothing_else() {
        assert_eq!(
            super::reserved_pair("next", "https://example.test/a?x=1&y=%2F z"),
            "next=https://example.test/a?x=1%26y=%2F%20z"
        );
        // The name is an ordinary component: its reserved characters do not pass.
        assert_eq!(super::reserved_pair("a&b", "c"), "a%26b=c");
    }

    /// A reserved value survives the trip: `#` would end the query and `&` the pair, so both are
    /// escaped, and the `+` written as itself is read back as itself.
    #[test]
    fn a_reserved_value_reads_back_as_written() {
        for value in [
            "a#b",
            "2024-01-01T00:00:00+02:00",
            "https://example.test/?x=1&y=2",
        ] {
            let pair = super::reserved_pair("q", value);
            assert!(!pair.contains('#') && !pair.contains('&'), "{pair}");
            assert_eq!(
                super::from_query(
                    &pair,
                    "q",
                    super::QueryRow {
                        style: Style::Form,
                        explode: true,
                        array: Some(false),
                        reserved: true,
                        object: false
                    }
                ),
                Some(json!(value)),
                "{pair}"
            );
        }
        // A `+` another client sends as itself under the flag is itself, and an ordinary
        // parameter still reads it as the form-encoded space.
        assert_eq!(
            super::from_query(
                "q=a+b",
                "q",
                super::QueryRow {
                    style: Style::Form,
                    explode: true,
                    array: Some(false),
                    reserved: true,
                    object: false
                }
            ),
            Some(json!("a+b"))
        );
        assert_eq!(
            super::from_query(
                "q=a+b",
                "q",
                super::QueryRow {
                    style: Style::Form,
                    explode: true,
                    array: Some(false),
                    reserved: false,
                    object: false
                }
            ),
            Some(json!("a b"))
        );
    }

    /// A form body member whose row asks for non-exploded `form` is spelled `k,v` rather than as
    /// JSON, and read back into the object.
    #[test_util::test]
    fn a_flat_form_body_member_round_trips() {
        #[derive(Debug, PartialEq, serde::Deserialize)]
        struct Body {
            cfg: Cfg,
        }
        #[derive(Debug, PartialEq, serde::Deserialize)]
        struct Cfg {
            k: String,
            n: i64,
        }
        let specs = [FormSpec {
            name: "cfg",
            style: Style::Form,
            explode: false,
            array: Some(false),
            object: Some(true),
        }];
        let body = form_body(&json!({"cfg": {"k": "v"}}), &specs);
        assert_eq!(body, "cfg=k%2Cv");
        assert_eq!(query_object(&body, &specs), json!({"cfg": {"k": "v"}}));

        // A member that is not a string is re-read as the value it spells.
        let body = form_body(&json!({"cfg": {"k": "v", "n": 1}}), &specs);
        let reading = Reading::Object {
            members: &[(
                "cfg",
                Reading::Object {
                    members: &[("k", Reading::Keep), ("n", Reading::Spelled)],
                    others: &Reading::Spelled,
                },
            )],
            others: &Reading::Spelled,
        };
        let read: Body = typed(query_object(&body, &specs), &reading)?;
        assert_eq!(
            read,
            Body {
                cfg: Cfg {
                    k: "v".to_owned(),
                    n: 1,
                },
            }
        );

        // A row the schema says nothing about keeps the JSON spelling its reader can rebuild.
        let unknown = [FormSpec {
            object: None,
            ..specs[0]
        }];
        let body = form_body(&json!({"cfg": {"k": "v"}}), &unknown);
        assert_eq!(
            query_object(&body, &unknown),
            json!({"cfg": r#"{"k":"v"}"#})
        );
    }

    /// A flat `form` object member keeps the text of its string members while its other members
    /// are re-read, because the plan reaches into the member (#120).
    #[test_util::test]
    fn a_flat_form_object_member_keeps_its_string_members() {
        #[derive(Debug, PartialEq, serde::Deserialize)]
        struct Body {
            payload: Payload,
        }
        #[derive(Debug, PartialEq, serde::Deserialize)]
        struct Payload {
            label: String,
            count: i64,
        }
        let specs = [FormSpec {
            name: "payload",
            style: Style::Form,
            explode: false,
            array: Some(false),
            object: Some(true),
        }];
        let reading = Reading::Object {
            members: &[(
                "payload",
                Reading::Object {
                    members: &[("label", Reading::Keep), ("count", Reading::Spelled)],
                    others: &Reading::Spelled,
                },
            )],
            others: &Reading::Spelled,
        };
        let read: Body = typed(query_object("payload=label,true,count,4", &specs), &reading)?;
        assert_eq!(
            read,
            Body {
                payload: Payload {
                    label: "true".to_owned(),
                    count: 4,
                },
            }
        );
    }

    /// A form member captured by `additionalProperties` is read by the capture's value type, so
    /// a captured string that spells a boolean stays a string beside a declared integer (#119).
    #[test_util::test]
    fn a_captured_form_member_is_read_by_its_value_type() {
        #[derive(Debug, PartialEq, serde::Deserialize)]
        struct Labels {
            count: i64,
            #[serde(flatten)]
            extra: BTreeMap<String, String>,
        }
        #[derive(Debug, PartialEq, serde::Deserialize)]
        struct Counts {
            count: i64,
            #[serde(flatten)]
            extra: BTreeMap<String, i64>,
        }
        let specs = [FormSpec {
            name: "count",
            style: Style::Form,
            explode: true,
            array: Some(false),
            object: Some(false),
        }];
        let arrived = query_object("count=4&extra=true", &specs);

        // Captured strings keep their text.
        let labels: Labels = typed(
            arrived,
            &Reading::Object {
                members: &[("count", Reading::Spelled)],
                others: &Reading::Keep,
            },
        )?;
        assert_eq!(
            labels,
            Labels {
                count: 4,
                extra: [("extra".to_owned(), "true".to_owned())].into(),
            }
        );

        // Captured integers are still the numbers their text spells.
        let counts: Counts = typed(
            query_object("count=4&extra=7", &specs),
            &Reading::Object {
                members: &[("count", Reading::Spelled)],
                others: &Reading::Spelled,
            },
        )?;
        assert_eq!(counts.extra, BTreeMap::from([("extra".to_owned(), 7)]));
    }

    /// A `deepObject` parameter's captured members are read by the capture's value type too.
    #[test_util::test]
    fn a_captured_deep_object_member_is_read_by_its_value_type() {
        #[derive(Debug, PartialEq, serde::Deserialize)]
        struct Filter {
            count: i64,
            #[serde(flatten)]
            extra: BTreeMap<String, String>,
        }
        let row = QueryRow {
            style: Style::DeepObject,
            explode: true,
            array: Some(false),
            reserved: false,
            object: true,
        };
        let found = from_query("p[count]=4&p[extra]=true", "p", row);
        let filter: Filter = super::super::serve::read(
            Ok::<_, std::convert::Infallible>(found),
            "p",
            true,
            "listPets",
            &Reading::Object {
                members: &[("count", Reading::Spelled)],
                others: &Reading::Keep,
            },
        )?;
        assert_eq!(
            filter,
            Filter {
                count: 4,
                extra: [("extra".to_owned(), "true".to_owned())].into(),
            }
        );
    }

    /// A captured list in a form body travels as raw occurrences, one per element, so a single
    /// element that happens to spell JSON is still that one element.
    #[test_util::test]
    fn a_captured_form_list_round_trips_as_raw_occurrences() {
        #[derive(Debug, PartialEq, serde::Deserialize)]
        struct Body {
            #[serde(flatten)]
            extra: BTreeMap<String, Vec<String>>,
        }
        let reading = Reading::Object {
            members: &[],
            others: &Reading::Items(&Reading::Keep),
        };
        for elements in [vec!["[]"], vec!["a", "[]"]] {
            let body = form_body(&json!({ "tags": elements }), &[]);
            let read: Body = typed(query_object(&body, &[]), &reading)?;
            assert_eq!(
                read.extra,
                BTreeMap::from([(
                    "tags".to_owned(),
                    elements
                        .iter()
                        .map(|element| (*element).to_owned())
                        .collect()
                )]),
                "{body}"
            );
        }
    }

    /// A tuple parameter mixing a string and an integer keeps the string's text and re-reads the
    /// integer, position by position.
    #[test_util::test]
    fn a_mixed_tuple_parameter_round_trips() {
        let row = QueryRow {
            style: Style::Form,
            explode: true,
            array: Some(true),
            reserved: false,
            object: false,
        };
        let pairs = query_pairs("p", &json!(["9", 4]), Style::Form, true);
        let query = pairs
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect::<Vec<_>>()
            .join("&");
        assert_eq!(query, "p=9&p=4");
        let pair: (String, i64) = super::super::serve::read(
            Ok::<_, std::convert::Infallible>(from_query(&query, "p", row)),
            "p",
            true,
            "listPets",
            &Reading::Tuple(&[Reading::Keep, Reading::Spelled]),
        )?;
        assert_eq!(pair, ("9".to_owned(), 4));
    }

    /// Objects within a `deepObject` go on in brackets, and a list in one is its JSON text.
    #[test]
    fn a_nested_deep_object_round_trips_in_brackets() {
        let filter = json!({
            "ids": [1, 2], "made": {"by": {"id": 7}, "gone": null}, "none": {"a": null}, "s": "q",
        });
        let pairs = query_pairs("filter", &filter, Style::DeepObject, true);
        let spelled: Vec<String> = pairs
            .iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect();
        assert_eq!(
            spelled,
            [
                "filter[ids]=[1,2]",
                "filter[made][by][id]=7",
                "filter[none]={}",
                "filter[s]=q"
            ]
        );
        assert_eq!(
            from_query(&spelled.join("&"), "filter", DEEP),
            Some(json!({"ids": "[1,2]", "made": {"by": {"id": "7"}}, "none": "{}", "s": "q"}))
        );
    }

    /// The sender writes the keys, so they can contradict each other and nest without end.
    #[test]
    fn a_bracketed_key_is_read_whatever_it_says() {
        for (query, expected) in [
            ("p[a]=1&p[a][b]=2", json!({"a": {"b": "2"}})),
            ("p[a][b]=2&p[a]=1", json!({"a": "1"})),
            ("p[]=1&p[a=2&px[a]=3", json!({"": "1"})),
        ] {
            assert_eq!(from_query(query, "p", DEEP), Some(expected), "{query}");
        }

        let deep = format!("p{}=1", "[a]".repeat(100_000));
        let mut depth = 0;
        let mut value = from_query(&deep, "p", DEEP).unwrap_or_default();
        while let Some(inner) = value.get_mut("a").map(serde_json::Value::take) {
            depth += 1;
            value = inner;
        }
        assert_eq!(depth, super::BRACKET_LEVELS - 1);
    }

    /// Two bytes ask for an object, so a request that asks for a million gets some thousand.
    #[test]
    fn brackets_ask_for_a_limited_number_of_objects() {
        let body: String = (0..5_000)
            .map(|index| format!("m[{index}]{}=v&", "[a]".repeat(30)))
            .collect::<Vec<_>>()
            .concat();
        let specs = [FormSpec {
            name: "m",
            style: Style::DeepObject,
            explode: true,
            array: Some(false),
            object: Some(true),
        }];
        let value = query_object(&body, &specs);
        let objects = value.to_string().matches('{').count();
        assert!(objects <= super::BRACKET_OBJECTS + 2, "{objects}");
        // What follows is still there, under its own name.
        assert_eq!(
            value["m"].as_object().map(serde_json::Map::len),
            Some(5_000)
        );
    }

    /// A value or a list of them: more than one occurrence is the list.
    #[test]
    fn what_arrives_decides_between_a_scalar_and_an_array() {
        for (query, style, explode, expected) in [
            ("u=x", Style::Form, true, json!("x")),
            ("u=x&u=y", Style::Form, true, json!(["x", "y"])),
            ("u=x,y", Style::Form, false, json!("x,y")),
            ("u=x&u=y", Style::Form, false, json!(["x", "y"])),
        ] {
            let row = QueryRow {
                style,
                explode,
                array: None,
                reserved: false,
                object: false,
            };
            assert_eq!(from_query(query, "u", row), Some(expected), "{query}");
        }
    }

    /// The key on the wire is `meta[k]`, and the row's is `meta`.
    #[test]
    fn a_deep_object_member_of_a_form_body_round_trips() {
        let specs = [FormSpec {
            name: "meta",
            style: Style::DeepObject,
            explode: true,
            array: Some(false),
            object: Some(true),
        }];
        let value = json!({"a": "b", "meta": {"k": "v", "in": {"n": "1"}}});
        let body = form_body(&value, &specs);
        assert_eq!(body, "a=b&meta%5Bin%5D%5Bn%5D=1&meta%5Bk%5D=v");
        assert_eq!(query_object(&body, &specs), value);
    }

    /// A non-exploded `form` object alternates its members' names and values in one pair.
    #[test]
    fn a_flat_form_object_is_read_back_into_its_members() {
        assert_eq!(
            super::from_query(
                "color=R,100,G,200",
                "color",
                super::QueryRow {
                    style: Style::Form,
                    explode: false,
                    array: Some(false),
                    reserved: false,
                    object: true,
                },
            ),
            Some(json!({"R": "100", "G": "200"}))
        );
    }

    #[test]
    fn a_scalar_query_parameter_is_one_pair_with_no_json_quoting() {
        assert_eq!(
            query_pairs("tag", &json!("cat"), Style::Form, true),
            [("tag".to_owned(), "cat".to_owned())]
        );
        assert_eq!(
            query_pairs("limit", &json!(20), Style::Form, true),
            [("limit".to_owned(), "20".to_owned())]
        );
        // An absent value contributes nothing at all, rather than an empty pair.
        assert_eq!(query_pairs("tag", &json!(null), Style::Form, true), []);
    }

    #[test]
    fn an_array_explodes_or_joins_by_its_style() {
        let items = json!(["a", "b"]);
        assert_eq!(
            query_pairs("t", &items, Style::Form, true),
            [
                ("t".to_owned(), "a".to_owned()),
                ("t".to_owned(), "b".to_owned())
            ]
        );
        assert_eq!(
            query_pairs("t", &items, Style::Form, false),
            [("t".to_owned(), "a,b".to_owned())]
        );
        assert_eq!(
            query_pairs("t", &items, Style::SpaceDelimited, false),
            [("t".to_owned(), "a b".to_owned())]
        );
        assert_eq!(
            query_pairs("t", &items, Style::PipeDelimited, false),
            [("t".to_owned(), "a|b".to_owned())]
        );
    }

    #[test]
    fn an_object_keeps_its_member_names_addressable_under_deep_object() {
        let value = json!({"lat": 1, "lon": 2});
        assert_eq!(
            query_pairs("at", &value, Style::DeepObject, true),
            [
                ("at[lat]".to_owned(), "1".to_owned()),
                ("at[lon]".to_owned(), "2".to_owned())
            ]
        );
        // Exploded form drops the parameter name; unexploded form flattens into one pair.
        assert_eq!(
            query_pairs("at", &value, Style::Form, true),
            [
                ("lat".to_owned(), "1".to_owned()),
                ("lon".to_owned(), "2".to_owned())
            ]
        );
        assert_eq!(
            query_pairs("at", &value, Style::Form, false),
            [("at".to_owned(), "lat,1,lon,2".to_owned())]
        );
    }

    #[test]
    fn a_path_segment_is_encoded_and_prefixed_by_its_style() {
        assert_eq!(path_segment(&json!("a b"), Style::Simple, false), "a%20b");
        assert_eq!(path_segment(&json!("x"), Style::Label, false), ".x");
        assert_eq!(path_segment(&json!(["a", "b"]), Style::Label, true), ".a.b");
        assert_eq!(
            path_segment(&json!(["a", "b"]), Style::Simple, false),
            "a,b"
        );
        // A slash inside a value must not become a path separator.
        assert_eq!(path_segment(&json!("a/b"), Style::Simple, false), "a%2Fb");
    }

    #[test]
    fn a_matrix_segment_names_its_parameter() {
        assert_eq!(matrix_segment("id", &json!("x"), false), ";id=x");
        assert_eq!(matrix_segment("id", &json!(["a", "b"]), true), ";id=a;id=b");
        assert_eq!(matrix_segment("id", &json!(["a", "b"]), false), ";id=a,b");
    }

    #[test]
    fn a_header_is_comma_separated_and_never_percent_encoded() {
        assert_eq!(header_value(&json!("a b"), false), "a b");
        assert_eq!(header_value(&json!(["a", "b"]), false), "a,b");
        assert_eq!(header_value(&json!({"k": "v"}), true), "k=v");
        assert_eq!(header_value(&json!({"k": "v"}), false), "k,v");
        assert_eq!(cookie_pair("session", &json!("abc")), "session=abc");
    }

    #[test]
    fn encoding_covers_everything_outside_the_unreserved_set() {
        assert_eq!(encode("azAZ09-._~"), "azAZ09-._~");
        assert_eq!(encode("a&b=c?d#e"), "a%26b%3Dc%3Fd%23e");
        // Multi-byte input is encoded byte by byte, which is what a URL carries.
        assert_eq!(encode("é"), "%C3%A9");
    }

    /// Encode a parameter the way a generated client does, then read it the way a generated server
    /// does, and assert the row survives the round trip.
    fn round_trip(
        value: &json_types::Value,
        style: Style,
        explode: bool,
    ) -> Option<json_types::Value> {
        let query = query_pairs("p", value, style, explode)
            .iter()
            .map(|(name, value)| format!("{}={}", encode(name), encode(value)))
            .collect::<Vec<_>>()
            .join("&");
        super::from_query(
            &query,
            "p",
            super::QueryRow {
                style,
                explode,
                array: Some(value.is_array()),
                reserved: false,
                object: false,
            },
        )
    }

    use serde_json as json_types;

    #[test]
    fn every_style_row_survives_the_client_writing_it_and_the_server_reading_it() {
        // The one assertion that makes the table a table rather than two lists. Values come back as
        // strings because a query string has no types — what a parameter *is* comes from the
        // schema, and `read` asks serde for it afterwards.
        assert_eq!(
            round_trip(&json!("plain value"), Style::Form, true),
            Some(json!("plain value"))
        );
        assert_eq!(
            round_trip(&json!(["a", "b"]), Style::Form, true),
            Some(json!(["a", "b"]))
        );
        assert_eq!(
            round_trip(&json!(["a", "b"]), Style::SpaceDelimited, false),
            Some(json!(["a", "b"]))
        );
        assert_eq!(
            round_trip(&json!(["a", "b"]), Style::PipeDelimited, false),
            Some(json!(["a", "b"]))
        );
        assert_eq!(
            round_trip(&json!({"x": "1", "y": "2"}), Style::DeepObject, true),
            Some(json!({"x": "1", "y": "2"}))
        );
    }

    #[test]
    fn every_path_row_survives_the_client_writing_it_and_the_server_reading_it() {
        // The client writes the segment, axum percent-decodes it once, the reader inverts the
        // row. Matrix goes through the segment writer that names the parameter.
        let read = |value: &json_types::Value, style, explode| {
            let written = match style {
                Style::Matrix => super::matrix_segment("p", value, explode),
                _ => super::path_segment(value, style, explode),
            };
            let decoded = super::decode_percent(&written);
            super::from_path(
                &decoded,
                "p",
                style,
                explode,
                value.is_array(),
                value.is_object(),
            )
        };
        assert_eq!(read(&json!("a b"), Style::Simple, false), json!("a b"));
        assert_eq!(
            read(&json!(["a", "b"]), Style::Simple, false),
            json!(["a", "b"])
        );
        assert_eq!(
            read(&json!(["a", "b"]), Style::Simple, true),
            json!(["a", "b"])
        );
        assert_eq!(
            read(&json!({"x": "1", "y": "2"}), Style::Simple, false),
            json!({"x": "1", "y": "2"})
        );
        assert_eq!(
            read(&json!({"x": "1", "y": "2"}), Style::Simple, true),
            json!({"x": "1", "y": "2"})
        );
        assert_eq!(read(&json!("v"), Style::Label, false), json!("v"));
        assert_eq!(
            read(&json!(["a", "b"]), Style::Label, false),
            json!(["a", "b"])
        );
        assert_eq!(
            read(&json!(["a", "b"]), Style::Label, true),
            json!(["a", "b"])
        );
        assert_eq!(read(&json!("v"), Style::Matrix, false), json!("v"));
        assert_eq!(
            read(&json!(["a", "b"]), Style::Matrix, false),
            json!(["a", "b"])
        );
        assert_eq!(
            read(&json!(["a", "b"]), Style::Matrix, true),
            json!(["a", "b"])
        );
        assert_eq!(
            read(&json!({"x": "1", "y": "2"}), Style::Matrix, true),
            json!({"x": "1", "y": "2"})
        );
    }

    #[test]
    fn every_header_shape_survives_the_client_writing_it_and_the_server_reading_it() {
        let read = |value: &json_types::Value, explode| {
            let written = super::header_value(value, explode);
            super::from_header(&written, explode, value.is_array(), value.is_object())
        };
        assert_eq!(read(&json!("plain"), false), json!("plain"));
        assert_eq!(read(&json!(["a", "b"]), false), json!(["a", "b"]));
        assert_eq!(
            read(&json!({"x": "1", "y": "2"}), true),
            json!({"x": "1", "y": "2"})
        );
        assert_eq!(
            read(&json!({"x": "1", "y": "2"}), false),
            json!({"x": "1", "y": "2"})
        );
        // RFC 7230 list syntax: a foreign client may put a space after each comma.
        assert_eq!(
            super::from_header("assistants-v2, file-search", false, true, false),
            json!(["assistants-v2", "file-search"])
        );
    }

    #[test_util::test]
    fn a_cookie_value_cannot_spell_another_cookie_and_round_trips_exactly() {
        // The writer encodes what RFC 6265 forbids, so `; admin=true` stays inside one value…
        let written = cookie_pair("session", &json!("safe; admin=true"));
        assert_eq!(written, "session=safe%3B%20admin%3Dtrue");
        // …and the generated server's reader undoes exactly that.
        let (_, value) = written.split_once('=').ok_or_eyre("a pair")?;
        assert_eq!(
            super::from_cookie(value, false, false),
            json!("safe; admin=true")
        );
        // Encoded elements make cookie arrays fully invertible: a comma inside an element is
        // `%2C`, unlike the path case where the decode happens before the reader runs.
        let written = cookie_pair("ids", &json!(["a,b", "c"]));
        let (_, value) = written.split_once('=').ok_or_eyre("a pair")?;
        assert_eq!(super::from_cookie(value, true, false), json!(["a,b", "c"]));
        let written = cookie_pair("prefs", &json!({"x": "1", "y": "2"}));
        let (_, value) = written.split_once('=').ok_or_eyre("a pair")?;
        assert_eq!(
            super::from_cookie(value, false, true),
            json!({"x": "1", "y": "2"})
        );
    }

    #[test]
    fn a_parameter_the_query_never_carried_is_absent_rather_than_empty() {
        // The distinction the whole optional-parameter rule rests on: a server has to tell "not
        // sent" from "sent empty", and only `None` says the first.
        assert_eq!(
            super::from_query(
                "",
                "p",
                super::QueryRow {
                    style: Style::Form,
                    explode: true,
                    array: Some(false),
                    reserved: false,
                    object: false
                }
            ),
            None
        );
        assert_eq!(
            super::from_query(
                "q=1",
                "p",
                super::QueryRow {
                    style: Style::Form,
                    explode: true,
                    array: Some(false),
                    reserved: false,
                    object: false
                }
            ),
            None
        );
        assert_eq!(
            super::from_query(
                "p=",
                "p",
                super::QueryRow {
                    style: Style::Form,
                    explode: true,
                    array: Some(false),
                    reserved: false,
                    object: false
                }
            ),
            Some(json!(""))
        );
    }

    #[test]
    fn what_arrives_percent_encoded_comes_back_as_it_was_written() {
        assert_eq!(
            super::from_query(
                "p=a%20b%26c",
                "p",
                super::QueryRow {
                    style: Style::Form,
                    explode: true,
                    array: Some(false),
                    reserved: false,
                    object: false
                }
            ),
            Some(json!("a b&c"))
        );
        // `+` is the older spelling of a space. progeny writes `%20` and reads both, because what
        // arrives was written by somebody else's client.
        assert_eq!(
            super::from_query(
                "p=a+b",
                "p",
                super::QueryRow {
                    style: Style::Form,
                    explode: true,
                    array: Some(false),
                    reserved: false,
                    object: false
                }
            ),
            Some(json!("a b"))
        );
        assert_eq!(
            super::from_query(
                "p=100%25",
                "p",
                super::QueryRow {
                    style: Style::Form,
                    explode: true,
                    array: Some(false),
                    reserved: false,
                    object: false
                }
            ),
            Some(json!("100%"))
        );
        // A `%` that is not an escape is a `%`, which is the only alternative to refusing.
        assert_eq!(
            super::from_query(
                "p=50%zz",
                "p",
                super::QueryRow {
                    style: Style::Form,
                    explode: true,
                    array: Some(false),
                    reserved: false,
                    object: false
                }
            ),
            Some(json!("50%zz"))
        );
    }

    #[test_util::test]
    fn a_form_body_of_many_members_decodes_in_one_pass() {
        // The fix is structural — split once, group once — and this pins its semantics on a
        // body large enough that the old per-name re-parse took seconds of CPU per request,
        // unauthenticated and inside the byte ceiling.
        let query: String = (0..20_000)
            .map(|index| format!("k{index}=v{index}"))
            .collect::<Vec<_>>()
            .join("&");
        let value = super::query_object(&query, &[]);
        let members = value.as_object().ok_or_eyre("an object")?;
        assert_eq!(members.len(), 20_000);
        assert_eq!(
            members.get("k19999").and_then(serde_json::Value::as_str),
            Some("v19999")
        );
    }

    #[test]
    fn a_form_body_is_a_query_string_in_the_body_position() {
        assert_eq!(
            form_body(
                &json!({"grant_type": "client_credentials", "scope": "read"}),
                &[]
            ),
            "grant_type=client_credentials&scope=read"
        );
        // Every value is encoded, which is the difference from the query case: there the HTTP
        // client does it, and here there is no client between this and the socket.
        assert_eq!(
            form_body(&json!({"redirect uri": "https://example.test/cb?a=1"}), &[]),
            "redirect%20uri=https%3A%2F%2Fexample.test%2Fcb%3Fa%3D1"
        );
    }

    #[test]
    fn a_form_bodys_array_explodes_by_default() {
        assert_eq!(form_body(&json!({"tag": ["a", "b"]}), &[]), "tag=a&tag=b");
    }

    #[test]
    fn a_form_bodys_encoding_selects_a_style_row() {
        // The one corpus body that declares `encoding` on a form body sets `style` and `explode`,
        // and this is what that declaration has to do.
        let specs = [FormSpec {
            name: "tag",
            style: Style::SpaceDelimited,
            explode: false,
            array: Some(true),
            object: None,
        }];
        assert_eq!(form_body(&json!({"tag": ["a", "b"]}), &specs), "tag=a%20b");
    }

    /// A row that does not know the member's shape hands the question back to repetition.
    ///
    /// An `encoding` entry can name a member the schema only captures through
    /// `additionalProperties`, so the row carries `style` and `explode` and no shape. A guessed
    /// `array: false` here made the reader keep only the first occurrence — adding an `encoding`
    /// entry to a document silently dropped data its absence had preserved.
    #[test]
    fn a_spec_without_a_shape_lets_repetition_decide() {
        let specs = [FormSpec {
            name: "tag",
            style: Style::Form,
            explode: true,
            array: None,
            object: None,
        }];
        assert_eq!(
            query_object("tag=a&tag=b", &specs),
            json!({"tag": ["a", "b"]})
        );
        assert_eq!(query_object("tag=a", &specs), json!({"tag": "a"}));
    }

    /// An object member keeps its name on the wire, holding its JSON.
    ///
    /// The wire probe's `posthog` find: exploding an object member wrote its *contents* under bare
    /// keys — three nested members exploded into each other, and no reader can reassemble what has
    /// no name. One pair per member, JSON for the value, is the spelling whose reader is exact.
    #[test]
    fn an_object_member_of_a_form_body_survives_as_one_pair() {
        let body = form_body(&json!({"cfg": {"a": 1}, "name": "x"}), &[]);
        assert_eq!(body, "cfg=%7B%22a%22%3A1%7D&name=x");
        let read = super::query_object(&body, &[]);
        assert_eq!(read["cfg"], json!(r#"{"a":1}"#));
        assert_eq!(read["name"], json!("x"));
    }

    #[test]
    fn a_null_member_is_absent_from_a_form_body() {
        // Same rule as a query parameter, and for the same reason: a server cannot tell an empty
        // value from an unset one.
        assert_eq!(form_body(&json!({"a": null, "b": 1}), &[]), "b=1");
    }

    #[test]
    fn a_form_body_that_is_not_an_object_is_empty() {
        assert_eq!(form_body(&json!([1, 2]), &[]), "");
        assert_eq!(form_body(&json!("text"), &[]), "");
    }
}

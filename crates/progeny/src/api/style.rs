//! The parameter style table, as a fallible classifier.
//!
//! OpenAPI defines serialization for a *subset* of (location, style, explode, shape)
//! combinations and leaves the rest undefined. A generator that picked something reasonable for
//! the undefined ones would be inventing wire format, which is the forbidden failure mode aimed at
//! the request line, so this refuses instead and the tolerance policy decides what that costs:
//! an optional parameter is omitted, a required one takes its operation with it.
//!
//! *Enforcement:* [`StyleContract`] has no public constructor. A renderer cannot be handed a
//! (location, style) pair that was never classified, because there is no way to build one.

use crate::diag::{Action, BreakageClass, Ctx, Diagnostic, JsonPointer};
use crate::doc::Parameter;

/// Where a parameter rides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Location {
    Path,
    Query,
    Header,
    Cookie,
}

impl Location {
    fn parse(text: &str) -> Option<Self> {
        match text {
            "path" => Some(Self::Path),
            "query" => Some(Self::Query),
            "header" => Some(Self::Header),
            "cookie" => Some(Self::Cookie),
            _ => None,
        }
    }

    /// The style a location uses when the document names none.
    fn default_style(self) -> Style {
        match self {
            Self::Query | Self::Cookie => Style::Form,
            Self::Path | Self::Header => Style::Simple,
        }
    }

    pub(crate) fn slug(self) -> &'static str {
        match self {
            Self::Path => "path",
            Self::Query => "query",
            Self::Header => "header",
            Self::Cookie => "cookie",
        }
    }
}

/// A serialization style OpenAPI names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(test, derive(strum::VariantArray))]
pub(crate) enum Style {
    Form,
    Simple,
    Label,
    Matrix,
    SpaceDelimited,
    PipeDelimited,
    DeepObject,
}

impl Style {
    fn parse(text: &str) -> Option<Self> {
        match text {
            "form" => Some(Self::Form),
            "simple" => Some(Self::Simple),
            "label" => Some(Self::Label),
            "matrix" => Some(Self::Matrix),
            "spaceDelimited" => Some(Self::SpaceDelimited),
            "pipeDelimited" => Some(Self::PipeDelimited),
            "deepObject" => Some(Self::DeepObject),
            _ => None,
        }
    }

    /// Whether `explode` defaults on for this style.
    fn explodes_by_default(self) -> bool {
        self == Self::Form
    }
}

/// The shapes a parameter value can have, as far as serialization cares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum ParamShape {
    Primitive,
    Array,
    /// A union of the two, such as one value or a list of them.
    PrimitiveOrArray,
    Object,
}

impl ParamShape {
    /// Whether a value is an array, or `None` where it can also be a scalar, so that only what
    /// arrives can say.
    pub(crate) fn array(self) -> Option<bool> {
        match self {
            Self::Array => Some(true),
            Self::PrimitiveOrArray => None,
            Self::Primitive | Self::Object => Some(false),
        }
    }
}

/// A (location, style, explode, shape) combination OpenAPI defines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct StyleContract {
    location: Location,
    style: Style,
    explode: bool,
    shape: ParamShape,
    /// `allowReserved: true` — the value's RFC 3986 reserved characters go on the wire
    /// unencoded. Defined by OpenAPI for query parameters only; false everywhere else.
    allow_reserved: bool,
    /// The parameter is declared with a JSON `content` rather than a `schema`: its value is one
    /// JSON document, written as its text.
    content: bool,
}

impl StyleContract {
    pub(crate) fn location(self) -> Location {
        self.location
    }

    pub(crate) fn style(self) -> Style {
        self.style
    }

    pub(crate) fn shape(self) -> ParamShape {
        self.shape
    }

    /// Whether the schema says this parameter is an array — the fact the reading side cannot
    /// recover from the wire, because `ids=a,b` under non-exploded `form` is byte-identical to a
    /// scalar containing a comma.
    pub(crate) fn array(self) -> bool {
        matches!(self.shape, ParamShape::Array)
    }

    /// Whether this parameter's name never reaches the wire: an exploded `form` object writes each
    /// member as its own query key, so a reader looking the parameter up by name finds nothing —
    /// the grouping is erased by the encoding itself, not by any defect in the reader.
    pub(crate) fn erased_by_explosion(self) -> bool {
        matches!(
            (self.style, self.explode, self.shape),
            (Style::Form, true, ParamShape::Object)
        )
    }

    /// Whether the schema says this parameter is an object — like [`Self::array`], a fact the
    /// wire alone cannot recover.
    pub(crate) fn object(self) -> bool {
        matches!(self.shape, ParamShape::Object)
    }

    pub(crate) fn explode(self) -> bool {
        self.explode
    }

    pub(crate) fn allow_reserved(self) -> bool {
        self.allow_reserved
    }

    pub(crate) fn content(self) -> bool {
        self.content
    }
}

/// Why a parameter has no defined serialization.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{detail}")]
pub(crate) struct Undefined {
    pub(crate) detail: String,
}

/// Classify one parameter, or say why it cannot be.
pub(crate) fn classify(
    parameter: &Parameter,
    shape: ParamShape,
) -> Result<StyleContract, Undefined> {
    if parameter
        .name
        .as_deref()
        .unwrap_or_default()
        .trim()
        .is_empty()
    {
        return Err(Undefined {
            detail: "the parameter declares no `name`, so nothing says what to call it on the wire"
                .to_owned(),
        });
    }
    let Some(written) = parameter.location.as_deref() else {
        return Err(Undefined {
            detail: "the parameter declares no `in`, so there is nowhere to put it".to_owned(),
        });
    };
    let Some(location) = Location::parse(written) else {
        return Err(Undefined {
            detail: format!(
                "`in: {written}` is not one of the four locations OpenAPI defines, so there is no \
                 rule for how the value reaches the server"
            ),
        });
    };

    let style = match parameter.style.as_deref() {
        None => location.default_style(),
        Some(written) => match Style::parse(written) {
            Some(style) => style,
            None => {
                return Err(Undefined {
                    detail: format!("`style: {written}` is not a style OpenAPI defines"),
                });
            }
        },
    };
    let explode = parameter
        .explode
        .unwrap_or_else(|| style.explodes_by_default());

    if !defined(location, style, shape) {
        return Err(Undefined {
            detail: format!(
                "OpenAPI leaves `style: {}` on {} parameters undefined for this value's shape",
                name(style),
                location.slug()
            ),
        });
    }
    Ok(StyleContract {
        location,
        style,
        explode,
        shape,
        allow_reserved: location == Location::Query && parameter.allow_reserved == Some(true),
        content: json_content(parameter),
    })
}

/// Whether a parameter is declared with a JSON `content` in place of a `schema`.
///
/// Not in the path, whose segments keep the style serialization: a document there would be
/// written segment by segment and read back as one.
pub(crate) fn json_content(parameter: &Parameter) -> bool {
    parameter.location.as_deref() != Some("path")
        && parameter.schema.is_none()
        && parameter.content.as_ref().is_some_and(|content| {
            content
                .keys()
                .any(|media| crate::doc::is_json_media_type(media))
        })
}

/// Classify one member of an `application/x-www-form-urlencoded` body's `encoding`.
///
/// A form body is a query string in the body position, so its members answer to the query row of
/// the same table — which is why this asks that table rather than carrying rules of its own. The
/// value's shape is unknown here (the member's type is a fact about the body type, not about the
/// encoding entry), so the shape is not consulted: what an `encoding` can say is `style` and
/// `explode`, and a style the query location does not define at all is refused.
pub(crate) fn form_member(
    encoding: &crate::doc::Encoding,
    at: &JsonPointer,
    ctx: &mut Ctx,
) -> Option<(Style, bool)> {
    let style = match encoding.style.as_deref() {
        None => Style::Form,
        Some(written) => {
            let Some(style) = Style::parse(written) else {
                ctx.report(Diagnostic::new(
                    BreakageClass::QuerySerializationStyle,
                    Action::Degrade,
                    at.clone(),
                    format!(
                        "`style: {written}` is not a style OpenAPI defines; the member is encoded \
                         as exploded `form`, which is what a form body defaults to"
                    ),
                ));
                return None;
            };
            style
        }
    };
    // Every query style is defined for *some* shape; one defined for none would have no reading at
    // all in a form body either.
    if !matches!(
        style,
        Style::Form | Style::SpaceDelimited | Style::PipeDelimited | Style::DeepObject
    ) {
        ctx.report(Diagnostic::new(
            BreakageClass::QuerySerializationStyle,
            Action::Degrade,
            at.clone(),
            format!(
                "OpenAPI defines no `style: {}` for a form body's members; the member is encoded \
                 as exploded `form`",
                name(style)
            ),
        ));
        return None;
    }
    Some((
        style,
        encoding
            .explode
            .unwrap_or_else(|| style.explodes_by_default()),
    ))
}

/// The table itself: which (location, style, shape) triples OpenAPI defines.
///
/// One arm per location rather than a lookup structure, so that a combination nobody thought about
/// is a missing arm the compiler complains about rather than a lookup that returns nothing and is
/// read as "undefined".
fn defined(location: Location, style: Style, shape: ParamShape) -> bool {
    match location {
        // `label` and `matrix` are defined for every shape; `simple` is not defined for objects
        // in a way that round-trips, but it is universally used for them and the encoding is
        // unambiguous, so it is admitted.
        Location::Path => matches!(style, Style::Simple | Style::Label | Style::Matrix),
        Location::Query => match style {
            Style::Form => true,
            // Both are defined only for arrays: there is no rule for joining an object's members
            // with a space.
            Style::SpaceDelimited | Style::PipeDelimited => {
                matches!(shape, ParamShape::Array | ParamShape::PrimitiveOrArray)
            }
            // Defined for objects alone, and the one style whose array form the specification
            // explicitly declines to define.
            Style::DeepObject => shape == ParamShape::Object,
            Style::Simple | Style::Label | Style::Matrix => false,
        },
        // A header carries no brackets and no repetition rules, so only the flat style applies.
        Location::Header => style == Style::Simple,
        // A cookie is a form-encoded pair inside one header. Exploding it would mean writing
        // several `Cookie` headers for one parameter, which no specification rule covers.
        Location::Cookie => style == Style::Form,
    }
}

fn name(style: Style) -> &'static str {
    match style {
        Style::Form => "form",
        Style::Simple => "simple",
        Style::Label => "label",
        Style::Matrix => "matrix",
        Style::SpaceDelimited => "spaceDelimited",
        Style::PipeDelimited => "pipeDelimited",
        Style::DeepObject => "deepObject",
    }
}

#[cfg(test)]
mod tests {
    use super::{Location, ParamShape, Style, classify};
    use crate::doc::Parameter;
    use color_eyre::eyre::{self, OptionExt as _};

    fn parameter(location: &str, style: Option<&str>, explode: Option<bool>) -> Parameter {
        Parameter {
            name: Some("thing".to_owned()),
            location: Some(location.to_owned()),
            style: style.map(ToOwned::to_owned),
            explode,
            ..Parameter::default()
        }
    }

    #[test_util::test]
    fn a_location_supplies_the_style_the_document_left_out() {
        let query = classify(&parameter("query", None, None), ParamShape::Primitive)?;
        assert_eq!(query.style(), Style::Form);
        // `form` is the one style that explodes unless told otherwise.
        assert!(query.explode());

        let path = classify(&parameter("path", None, None), ParamShape::Primitive)?;
        assert_eq!(path.style(), Style::Simple);
        assert!(!path.explode());
        assert_eq!(path.location(), Location::Path);
    }

    #[test_util::test]
    fn a_combination_the_specification_leaves_undefined_is_refused_rather_than_guessed() {
        // deepObject over an array: the one combination the specification names and declines.
        let error = classify(
            &parameter("query", Some("deepObject"), None),
            ParamShape::Array,
        )
        .err()
        .ok_or_eyre("the test expects this operation to fail")?;
        assert!(error.detail.contains("deepObject"), "{error:?}");

        // spaceDelimited over an object: there is no rule for joining members with a space.
        assert!(
            classify(
                &parameter("query", Some("spaceDelimited"), None),
                ParamShape::Object
            )
            .is_err()
        );

        // A path parameter cannot use a query style.
        assert!(
            classify(
                &parameter("path", Some("form"), None),
                ParamShape::Primitive
            )
            .is_err()
        );
    }

    #[test_util::test]
    fn a_parameter_with_no_name_has_nothing_to_be_called_on_the_wire() {
        let mut nameless = parameter("query", None, None);
        nameless.name = None;
        let error = classify(&nameless, ParamShape::Primitive)
            .err()
            .ok_or_eyre("the test expects this operation to fail")?;
        assert!(error.detail.contains("no `name`"), "{error:?}");
    }

    #[test_util::test]
    fn a_location_openapi_does_not_define_is_refused_by_name() {
        // Swagger 2.0's `in: body`, which real 3.x documents still carry.
        let error = classify(&parameter("body", None, None), ParamShape::Object)
            .err()
            .ok_or_eyre("the test expects this operation to fail")?;
        assert!(error.detail.contains("in: body"), "{error:?}");
        assert!(error.detail.contains("four locations"), "{error:?}");
    }

    #[test_util::test]
    fn every_location_defines_at_least_its_own_default_style() {
        for location in ["path", "query", "header", "cookie"] {
            assert!(
                classify(&parameter(location, None, None), ParamShape::Primitive).is_ok(),
                "{location}"
            );
        }
    }
}

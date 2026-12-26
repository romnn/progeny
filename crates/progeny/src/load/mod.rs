//! The edge of the pipeline: bytes to `serde_json::Value`.
//!
//! This is the only place that touches source syntax. Everything downstream sees a
//! `serde_json::Value`, so the two source formats converge here rather than in two parsers.
//!
//! Losslessness is defined on the loaded value, not on the source text: key order and
//! whitespace carry no meaning, so the round-trip property compares values. Number *literals*
//! do carry meaning — `1` and `1.0` are different defaults to render — so they are preserved
//! exactly under the `exact-numbers` feature, which enables arbitrary-precision numbers.
//! Without it, a number the model cannot hold as written is reported, never rounded silently.

mod decimal;
mod json;
mod number;
mod yaml;

use serde_json::Value;

use crate::diag::{Action, BreakageClass, Ctx, Diagnostic, JsonPointer, RejectError, RejectKind};

/// Which syntax the document was written in.
///
/// Recorded rather than inferred from a filename because filenames lie: one corpus document
/// is served as YAML from an extensionless URL and cached as `.json`.
#[cfg(any(feature = "harness", test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SourceFormat {
    Json,
    Yaml,
}

/// A document as loaded, before any interpretation.
#[derive(Debug)]
pub(crate) struct Loaded {
    pub(crate) value: Value,
    #[cfg(any(feature = "harness", test))]
    pub(crate) format: SourceFormat,
}

/// Load a document, trying JSON and falling back to YAML.
///
/// The order is by cost, not by preference: JSON fails on the first byte of a YAML document,
/// while YAML would accept either and then have to answer the harder questions (which scalars
/// are numbers, which keys are strings) that a JSON parser answers by grammar.
pub(crate) fn load(input: &[u8], ctx: &mut Ctx) -> Result<Loaded, RejectError> {
    // A byte-order mark is legal in YAML and rejected by JSON; either way it is an encoding
    // artifact and not document content.
    let input = input.strip_prefix("\u{feff}".as_bytes()).unwrap_or(input);

    let json_error = match serde_json::from_slice::<Value>(input) {
        Ok(value) => {
            json::report_losses(input, ctx);
            return Ok(Loaded {
                value,
                #[cfg(any(feature = "harness", test))]
                format: SourceFormat::Json,
            });
        }
        Err(error) => error,
    };

    let text = std::str::from_utf8(input).map_err(|error| {
        RejectError::new(
            RejectKind::Unparsable,
            format!(
                "the document is neither JSON ({json_error}) nor UTF-8 text that could be YAML ({error})"
            ),
        )
    })?;

    match yaml::load(text, ctx) {
        Ok(value) => Ok(Loaded {
            value,
            #[cfg(any(feature = "harness", test))]
            format: SourceFormat::Yaml,
        }),
        Err(yaml_error) if yaml_error.kind() == RejectKind::Unparsable => {
            let error = RejectError::new(
                RejectKind::Unparsable,
                format!(
                    "the document parses as neither JSON ({json_error}) nor YAML ({})",
                    yaml_error.detail()
                ),
            );
            Err(match yaml_error.location() {
                Some(location) => error.at(location.clone()),
                None => error,
            })
        }
        // A YAML-specific rejection (a mapping key that is not a scalar) is a real finding
        // about a real YAML document, not a format guess gone wrong. Report it as-is.
        Err(yaml_error) => Err(yaml_error),
    }
}

/// The finding for a key at `location` that the object or mapping around it writes again.
///
/// Both formats keep the last value, so only the loader can say that there were others.
fn repeated_key(location: JsonPointer) -> Diagnostic {
    let key = location.tokens().last().cloned().unwrap_or_default();
    Diagnostic::new(
        BreakageClass::RepeatedKey,
        Action::Degrade,
        location,
        format!(
            "`{key}` is written more than once in one mapping, which YAML and OpenAPI forbid; the \
             last value is the one read, and what the earlier ones declare is discarded"
        ),
    )
}

#[cfg(test)]
mod tests {
    use color_eyre::eyre::{self, OptionExt as _};
    use serde_json::json;

    use super::{SourceFormat, load};
    use crate::diag::{Ctx, RejectKind};

    fn loaded(input: &str) -> eyre::Result<(serde_json::Value, SourceFormat)> {
        let mut ctx = Ctx::new();
        let out = load(input.as_bytes(), &mut ctx)?;
        Ok((out.value, out.format))
    }

    #[test_util::test]
    fn json_is_recognized_as_json() {
        let (value, format) = loaded(r#"{"openapi": "3.1.0"}"#)?;
        assert_eq!(format, SourceFormat::Json);
        assert_eq!(value, json!({"openapi": "3.1.0"}));
    }

    #[test_util::test]
    fn yaml_is_recognized_as_yaml() {
        let (value, format) = loaded(indoc::indoc! {"
            openapi: 3.1.0
            info:
              title: x
        "})?;
        assert_eq!(format, SourceFormat::Yaml);
        assert_eq!(value, json!({"openapi": "3.1.0", "info": {"title": "x"}}));
    }

    /// Without arbitrary precision a JSON number the model holds only roughly is reported at
    /// its pointer, escapes and array positions included.
    #[test_util::test]
    fn a_rounded_json_number_is_reported_where_it_sits() {
        if super::number::arbitrary_precision() {
            return Ok(());
        }
        let mut ctx = Ctx::new();
        let input = r#"{"a/b": [1, {"x~y": 18446744073709551616}], "exact": 1e2}"#;
        load(input.as_bytes(), &mut ctx)?;
        let found: Vec<_> = ctx
            .into_diagnostics()
            .iter()
            .map(|found| (found.class(), found.location().to_string()))
            .collect();
        assert_eq!(
            found,
            [(
                crate::diag::BreakageClass::InexactNumber,
                "/a~1b/1/x~0y".to_owned()
            )]
        );
    }

    /// The value that stays is the last one, and the report says once per key that others were
    /// there, the same way for both formats.
    #[test_util::test]
    fn a_key_written_twice_is_reported_where_it_sits() -> eyre::Result<()> {
        let json = indoc::indoc! {r#"
            {
                "paths": {"/pets": {"get": 1}, "/a/b": {}, "/pets": {"post": 1}, "/pets": {"put": 1}},
                "list": [{"n": 1.5}, {"n": null, "n": true}]
            }
        "#};
        let yaml = indoc::indoc! {"
            paths:
              /pets: {get: 1}
              /a/b: {}
              /pets: {post: 1}
              /pets: {put: 1}
            list:
              - n: 1.5
              - {n: null, n: true}
        "};
        for input in [json, yaml] {
            let mut ctx = Ctx::new();
            let value = load(input.as_bytes(), &mut ctx)?.value;
            assert_eq!(value["paths"]["/pets"], json!({"put": 1}));
            assert_eq!(value["list"][1], json!({"n": true}));
            let mut found: Vec<_> = ctx
                .into_diagnostics()
                .iter()
                .map(|found| (found.class(), found.location().to_string()))
                .collect();
            found.sort();
            assert_eq!(
                found,
                [
                    (crate::BreakageClass::RepeatedKey, "/list/1/n".to_owned()),
                    (
                        crate::BreakageClass::RepeatedKey,
                        "/paths/~1pets".to_owned()
                    ),
                ]
            );
        }
        Ok(())
    }

    /// A YAML document that is refused still says where.
    #[test_util::test]
    fn a_rejection_keeps_its_location() {
        let mut ctx = Ctx::new();
        let error = load(b"info:\n  title: *missing\n", &mut ctx)
            .err()
            .ok_or_eyre("the alias has no anchor")?;
        assert_eq!(
            error.location().map(ToString::to_string).as_deref(),
            Some("/info/title")
        );
    }

    #[test_util::test]
    fn a_byte_order_mark_is_not_document_content() {
        let (value, format) = loaded("\u{feff}{\"a\": 1}")?;
        assert_eq!(format, SourceFormat::Json);
        assert_eq!(value, json!({"a": 1}));
    }

    #[test_util::test]
    fn neither_format_reports_both_errors() {
        let mut ctx = Ctx::new();
        let error = load(b"{\"a\": [", &mut ctx)
            .err()
            .ok_or_eyre("the test expects this operation to fail")?;
        assert_eq!(error.kind(), RejectKind::Unparsable);
        assert!(error.detail().contains("JSON"), "{error}");
        assert!(error.detail().contains("YAML"), "{error}");
    }

    #[test_util::test]
    fn invalid_utf8_is_rejected_rather_than_lossily_decoded() {
        let mut ctx = Ctx::new();
        let error = load(&[0x6f, 0x6b, 0x3a, 0x20, 0xff], &mut ctx)
            .err()
            .ok_or_eyre("the test expects this operation to fail")?;
        assert_eq!(error.kind(), RejectKind::Unparsable);
    }
}

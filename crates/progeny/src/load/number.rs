//! Whether a number literal arrives in the model as the document wrote it.
//!
//! With the `exact-numbers` feature, `serde_json` keeps every literal's text, so every number is
//! exact.
//! Without it a number is an `i64`, a `u64` or an `f64`, which cannot hold an integer beyond 64
//! bits or every decimal, and a number the model rounds has to be reported rather than rounded
//! silently.
//! The test is on the [`Number`] `serde_json` actually produced, so it holds whichever of its
//! parsers ran and whether or not another crate in the build turned arbitrary precision on.

use serde_json::{Number, Value};

use super::decimal::Decimal;
use crate::diag::{Action, BreakageClass, Diagnostic, JsonPointer};

/// How a JSON number literal arrives in the model.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Held {
    /// As the document wrote it, up to spelling: `1e2` and `100.0` are one value.
    Exact(Number),
    /// As the nearest value the model can hold, which is a different number or a different kind
    /// of number.
    Rounded(Number),
    /// Not at all, because it lies beyond what the model can hold.
    Unrepresentable,
}

/// How the JSON number literal `literal` arrives in the model.
pub(super) fn hold(literal: &str) -> Held {
    let Ok(number) = serde_json::from_str::<Number>(literal) else {
        return Held::Unrepresentable;
    };
    // A literal written as an integer has to stay one, or its schema changes type.
    // Asked of the rendering rather than of `is_f64`, which arbitrary precision answers for
    // `-0` though it keeps the text.
    let held = number.to_string();
    let spelled_integral = |text: &str| !text.contains(['.', 'e', 'E']);
    if spelled_integral(literal) && !spelled_integral(&held) {
        return Held::Rounded(number);
    }
    // A literal kept as written is exact, whatever its exponent.
    // Arbitrary precision writes an exponent as `e+`, and a JSON literal has `+` only there.
    let spelling = |text: &str| text.replace('E', "e").replace('+', "");
    if spelling(&held) == spelling(literal) {
        return Held::Exact(number);
    }
    // A literal either side cannot normalize, such as one with an exponent beyond `i64`, is
    // not shown to be exact.
    match (Decimal::of(literal), Decimal::of(&held)) {
        (Some(written), Some(stored)) if written == stored => Held::Exact(number),
        _ => Held::Rounded(number),
    }
}

/// The member name a canonical number literal gives a key, the way arbitrary precision renders it.
///
/// A key is a name, so it keeps the literal rather than the value, and it is spelled the same
/// with or without arbitrary precision: an unsigned exponent gains its `+`, and `-0` is `0`.
pub(super) fn key_spelling(canonical: &str) -> String {
    if canonical == "-0" {
        return "0".to_owned();
    }
    match canonical.split_once('e') {
        Some((mantissa, exponent))
            if exponent.starts_with(|first: char| first.is_ascii_digit()) =>
        {
            format!("{mantissa}e+{exponent}")
        }
        _ => canonical.to_owned(),
    }
}

/// Whether `serde_json` keeps number literals as written in this build.
///
/// True with `exact-numbers`, and also when another crate in the build turns on
/// `arbitrary_precision`, which cargo unifies into progeny's `serde_json` too.
#[cfg(test)]
pub(super) fn arbitrary_precision() -> bool {
    serde_json::from_str::<Number>("18446744073709551616")
        .is_ok_and(|number| number.to_string() == "18446744073709551616")
}

/// The finding for a number the model holds only as `held`, the nearest value it can.
///
/// Folded on a fixed key, because the sentence names each literal and a document with a habit of
/// long decimals is one finding, not one per number.
pub(super) fn rounded(location: JsonPointer, literal: &str, held: &Value) -> Diagnostic {
    Diagnostic::new(
        BreakageClass::InexactNumber,
        Action::Degrade,
        location,
        format!(
            "`{literal}` is held as `{held}`, the nearest number progeny holds without the \
             `exact-numbers` feature"
        ),
    )
    .folded_as("inexact-number")
}

#[cfg(test)]
mod tests {
    use super::{Decimal, Held, hold};

    // Checked at run time, not by feature: another crate can turn arbitrary precision on.

    /// Spellings of one value are one decimal, zero's sign included.
    #[test]
    fn spellings_of_one_value_are_one_decimal() {
        for (one, other) in [
            ("100", "1e2"),
            ("1.0", "1"),
            ("0.30", "3e-1"),
            ("1.500", "15E-1"),
            ("0", "0.000"),
        ] {
            assert_eq!(Decimal::of(one), Decimal::of(other), "{one} and {other}");
        }
        assert_eq!(Decimal::of("-0.0"), Decimal::of("0"));
        assert_eq!(Decimal::of("0e9223372036854775808"), Decimal::of("0"));
        assert_ne!(Decimal::of("1.1"), Decimal::of("1.10000001"));
    }

    /// Without arbitrary precision, a literal that is a 64-bit integer or that `f64` renders
    /// back is exact, and anything else is rounded or beyond the model.
    #[test]
    fn a_literal_the_model_cannot_hold_is_rounded_or_beyond_it() {
        if super::arbitrary_precision() {
            return;
        }
        for literal in [
            "1",
            "-7",
            "18446744073709551615",
            "1.5",
            "1e2",
            "0.1",
            "-0.0",
        ] {
            assert!(matches!(hold(literal), Held::Exact(_)), "{literal}");
        }
        for literal in [
            "18446744073709551616",
            "0.30000000000000000000001",
            "12345678901234567890.5",
            "-0",
        ] {
            assert!(matches!(hold(literal), Held::Rounded(_)), "{literal}");
        }
        assert_eq!(hold("1e400"), Held::Unrepresentable);
        // An exponent beyond `i64` is not shown to be exact, rather than overflowing.
        assert!(matches!(hold("1.1e-9223372036854775808"), Held::Rounded(_)));
    }

    /// A key is spelled the way arbitrary precision renders its literal, in either build.
    #[test]
    fn a_key_is_spelled_as_arbitrary_precision_renders_it() {
        for (canonical, spelled) in [
            ("1e2", "1e+2"),
            ("1e-2", "1e-2"),
            ("1e02", "1e+02"),
            ("1.50e3", "1.50e+3"),
            ("-0", "0"),
            ("1.50", "1.50"),
        ] {
            assert_eq!(super::key_spelling(canonical), spelled, "{canonical}");
        }
    }

    /// With arbitrary precision every literal is held as written.
    #[test]
    fn every_literal_is_exact_with_arbitrary_precision() {
        if !super::arbitrary_precision() {
            return;
        }
        for literal in [
            "18446744073709551616",
            "0.30000000000000000000001",
            "-0",
            "1e400",
            "1e9223372036854775808",
            "1E+9223372036854775808",
        ] {
            let held = hold(literal);
            assert!(matches!(held, Held::Exact(_)), "{literal}: {held:?}");
        }
    }
}

# 17. Integers narrow by sign, never by a bound

**Status:** accepted · **Date:** 2026-07-26

## Context

About a fifth of the corpus's integers carry a bound: 7,009 of 32,673.
Narrowing from bounds looks free, a `maximum: 100` fitting in `u8`.
It is a forward-compatibility trade, not a compile-cost one, since the number of types is the same either way.
A vendor that later raises a documented ceiling turns previously valid responses into decode failures, and the corpus is full of vendors who edit their documents; `hetzner-cloud` changed its OpenAPI version while the corpus was being built.

## Decision

By default an integer is `i64`, or `u64` where a nonnegative `minimum` or `exclusiveMinimum` says it has no sign, whatever its `format` says.
A bound alone never narrows the width; bounds are validation constraints, not storage decisions.

Since 2026-10-19, `[formats] integers = "by-format"` opts into the width a `format` names (`int8` to `int64`, `uint8` to `uint64`, `uint`).
A format progeny does not know, parts that name different formats, or a declared bound or listed value outside the width keep the wide type and are reported.

## Consequences

Generated integers are wider than some documents imply.
A caller who trusts the vendor's formats can choose them, and the decoder then refuses a value the format rules out.

## References

- `IntegerWidth` in `crates/progeny/src/config.rs`, `format_width` in `crates/progeny/src/shape/classify.rs`, the lower bound in `crates/progeny/src/shape/merge.rs`.
- `281aac6`; `by-format` in PR #69, which closed #66; the census in `f93c9f6`.

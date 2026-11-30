# 30. Value constraints are kept and reported, not enforced

**Status:** accepted · **Date:** 2026-07-29

## Context

JSON Schema value constraints, such as `pattern`, `minLength`/`maxLength`, `minimum`/`maximum`, `multipleOf`, `minItems`/`maxItems` and `uniqueItems`, say which values of a type are valid.
The parser always preserved them, but classification used to drop them without a word, so a generated type accepted values the schema rejects and nothing told the consumer.
That silence is the forbidden failure mode ([ADR 5](0005-silently-wrong-output-is-the-only-forbidden-failure.md)); the missing enforcement alone is not.
Another generator enforces string constraints in generated newtypes, with a regex per `pattern` and `TryFrom` construction.

## Decision

Preserve, diagnose, and do not enforce.

- Every active value constraint that the generated type does not carry is reported, folded by keyword set with an occurrence count and a sample of locations.
  The census found 39,074 active occurrences across the corpus.
- Equal positive `minItems`/`maxItems` on a list with one item type, up to 32, are carried by a fixed-size array `[T; N]`, so they need no report.
- Value constraints beside a `$ref` take part in the shape key, so they cannot vanish behind a transparent reference.
- `uniqueItems` stays a `Vec`: a set deserializer would silently drop duplicate elements and could reorder what arrived, and the diagnostic states that uniqueness is not enforced.
- There is no `constraints = "enforce"` mode (decided 2026-07-30).
  The occurrences span numeric, string, array, object and `contains` semantics across almost the whole corpus, so an honest mode would be a second generated validation type system, and a regex-only string newtype would make a broad setting promise more than it enforces.

## Consequences

Validation is the application's policy: where a constraint is dropped, the generated type accepts values the document rules out.
Enforcement can be revisited when consumer demand justifies its API surface, its runtime dependencies such as a regex crate, and a full-surface compile measurement.

## References

- "Value constraints: stated, not enforced" in `corpus/findings.md`; `crates/progeny/src/shape/merge.rs`.
- `6ffe76c`; the decision against enforcement in `5879dd1`.

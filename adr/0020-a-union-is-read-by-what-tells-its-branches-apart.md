# 20. A union is read by what tells its branches apart, and degraded when nothing does

**Status:** accepted · **Date:** 2026-07-26

## Context

`oneOf` and `anyOf` are the most error-prone constructs a generator meets.
The obvious rendering is `#[serde(untagged)]`, which tries variants in order and takes the first that deserializes.
That silently reads a payload meant for a later branch as an earlier one and drops what the earlier branch does not declare; `clerk` reads a private JWK as a public one and loses the key material that way.
The other obvious rendering, tagging whenever a `discriminator` is declared, costs every variant type the property that carries the tag, even where shape alone would have told the branches apart.

## Decision

A union is typed by whatever reliably tells its branches apart, and degrades to `serde_json::Value` with a `wild-union` diagnostic when nothing does.

- A nullable pair (`[T, null]`) is `Option<T>`, and branches that only list strings are one string enum.
- Branches that name themselves, by a member keyed with their own name or a constant of their own, are read by that key or tag.
- Branches the type tried first can never mistake for one another are an untagged enum, discriminator or not, because there every variant keeps every property the document gave it.
- Branches only a declared or inferred tag tells apart dispatch on the tag.
  Whether the tag may be consumed, taking the property off the variant types, depends on how those types are used elsewhere, so it is settled over the whole shape graph: a tag that cannot be consumed stays carried on the variants where every variant declares it, and only otherwise does the union degrade.

The untagged test asks the question serde answers: for each ordered pair, does the branch tried first refuse the later one's payloads.
A symmetric "does anything tell them apart" test, the first implementation, passed 76 unions in July 2026, 59 of them wrong.
Each branch is judged as the type generated for it, not the schema written for it, so a branch that degrades to `Value` counts as accepting everything.
Tag values come from the explicit mapping, the component name, or a constant or alias the branch declares, and never from a Rust type name, which is progeny's invention rather than the document's.

## Consequences

Every rule change here is measured in both directions over the corpus, because over-degrading is quieter than under-degrading and costs real typing; a moving count is a prompt to read the document, never the answer.
Many later refinements extend these readings, such as reading a scalar beside tagged objects by kind and then by tag.

## References

- `crates/progeny/src/shape/classify.rs` (`told_apart`) and `discriminate.rs`, and `corpus/findings.md` on unions.
- `7896a54` and `a6267be`; `ad4bd9c`; PRs #23, #46, #82, #132 and #194.

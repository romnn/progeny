# Coding guidelines

- Use `indoc::indoc!` and `indoc::formatdoc!` for every string value that
  contains multiple lines. Do not assemble a multiline value with escaped
  newlines, continuation escapes, or adjacent fragments.
- Never use `anyhow`.
- Use `color-eyre` only in tests or at the outermost boundary of a leaf binary
  or CLI. Keep it out of reusable library APIs and dependencies; when it is
  test-only, keep it in development dependencies.
- Make fallible tests return `eyre::Result<()>`, normally through
  `#[test_util::test]`. Propagate `Result` values with `?` and convert optional
  test fixtures with `OptionExt::ok_or_eyre()`; do not hide panicking extraction
  behind assertion helpers.
- Import the `color_eyre::eyre` module and write `eyre::Result` and
  `eyre::eyre!`, for example with `use color_eyre::eyre;` or
  `use color_eyre::eyre::{self, OptionExt as _};`. Never spell the fully
  qualified `color_eyre::eyre::Result` or `color_eyre::eyre::eyre!` paths.
  Never import eyre's `Result` as plain `Result<T>` because it shadows
  `std::result::Result<T>`; always write `eyre::Result<T>` in code.
- Define proper library error types with `thiserror`; preserve useful variants,
  sources, and context instead of erasing failures into opaque strings.
- Do not call `unwrap()` or `expect()` unless an invariant makes failure
  impossible and the panicking call is clearer than propagation or matching.
  Attach a narrowly scoped
  `#[expect(clippy::unwrap_used, reason = "…")]` or
  `#[expect(clippy::expect_used, reason = "…")]` that states the invariant.
- Every lint suppression must use `#[expect(lint, reason = "…")]`. Never use
  `#[allow(...)]`; fix the underlying issue when an expectation cannot be
  precise and self-validating.
- Code progeny generates is linted under its consumer's configuration. A
  suppression it emits is an `expect` only when progeny alone decides whether
  the lint fires, such as `deprecated` on a use of an item it marked deprecated,
  and an inner `#![allow(lint, reason = "…")]` when the consumer's
  configuration, features or toolchain decide, such as a Clippy threshold lint.

## Changelog

A pull request with a user-facing change (a new feature, a fix users can notice
in generated code, the CLI or the configuration, or a behavior or breaking
change) adds one bullet under `## Unreleased` in `CHANGELOG.md`: a bold one-line
statement, optionally followed by one short sentence naming the config key,
flag or generated item. CI, xtask gates, tests, refactors and dependency bumps
get no entry. A release moves the Unreleased entries under the new `## vX.Y.Z`
heading before the bump, which commits `CHANGELOG.md` through
`.bumpversion.toml`.

## Versioning

A patch release keeps every user's code compiling and working: the API of the
generated clients, servers and types, the `progeny` library API, and the
`progeny.toml` keys and CLI flags stay as they were. It may fix generated code
that did not do what the description and the docs say, change the inner workings
of generated code, such as decoders, support modules and private items, and make
small changes in behavior. The minor version goes up for anything that can make
a user's code stop compiling, including a generated type changing shape for some
description, a renamed variant or field, and a removed or renamed configuration
key, and for a change in behavior impactful enough that users have to adapt to
it, such as a new default, a request the server now refuses, or a response the
client now reads differently.
Mark either kind's changelog entry **Breaking:**. Major versions are not used.

## Design decisions

`adr/` records progeny's lasting design decisions, one file each, with the
reasons and the alternatives that lost. Read the ADRs that govern an area
before changing it: the document model, the type and API models, rendering
and the serde strategy, diagnostics, configuration, the corpus gates, CI and
releases. A change that alters a recorded decision adds a new ADR that
supersedes the old one, and marks the old one `superseded by`; an accepted
ADR's decision is never edited in place.

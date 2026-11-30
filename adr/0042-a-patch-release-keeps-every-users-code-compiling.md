# 42. A patch release keeps every user's code compiling; anything that can break it is a minor release

**Status:** accepted · **Date:** 2026-11-25

## Context

progeny's users depend on more than its library API.
Their code compiles against the clients, servers and types progeny generates, and their builds read `progeny.toml` and pass CLI flags.
A change that leaves the library API alone can still change a generated type's shape for some description and break every crate that uses it.
Cargo's version rules treat each `0.x` minor as incompatible and each patch as compatible, so the bump decides whether `cargo update` brings the change to a user unasked.

## Decision

The version follows what users see, not Cargo's view of the `progeny` crate's public items.

- **A patch release** keeps every user's code compiling and working: the API of the generated clients, servers and types, the `progeny` library API, and the `progeny.toml` keys and CLI flags stay as they were.
  It may fix generated code that did not do what the description and the docs say, change the inner workings of generated code, such as decoders, support modules and private items, and make small changes in behavior.
- **A minor release** is required for anything that can make a user's code stop compiling, including a generated type changing shape for some description, a renamed variant or field, and a removed or renamed configuration key, and for a behavior change users have to adapt to, such as a new default, a request the server now refuses, or a response the client now reads differently.
- Major versions are not used.
- Every user-facing change adds one bullet under `## Unreleased` in `CHANGELOG.md`, and a breaking one is marked **Breaking:**; any such entry makes the next release a minor one.

## Consequences

An improvement that gives some description a better type changes that type's shape, so it ships in a minor release.
The generated support module's implementation internals are not public API ([ADR 19](0019-the-support-runtime-ships-as-tested-source-and-its-internals-are-not-public-api.md)), so they can change in a patch; the support types consumers name in public signatures cannot.

## References

- "Changelog" and "Versioning" in `AGENTS.md`; "Versioning" in the README; `CHANGELOG.md`; `.bumpversion.toml`.
- `345124a`; the changelog in PR #215.

# 10. Vendor documents are fetched, pinned where their host allows, and never committed

**Status:** accepted · **Date:** 2026-07-26

## Context

progeny is validated against a conformance corpus of real published descriptions.
Those documents total about 117 MB, and their publishers grant different redistribution rights.
They also change: a vendor republishes, and a gate comparing against the old document then fails without any change in progeny.

## Decision

The repository commits no vendor document.

- `corpus/manifest.toml` records each document's provenance (name, URL, version, notes) and `cargo xtask corpus --fetch` downloads it into the gitignored `corpus/cache/`.
- Only hand-written documents are committed under `corpus/specs/`, `petstore-31` first, so a check that needs no network always has one.
- Every document has a reviewed diagnostics snapshot, keyed by the SHA-256 of the document it was taken from.
  A mismatch with a changed digest means the vendor republished and the snapshot needs review; a mismatch with the same digest means progeny regressed.
- Since 2026-11-22 each document served from `raw.githubusercontent.com` is fetched at a recorded commit whose bytes match its snapshot.
  Pull requests and `main` run only these pinned documents and the committed ones (`--pinned`), each verified against its snapshot first.
  Documents with no pinnable URL, such as a vendor endpoint or a moving release download, are live and run only in the nightly full corpus, so a publisher cannot turn `main` red.

## Consequences

A fresh checkout must fetch before the corpus gates run, and CI caches the fetched corpus by what pins it.
Pull requests see fewer documents than the corpus holds.
`corpus/specs/` is marked `-text`, so committed documents keep their digests on Windows.

## References

- `corpus/manifest.toml`, `corpus/snapshots/`, `.github/actions/fetch-corpus/`, `.gitignore`.
- The initial commit `b9b4268`; pinning in PR #173, which closed #161.

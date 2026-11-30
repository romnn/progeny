# 41. The documentation site is Hugo, highlighted after the build, and deployed beside the benchmark dashboard

**Status:** accepted · **Date:** 2026-10-20

## Context

The README had grown to carry everything: what progeny is, the configuration reference, the generated code, diagnostics and the corpus.
The compile-cost dashboard already lived on GitHub Pages at `/bench/`, deployed by the bench workflow.
A documentation site on the same Pages deployment must not break that URL.

## Decision

The site is a Hugo site under `docs/`, built like the sibling projects' sites.

- It started on the hugo-book theme (2026-10-20) and moved to the recto theme on 2026-11-30.
- Code blocks are highlighted after the Hugo build by `illumine`, code-review's tree-sitter highlighter, as a second build step; `task docs:serve` previews through illumine's highlighting proxy in front of `hugo server`.
- Search uses the theme's own index, which Hugo writes; pagefind was tried and dropped.
- Hugo, Go (the theme is a Hugo module) and illumine come from mise and are locked.
- `pages.yaml` builds the site and installs the benchmark dashboard into it at `/bench/`, and the bench workflow deploys that combined site after recording each commit's history, so `/bench/` keeps working.
  The pages workflow has no push trigger of its own, because that would deploy each commit twice.
- Cross-page links use `ref`, so they stay absolute in the Markdown copy of every page that `llms.txt` indexes.

## Consequences

A deployment runs once per push to `main`, after the benchmark, and still deploys when the benchmark fails, so a failed measurement never holds back the documentation.
The README and the site overlap, and a change to user-facing behavior updates both.

## References

- `docs/`, `taskfile.yaml` (`docs:build`, `docs:serve`), `.github/workflows/pages.yaml` and `bench.yaml`.
- PR #110, which closed #108; PR #228.

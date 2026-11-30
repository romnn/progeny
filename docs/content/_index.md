---
title: progeny
hero:
  lead: Generate a **Rust client and server** from an **OpenAPI description** — faithfully, even when the description is imperfect, and saying out loud exactly what could not be represented.
  command: progeny openapi.yaml --out-dir generated/
  actions:
    - label: Read the docs
      page: /docs/introduction
    - label: Benchmarks
      url: bench/
    - label: Source on GitHub
      url: https://github.com/romnn/progeny
---

[![build status](https://img.shields.io/github/actions/workflow/status/romnn/progeny/build.yaml?branch=main&label=build)](https://github.com/romnn/progeny/actions/workflows/build.yaml)
[![test status](https://img.shields.io/github/actions/workflow/status/romnn/progeny/test.yaml?branch=main&label=test)](https://github.com/romnn/progeny/actions/workflows/test.yaml)
[![crates.io](https://img.shields.io/crates/v/progeny)](https://crates.io/crates/progeny)
[![docs.rs](https://img.shields.io/docsrs/progeny/latest?label=docs.rs)](https://docs.rs/progeny)

progeny reads an OpenAPI 3.0.x, 3.1.x or Swagger 2.0 document (JSON or YAML) and emits the calling side (`reqwest`), the serving side (`axum`), and the shared type layer, so the program and the description cannot disagree. Every deviation from the input document is a structured diagnostic rather than silence, and the cost of compiling the generated crate is a measured property rather than folklore.

## What it does

{{< cards >}}
{{< card title="Lossless front end" >}}
The model holds everything a document says, including the keywords progeny does not interpret, so nothing is destroyed before the layers that decide what to do with it.
{{< /card >}}
{{< card title="One type layer, both edges" >}}
A `reqwest` client and an `axum` server built on the same generated types, with the operation set as data beside them.
{{< /card >}}
{{< card title="Diagnostics, not silence" >}}
Every repair and every degradation is a structured record with a breakage class and a JSON Pointer. The caller decides which ones stop the build.
{{< /card >}}
{{< card title="Measured, not assumed" >}}
78 published descriptions gate every change, and the compile cost of a generated crate is [benchmarked on every commit]({{< ref "/_index.md" >}}bench/).
{{< /card >}}
{{< /cards >}}

## Get started

Install the CLI:

{{< tabs group="install" >}}
{{< tab name="cargo" label="Cargo" >}}
```sh
cargo install --locked progeny-cli
```
{{< /tab >}}
{{< tab name="homebrew" label="Homebrew" >}}
```sh
brew install --cask romnn/tap/progeny
```
{{< /tab >}}
{{< /tabs >}}

Generate a crate from a description:

```sh
progeny openapi.yaml --config progeny.toml --out-dir generated/
```

Or call the library from a build script; see the [quick start]({{< ref "/docs/quick-start.md" >}}).

## Documentation

- [Introduction]({{< ref "/docs/introduction.md" >}}) — what progeny is, and the rules it holds itself to.
- [Quick start]({{< ref "/docs/quick-start.md" >}}) — the CLI, and the library in a build script.
- [Generated code]({{< ref "/docs/generated-code.md" >}}) — packaging, the modules, and the soundness rule.
- [Diagnostics]({{< ref "/docs/diagnostics.md" >}}) — actions, breakage classes, and the deny gate.
- [Conformance corpus]({{< ref "/docs/corpus.md" >}}) — the 78 documents every change is measured against.
- [Reference]({{< ref "/docs/reference/_index.md" >}}) — the CLI and every `progeny.toml` key.
- [Benchmarks]({{< ref "/_index.md" >}}bench/) — the compile-cost history of the generated crates.

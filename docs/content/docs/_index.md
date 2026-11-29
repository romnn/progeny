---
title: Documentation
description: How to run and configure progeny, what it generates, and how it reports what it could not represent.
toc: false
---

# Documentation

progeny generates a Rust client, a Rust server, and the type layer they share from an OpenAPI 3.0.x, 3.1.x or Swagger 2.0 description. This documentation covers running it, configuring it, what it generates, and how it reports what it could not represent.

## Start here

- **[Introduction]({{< ref "introduction.md" >}})** — what progeny is, what exists today, and the rules it holds itself to.
- **[Quick start]({{< ref "quick-start.md" >}})** — install the CLI, generate a crate, or call the library from a build script.

## Concepts

- **[Generated code]({{< ref "generated-code.md" >}})** — packaging, the generated modules, reading responses, and the soundness rule.
- **[Diagnostics]({{< ref "diagnostics.md" >}})** — repairs, degradations and warnings, the breakage classes, and how a build refuses them.
- **[Conformance corpus]({{< ref "corpus.md" >}})** — the 78 published descriptions every change is measured against.

## Reference

- **[CLI]({{< ref "reference/cli.md" >}})** — arguments and exit status.
- **[Configuration]({{< ref "reference/configuration.md" >}})** — every `progeny.toml` key.

## Benchmarks

The compile cost of the generated crates is measured on every commit to `main`. The [benchmark dashboard]({{< ref "/_index.md" >}}bench/) charts its history.

> [!NOTE]
> **progeny is under construction.** The front end, the type layer and all three renderers exist and are gated by the corpus, but expect the generated surface to keep changing between releases.

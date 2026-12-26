---
title: CLI
description: The arguments of progeny and cargo progeny, and their exit status.
weight: 1
---

# CLI

`progeny-cli` ships the same front end under two names: `progeny`, and `cargo progeny` for those who would rather not remember a second one.

```text
progeny <description> [--config <progeny.toml>] [--out-dir <directory>]
        [--decoding <lenient|strict>]
```

| Argument | Meaning |
| --- | --- |
| `<description>` | The OpenAPI document, JSON or YAML. |
| {{< def "flag-config" >}}--config <path>{{< /def >}} | A [`progeny.toml`]({{< ref "configuration.md" >}}). Without one, every key takes its default. |
| {{< def "flag-out-dir" >}}--out-dir <path>{{< /def >}} | Where to write the generated files. Required whenever there is anything to write. |
| {{< def "flag-decoding" >}}--decoding <mode>{{< /def >}} | How the client reads responses, overriding the configuration: `lenient` (the default) tolerates and reports drift, `strict` fails a response that deviates from the strict types, while enums and unions stay open. `strict` also leaves out the `types::read` module, so the generated response types change with it. |
| {{< def "flag-h" >}}-h{{< /def >}}, {{< def "flag-help" >}}--help{{< /def >}} | Print the usage text. |
| {{< def "flag-V" >}}-V{{< /def >}}, {{< def "flag-version" >}}--version{{< /def >}} | Print the version of the library that would generate the output. |

## Output

Every [diagnostic]({{< ref "../diagnostics.md" >}}) is printed to standard output, one per line, followed by a summary:

```text
progeny: 3 repaired, 12 degraded, 1 worth a look
progeny: wrote 7 files to generated/
```

## Exit status

The CLI exits non-zero when:

- the document is rejected, or a file cannot be read or written;
- the output directory holds a manifest, crate root or module that progeny did not write, which it does not replace; nothing is written then;
- a diagnostic is denied by the configuration's [`[deny]`]({{< ref "configuration.md#deny" >}}) table, so a build can refuse to proceed on, say, any degradation;
- an entry under `[[deny.accept]]` no longer occurs, so it cannot let the same finding back in unreviewed.

The denied diagnostics and the unmatched entries are printed to standard error. The files are written before a diagnostic decides, so the output of such a run can still be inspected.

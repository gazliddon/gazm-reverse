# Gazm Reverse

Gazm Reverse is a multi-CPU workbench for turning retro game binaries into readable, rebuildable assembly and analysing existing assembly projects. It uses Gazm to verify the generated code against the original bytes.

## Start with an agent

Open this repository in your coding agent and paste this.

```text
Follow AGENTS.md to set up Gazm Reverse, verify both CPU examples and show me the assembly.
```

With Python 3.11+, setup downloads [Gazm Reverse 0.1.0](https://github.com/gazliddon/gazm-reverse/releases/tag/v0.1.0) and Gazm 0.13.0. It checks the downloads and runs both examples. No Rust installation required.

Prefer to run it yourself? See [setup for Windows, Linux and macOS](SETUP.md). Once the prerequisites are in place, run `python3 setup.py` or `py -3 setup.py` on Windows.

## CPU support

| CPU | Disassembly | Readability reports | Other source analysis |
| --- | --- | --- | --- |
| 6502 (NMOS) | [gazm-6502](reverse-6502/README.md) | Yes | Source indexing and matching code between builds |
| Z80 | [gazm-z80](reverse-z80/README.md) | Yes | Local labels and memory references |
| 6809 | — | Yes | [Direct and extended reads and writes](reverse-gazm/live/README.md#find-6809-reads-and-writes) |
| 68000 | — | Yes | Source indexing and some absolute reads and writes |
| Jaguar GPU and DSP | — | Yes | Separate source indexes for code sharing the same load address |

[Readability reports](skills/gazm-reverse-engineering/references/readability.md) also accept 6800 and 65C02 listings. The Python scorer reviews naming, documentation and structure. It can review handwritten assembly without a disassembler. [Source indexing](reverse-gazm/live/README.md) uses a separate developer tool that requires Rust and the Gazm library.

Both disassemblers follow control flow and generate assembly. The original `gazm-analysis` command still works.

The native UI and [MCP server](gazm-mcp/README.md) currently use the 6502 adapter. The live source exporter reads compiler facts from an existing Gazm project. CPU support in the assembler alone does not imply a decoder in this workbench.

### Profiling handwritten 6809 code

The [6809 guide](skills/gazm-reverse-engineering/references/6809.md) covers cycle measurements, direct page and stack operations. [Import one measured test](skills/gazm-reverse-engineering/references/readability.md#import-measured-cpu-costs) to see costs alongside readability scores. Profiling needs a newer development Gazm with routine profiles. The bundled 0.13.0 release handles normal assembly.

## Standalone assembler

Already have the source and assets? [Download Gazm 0.13.0 for your platform](SETUP.md#standalone-assembler).

## Further reading

- [Command examples and assembly modules](USAGE.md)
- [Agent instructions](AGENTS.md)
- [Building and testing the workbench](CONTRIBUTING.md)

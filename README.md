# Gazm Reverse

Gazm Reverse is a multi-CPU workbench for turning retro game binaries into readable, rebuildable assembly and analysing existing assembly projects. It uses Gazm to verify the generated code against the original bytes.

## Start with an agent

Open this repository in your coding agent and paste this.

```text
Follow AGENTS.md to set up Gazm Reverse, verify both CPU examples and show me the assembly.
```

Setup builds Gazm 0.13.0 for you. The first build needs Rust and native build tools. Your agent can check what’s missing.

Prefer to run it yourself? See [setup for Windows, Linux and macOS](SETUP.md). Once the prerequisites are in place, run `python3 setup.py` or `py -3 setup.py` on Windows.

## CPU support

| CPU | Start from a binary | Work with assembly source |
| --- | --- | --- |
| NMOS 6502 | [gazm-analysis](reverse-6502/README.md) for control flow, labels, tables and assembly generation | Readability reports, [source indexing](reverse-gazm/live/README.md) and cross-image matching |
| Z80 | [gazm-z80](reverse-z80/README.md) for control flow, memory references, restart dispatch and assembly generation | Readability reports, local labels, RAM and hardware documentation |
| Motorola 68000 | No binary decoder in this workbench | Source indexing and limited absolute-address read/write classification |
| Jaguar RISC | No binary decoder in this workbench | Per-target source indexing, including labels at shared load addresses |

The native UI and [MCP server](gazm-mcp/README.md) currently use the 6502 adapter. The live source exporter reads compiler facts from an existing Gazm project. CPU support in the assembler alone does not imply a decoder in this workbench.

## Standalone assembler

Already have the source and assets? [Download Gazm 0.13.0 for your platform](SETUP.md#standalone-assembler).

## Further reading

- [Command examples and assembly modules](USAGE.md)
- [Agent instructions](AGENTS.md)
- [Building and testing the workbench](CONTRIBUTING.md)

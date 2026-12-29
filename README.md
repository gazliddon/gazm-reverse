# Gazm Reverse

Gazm Reverse is a multi-CPU workbench for turning retro game binaries into readable, rebuildable assembly and analysing existing assembly projects. It uses Gazm to verify the generated code against the original bytes.

## Start with an agent

Open this repository in your coding agent and paste this.

```text
Follow AGENTS.md to set up Gazm Reverse, verify both CPU examples and show me the assembly.
```

With Python 3.11+ and GitHub CLI signed in, setup downloads [Gazm Reverse 0.1.0](https://github.com/gazliddon/gazm-reverse/releases/tag/v0.1.0) and Gazm 0.13.0. It checks the downloads and runs both examples. No Rust installation required.

Prefer to run it yourself? See [setup for Windows, Linux and macOS](SETUP.md). Once the prerequisites are in place, run `python3 setup.py` or `py -3 setup.py` on Windows.

## CPU support

| CPU | Disassembly | Source analysis |
| --- | --- | --- |
| 6502 (NMOS) | [gazm-6502](reverse-6502/README.md) | Readability, source indexing and matching code between builds |
| Z80 | [gazm-z80](reverse-z80/README.md) | Readability, local labels and memory references |
| 68000 | — | Source indexing and some absolute reads and writes |
| Jaguar GPU and DSP | — | Separate source indexes for code sharing the same load address |

Both disassemblers follow control flow and generate assembly. The original `gazm-analysis` command still works. See [source indexing](reverse-gazm/live/README.md) for existing assembly projects.

The native UI and [MCP server](gazm-mcp/README.md) currently use the 6502 adapter. The live source exporter reads compiler facts from an existing Gazm project. CPU support in the assembler alone does not imply a decoder in this workbench.

## Standalone assembler

Already have the source and assets? [Download Gazm 0.13.0 for your platform](SETUP.md#standalone-assembler).

## Further reading

- [Command examples and assembly modules](USAGE.md)
- [Agent instructions](AGENTS.md)
- [Building and testing the workbench](CONTRIBUTING.md)

# Gazm Reverse

A standalone reverse-engineering workbench for 6502 projects. Keep this checkout next to gazm-next and crates. The workbench consumes Gazm as a Rust library. The assembler has no dependency on this checkout.

## Quick start on Windows, Linux and macOS

Use Python 3.11 or newer, Git, GitHub CLI and stable Rust with Cargo. Sign in with `gh auth login` and start in an empty workspace. Use a short path such as `C:\dev` on Windows.

| Host | Native build tools | Python command |
| --- | --- | --- |
| Windows x64 | Visual Studio Build Tools with Desktop development with C++, Windows SDK and the Rust MSVC toolchain | `py -3` in PowerShell |
| Linux x86-64 | GCC and a linker, e.g. `build-essential` on Ubuntu | `python3` |
| macOS Apple Silicon | Xcode command line tools | `python3` |

```sh
gh repo clone gazliddon/gazm-reverse
cd gazm-reverse
python3 setup.py
```

On Windows use the same first two commands in PowerShell, then `py -3 setup.py`. Executables have the `.exe` suffix. The CLI and MCP tools are independent of the macOS GPUI application. See [native runner checks](https://github.com/gazliddon/gazm-reverse/actions/workflows/portable.yml).

[setup.py](setup.py) fetches the [Gazm v0.13.0 source tag](https://github.com/gazliddon/gazm/tree/v0.13.0) into `../gazm-next` and [companion crates at bae8609](https://github.com/gazliddon/crates/tree/bae8609756571512f4653d18669e0e680eff87e1) into `../crates`. The upstream tag omits Cargo.lock, so setup generates that lock once and reuses it. It builds Gazm and the analysis CLI, then round-trips a six-byte example. Allow network access for the initial Cargo build.

Gazm Reverse links Gazm as a Rust library. Downloading just the prebuilt executable is sufficient for assembling existing listings with their assets, but a workbench build also needs the library source. The installer builds both locally without changing your PATH.

- The assembler lives at `../gazm-next/target/release/gazm`.
- The analysis CLI lives at `target/debug/gazm-analysis`.
- Add `--mcp` to build `target/release/gazm-mcp`. Registration is separate.
- Use `--local` for your own sibling checkouts, including development versions. This skips GitHub and revision checks. Existing checkouts are never reset or switched.
- The native UI and VICE are optional. The core CLI needs neither.

## Standalone assembler

For assembling generated code with all inputs present, download the [Gazm 0.13.0 release](https://github.com/gazliddon/gazm/releases/tag/v0.13.0) for your platform. Verify the archive against its SHA-256 file before extracting it.

| Platform | Archive | Checksum |
| --- | --- | --- |
| Windows x64 | [ZIP](https://github.com/gazliddon/gazm/releases/download/v0.13.0/gazm-x86_64-pc-windows-msvc.zip) | [SHA-256](https://github.com/gazliddon/gazm/releases/download/v0.13.0/gazm-x86_64-pc-windows-msvc.sha256) |
| Linux x86-64 | [tar.gz](https://github.com/gazliddon/gazm/releases/download/v0.13.0/gazm-x86_64-unknown-linux-gnu.tar.gz) | [SHA-256](https://github.com/gazliddon/gazm/releases/download/v0.13.0/gazm-x86_64-unknown-linux-gnu.sha256) |
| macOS Apple Silicon | [tar.gz](https://github.com/gazliddon/gazm/releases/download/v0.13.0/gazm-aarch64-apple-darwin.tar.gz) | [SHA-256](https://github.com/gazliddon/gazm/releases/download/v0.13.0/gazm-aarch64-apple-darwin.sha256) |

Put the executable in a directory on PATH for interactive use. For a project rebuild set `GAZM` to its full path, for example `$env:GAZM = 'C:\tools\gazm.exe'` in PowerShell or `export GAZM="$HOME/.local/bin/gazm"` on Linux and macOS. The source setup above needs no manual download.

## Build and test

Run these commands from the repository root.

    cargo build --locked -p reverse-cli
    cargo build --locked --release -p gazm-mcp
    cargo test --locked --workspace
    cargo build --locked --manifest-path gazm-ui/Cargo.toml
    cargo test --locked --manifest-path gazm-ui/Cargo.toml

The native app has its own lockfile to isolate GPUI and Metal. The UI tests use synthetic data. The live VICE test is opt-in.

## Use

    target/debug/gazm-analysis /path/to/project.toml /path/to/game.bin 0820 > listing.gazm
    target/debug/gazm-analysis --quality /path/to/project 0820
    target/debug/gazm-analysis --verify /path/to/project 0820
    gazm-ui/target/debug/gazm-ui /path/to/project 0820
    target/release/gazm-mcp /path/to/project 0820

The verifier checks the raw image using the generated assembly. Each game's own build handles text overrides, edited assets and disk packaging. MCP uses stdio. [Server setup](gazm-mcp/README.md) and [UI controls](gazm-ui/README.md) cover both clients.

## Layout

| Package | Responsibility |
| --- | --- |
| reverse-core | Portable graph analysis, memory uses, records and views |
| reverse-6502 | Decoding, control flow, annotations and 6502 source rendering |
| reverse-c64 | Hardware names, VIC-II data and the VICE monitor protocol |
| reverse-gazm | Reassemble with the sibling Gazm library and compare bytes |
| reverse-session | Shared project cache, queries, notes, probes, edits and experiments |
| reverse-cli | Source generation, verification and quality reports |
| gazm-mcp | Protocol registration and response conversion |
| gazm-ui | Native GPUI client |

Keep game-specific facts in project files. See [the project format](reverse-6502/README.md) and [the agent workflow](skills/gazm-reverse-engineering/SKILL.md). After building the CLI, run `python3 examples/counter/check.py` with Gazm on PATH. See [source indexing](reverse-gazm/live/README.md). Supply your own disk and keep game images outside the repository.

## Generate assembly modules

Use a reviewed TOML layout with a preamble filename stem and ordered pairs of module stem and first global label.

```toml
preamble = "memory"
modules = [
    ["main", "game_entry"],
    ["interrupts", "irq_frame_update"],
]
```

Run the following command in a fresh build directory after project-specific text and asset preparation.

    gazm-analysis --split modules.toml game.gazm src > modules.gazm

The output directory must be new. Keep modules.gazm beside src and include it from the build entry point. Each split starts before the named label and any preceding comment block. File stems use letters, digits and underscores and cannot begin with a digit. The splitter rejects missing or out-of-order labels and case-insensitive filename collisions. It expects the flat listing rendered by the workbench. Keep binary includes relative to the project root. Assemble and compare the result with the project baseline before publishing generated files.

## Z80

See [the Z80 decoder and CLI](reverse-z80/README.md). The native client and MCP service currently use the 6502 adapter.

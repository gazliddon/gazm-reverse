# Gazm Reverse

A standalone reverse-engineering workbench for 6502 projects. Keep this checkout next to gazm-next and crates. The workbench consumes Gazm as a Rust library. The assembler has no dependency on this checkout.

## Quick start on macOS

Install the Xcode command line tools, stable Rust with Cargo, Python 3.11+ and GitHub CLI. Sign in with `gh auth login` using an account with repository access. Start in an empty directory.

```sh
gh repo clone gazliddon/gazm-reverse
cd gazm-reverse
python3 setup.py
```

[setup.py](setup.py) checks for the published [Gazm v0.13.0 release](https://github.com/gazliddon/gazm/releases/tag/v0.13.0), fetches its source tag into `../gazm-next` and checks out the companion `../crates` revision recorded in the release notes. When no revision is listed it uses the tested bae8609 commit. It builds the Gazm CLI and analysis tool with locked dependencies, then round-trips a six-byte example. Allow network access for the first Cargo build.

Gazm Reverse links Gazm as a Rust library. Downloading just the prebuilt executable is sufficient for assembling existing listings with their assets, but a workbench build also needs the library source. The installer builds both locally without changing your PATH.

- The assembler lives at `../gazm-next/target/release/gazm`.
- The analysis CLI lives at `target/debug/gazm-analysis`.
- Add `--mcp` to build `target/release/gazm-mcp`. Registration is separate.
- Use `--local` for your own sibling checkouts, including development versions. This skips GitHub and revision checks. Existing checkouts are never reset or switched.
- The native UI and VICE are optional. The core CLI needs neither.

If GitHub has not published the release, setup stops before cloning the toolchain. Retry the same command once the release is live.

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

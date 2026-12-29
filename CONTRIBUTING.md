# Working on Gazm Reverse

Complete [setup](SETUP.md) first.

## Build and test
Run these commands from the repository root. The final two commands are for the macOS app only.

```sh
cargo build --locked -p reverse-cli -p reverse-z80
cargo build --locked --release -p gazm-mcp
cargo test --locked --workspace
cargo build --locked --manifest-path gazm-ui/Cargo.toml
cargo test --locked --manifest-path gazm-ui/Cargo.toml
```

The native app has its own lockfile to isolate GPUI and Metal. The UI tests use synthetic data. The live VICE test is opt-in.

## Layout

| Package | Responsibility |
| --- | --- |
| reverse-core | Portable graph analysis, memory uses, records and views |
| reverse-6502 | Decoding, control flow, annotations and 6502 source rendering |
| reverse-z80 | Z80 decoding, analysis and source generation |
| reverse-c64 | Hardware names, VIC-II data and the VICE monitor protocol |
| reverse-gazm | Reassemble with the sibling Gazm library and compare bytes |
| reverse-session | Shared project cache, queries, notes, probes, edits and experiments |
| reverse-cli | Source generation, verification and quality reports |
| gazm-mcp | Protocol registration and response conversion |
| gazm-ui | Native GPUI client |

Keep game-specific facts in project files. See [the project format](reverse-6502/README.md) and [the agent workflow](skills/gazm-reverse-engineering/SKILL.md). After building the CLI, run `python3 examples/counter/check.py` with Gazm on PATH. See [source indexing](reverse-gazm/live/README.md). Supply your own disk and keep game images outside the repository.

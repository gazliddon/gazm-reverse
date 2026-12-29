# Working on Gazm Reverse

Complete [source setup](SETUP.md#build-from-source) first.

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

## Preparing a binary release

Run the Release binaries workflow on the reviewed revision. Check the three jobs and download the resulting ZIPs alongside the official Gazm archives. Verify the Gazm archive hashes against upstream and the ZIP hashes against the workflow logs.

Run `python3 common/manifest.py path/to/archives vX.Y.Z` and review the generated manifest. Test `python3 setup.py --archives path/to/archives` before publishing. Attach only the workbench ZIPs and checksums to the release. Keep the tag's Rust sources identical to the tested revision.

Downstream projects can vendor `common/release.py` and `common/releases.json` together. This lets them install the tools directly without cloning the workbench. Upgrade those two files together and run the project's baseline checks.

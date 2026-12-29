# Using Gazm Reverse

## 6502 examples

    target/debug/gazm-analysis /path/to/project.toml /path/to/game.bin 0820 > listing.gazm
    target/debug/gazm-analysis --quality /path/to/project 0820
    target/debug/gazm-analysis --verify /path/to/project 0820
    gazm-ui/target/debug/gazm-ui /path/to/project 0820
    target/release/gazm-mcp /path/to/project 0820

The verifier checks the raw image using the generated assembly. Each game's own build handles text overrides, edited assets and disk packaging. MCP uses stdio. [Server setup](gazm-mcp/README.md) and [UI controls](gazm-ui/README.md) cover both clients.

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

## Z80 example

    target/debug/gazm-z80 project.toml maincpu.bin > game.gazm
    target/debug/gazm-z80 project.toml maincpu.bin --report > graph.json

Use a zero-based flat image up to 64 KiB. See [Z80 project options](reverse-z80/README.md) for bank, restart and dispatch limitations.

## C64 disk extraction

Run `gazm-analysis --d64 disk.d64 "MY PROGRAM"` to emit the named PRG, including its load address. Use the exact case and spacing of the on-disk name (ASCII-compatible PETSCII, without padding). This follows directory and file links on standard 35-track disks.

For a relocator, `gazm-analysis --unpack-prg program.prg loader.toml` emits 65536 bytes of flat RAM. Capture binary stdout with Python's `subprocess.check_output` to avoid shell text conversion. A recipe can contain multiple stages. RAM and registers persist between stages except for the program counter. Each stop address is exclusive.

```toml
[[stage]]
start = 0x1000
stop = 0x1004
limit = 100
check = [{address = 0x002a, bytes = [7]}]
```

Optional `return_from` addresses simulate RTS. An optional `brk = {at = 0x1200, vector = 0x0316, target = 0x1300}` checks the opcode and installed vector and jumps directly to the target. These are explicit shortcuts for a known loader. Hardware, interrupts and ROM behaviour need separate verification.

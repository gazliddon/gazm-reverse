# Local IR source facts

Build prerequisites with the development CLI, then run `python3 reverse-gazm/live/export.py --gazm-repo /path/to/gazm-next /path/to/gazm.toml`. This uses the library in that checkout in a disposable Cargo project, with cached dependencies. The supported manifest subset is direct 6502, 6809, 68000 and JRISC targets with project-file, mem-size and madmac-compat. Resolve other custom build options before use. Regenerate after edits. The JSON snapshot is a workbench artefact, independent of saved Gazm metadata.

Use `gazm-analysis --sites source-index.json '$F03000'` for definitions across targets, or append the target name after a symbol query. A target followed by a binary filename and hexadecimal physical base enables conservative 68000 operand classification. Only specific absolute-long forms are recognised. The MCP source_sites tool uses the snapshot in the opened project folder. Source ranges at the same line are candidates. Check expansion and origin before treating a site as a specific instruction.

For 6809 targets, query a symbol with `gazm-analysis --sites source-index.json player_count demo`. The results locate definitions and references in source and show the assembled instruction ranges. The `access` field is null on 6809. Verify the instruction and addressing mode before treating a reference as a read or write. A direct address needs the runtime DP register to establish its full address.

Use `gazm-6502 --atr disk.atr` to inspect standard 128-byte or mixed 128/256-byte geometry. Append a decimal one-based starting sector and count to write an extent to stdout. Select the game's actual load regions from its loader.

For cross-image matching, run `python3 match6502.py left.json left.bin 3000 right.json right.bin 0820` with hexadecimal origins. Supply matching flat binaries and freshly exported single-target NMOS 6502 facts. The matcher uses the official opcode set, preserves literal immediates and relative branch offsets, and reports overlapping windows and inconsistent address mappings. Treat every result as a review candidate. The tool never edits metadata.

## Find 6809 reads and writes

Export just the game CPU in a mixed-target project. Pass the matching Gazm checkout with its sibling crates and cached Cargo dependencies. Run from the workbench root.

```sh
python3 reverse-gazm/live/export.py --gazm-repo ../gazm-next /path/to/gazm.toml --target main
python3 reverse-gazm/live/access6809.py /path/to/source-index.json counter
python3 reverse-gazm/live/access6809.py /path/to/source-index.json 0x9859 --dp 98 --json
```

The query matches byte addresses, including aliases and the second byte of word operations. It uses the assembled instructions and the emulator's opcode database. Extended addresses are explicit. Direct operands show the required DP value. The optional hexadecimal DP filter is a hypothesis about the register at every site. Check the actual execution path before relying on it. A word at $98FF also touches $9900 while DP stays $98.

Counts describe candidate instructions, not execution frequency. The query classifies explicit data reads, writes and read-modify-write operations. It omits indexed addressing, implicit stack accesses, control transfers and bus side effects. Check bank mapping and code changes at runtime separately. Regenerate the index after edits. Use `check6809.py --gazm-repo ../gazm-next` to test target selection and addressing boundaries.

For a measured comparison run `python3 examples/profile6809/check.py` with GAZM pointing at a development executable that supports routine profiles and cycle baselines. The example checks the result, preserved registers, writes and measured cycles in temporary files. It also verifies that reverting to slower code fails the baseline.

# Z80 analysis

Build with `cargo build -p reverse-z80 --locked`. Use a zero-based flat image of at most 64 KiB.

    gazm-z80 project.toml maincpu.bin > game.gazm
    gazm-z80 project.toml maincpu.bin --report > graph.json
    gazm-z80 project.toml maincpu.bin reset

The decoder expands emuz80 instruction templates. The report uses reverse-core flow, calls and direct memory uses. A routine query takes a symbol or hex PC. Unknown forms, conflicts and unresolved inline dispatch sites need review. HALT resumes at the following instruction in this model. The decoder does not emulate interrupts, bank switching, indirect targets, Z180 instructions or every undocumented prefix. Validate by assembling both the image and individual ROM chips.

Use entries for code roots, tables for reviewed little-endian pointer arrays (start and count), and restart records to specify either inline byte counts or an inline dispatch table. A dispatch consumes its saved return address. Declare manually pushed return targets as entries. Name code and data in names. Use ram for external symbols and reads/writes for registers with direction-dependent meanings. The pointers map lists verified immediate LD sites by symbol. Comments use hex address strings. Keep platform and game conventions in project metadata.

## Source layout

Use auto_locals = true for scoped branch labels. Override individual labels in [locals] with four-digit lowercase hex keys. Leave shared targets global. Give [ram] symbols byte counts under [reserve] to emit defs at their address. Use [reads] and [writes] for memory-mapped I/O and [port_writes] for immediate OUT ports on boards with eight-bit I/O decoding. Add register explanations under [hardware_notes] keyed by symbol. A gazm-analysis --split layout can start a module at a global label or EQU symbol.

Declare inline_calls before TOML sections. Each entry takes name, target and params. A target with a matching restart rule emits RST, otherwise an unconditional CALL. Each argument occupies a byte except an optional zero-based word argument, which occupies two little-endian bytes. For an indexed argument set selector to its zero-based position, table to the address of a declared handler table and prefix to the desired constant prefix. Check the callee's return address handling before declaring any inline data.

For reviewed literal operands use one `[[constants]]` entry per meaning, with `name`, `value` and a nonempty `sites` list of instruction addresses. Each site must end in that immediate byte or word. Keep address loads of existing symbols in `[pointers]`. Numeric equality alone does not imply a shared meaning.

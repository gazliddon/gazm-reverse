# Gazm assembly formatting

Use these defaults for generated and hand-maintained Gazm source across CPUs. Preserve the target assembler's syntax and existing project conventions where required. Keep the game-specific vocabulary in project metadata. See the [naming guide](naming.md) for symbols.

## Layout

- Put global and local code labels in column one, with a trailing colon and the instruction on the next line. Indent instructions, ordinary comments and data directives by four spaces. Use spaces throughout. Indent the body of a repeat or macro one level further.
- Use lowercase mnemonics and directives. Separate the mnemonic from its operands with one space. Keep addressing syntax compact, for example `lda object_flags,y` or `ld a,(ix+2)`. Put spaces around arithmetic in symbolic address expressions such as `play_screen + SCREEN_WIDTH,y` where the dialect permits.
- Separate routines, interrupt handlers, distinct tables, assets and major declaration groups with one empty line. Place that line **before** attached help. Check transitions from code to data, data to data and data back to code, including across include boundaries.
- Keep a local branch destination next to its fall-through path. Keep consecutive fields of a record, aliases of the same storage and related equates together. A label or a conditional return alone does not imply a new section.
- Avoid trailing spaces, whitespace-only lines and stacks of blank lines. End text files with a newline.

## Comments and help

Use contiguous `;;;` lines directly above a documented definition. Start with its purpose. Keep routine contracts and field layout details there. Use an indented single `;` inside a routine for the purpose of a block, an exceptional case or a dependency on flags. Put it before the relevant instructions. Wrap long prose at a natural phrase boundary. Keep help together when splitting modules.

## Searchable comments

Use a tag when someone would want to find every occurrence of that kind of comment. Keep routine explanations and most block comments plain. Write one lowercase tag after a single comment marker, for example `; @opt`, followed by a short explanation. Put the tag on the first line only, immediately above the relevant code. Keep `;;;` help readable without tags.

| Tag | When to use it | What the reader needs |
| --- | --- | --- |
| `@opt` | An opportunity to save time or space in a future modified build | Identify the redundant work, the condition that makes the change possible and the estimated savings per affected path. |
| `@timing` | Correct behaviour depends on when something happens | The deadline, raster line, cycle budget or ordering constraint and the affected hardware or event. |
| `@quirk` | Verified behaviour is surprising and intent is unclear | The observed effect and conditions. Avoid assuming a defect or claiming intent. |
| `@bug` | A defect in the original program is established | Trigger, expected and actual behaviour, plus a reference to a reproducible test or research note. Preserve it in the baseline. |
| `@todo` | A specific research question remains open | The question and a concrete check that would resolve it. Remove or replace the tag when answered. |

For uncertain interpretations, keep the hypothesis in the notebook. A suspicious branch alone does not justify `@bug`. Use `@todo` for the check, or `@quirk` for an observed oddity. Existing clever code gets a plain explanation. Reserve `@opt` for unrealised savings. Record tags in source metadata so they survive regeneration.

Search one layout at a time to avoid duplicate hits. For example, run `rg -n '^\s*; @(opt|timing|quirk|bug|todo) '` with the project's source directory as its path.

### Example

This 6502 excerpt shows the difference between explaining a calculation and explaining a flag dependency.

```asm
update_player_display:
    ; Add the player offset to the left edge of the view. Wrap past the last world column back to column zero.
    lda scroll_column
    clc
    adc #PLAYER_COLUMN_OFFSET
    cmp #WORLD_COLUMNS
    bcc !store_player_column
    ; CMP leaves carry set on this path, so SBC subtracts exactly one world width.
    sbc #WORLD_COLUMNS
!store_player_column:
    sta player_world_column
```

The storm loop performs the same wrap with an extra instruction. Here there is a concrete opportunity to tag.

```asm
    cmp #WORLD_COLUMNS
    bcc !save_next_storm_column
    ; @opt CMP already set carry here. Omitting SEC would save 1 byte and 2 cycles per wrap.
    sec
    sbc #WORLD_COLUMNS
!save_next_storm_column:
```

During each review, look for redundant flag setup, repeated loads, unnecessary transfers and repeated calculations. Check all incoming paths and live registers, flags, memory writes and hardware side effects. Consider interrupts, self-modifying code, fixed addresses and deliberate timing delays. Keep unresolved safety conditions visible. State static bytes separately from cycles per execution and distinguish local estimates from measured frame savings. Preserve the original sequence, addresses and timing in the baseline. Never apply a proposed change without a separate request.

## Tables and storage

Put the label above emitted data. Group entries by their verified structure, such as a row, record or animation frame. For unstructured bytes use a consistent line width, typically 16 bytes. Keep a short final line without padding. Use fixed-width hex for raw bytes and addresses. Use meaningful constants for verified bounds, flags, dimensions and states. Review each use independently.

Here the return belongs to the preceding routine. Each table starts a new definition and its help stays attached.

```asm
    rts

;;; Next player frame by current frame while turning left.
turn_left:
    db $00,$00,$01,$02,$03,$04,$05,$06,$07,$0d,$09,$0a,$0b,$0e,$0f,$10
    db $11,$03

;;; Next player frame by current frame while turning right.
turn_right:
    db $01,$02,$03,$04,$05,$06,$07,$08,$09,$0a,$0b,$0c,$0c,$09,$0d,$0e
    db $0f,$10
```

Keep short reservations and equates on one line with their names. Align related reservations within a group. Use one reservation for a verified contiguous buffer and document its units. Preserve separately addressed fields, original data and hardware mappings.

## Review before handing over

1. Regenerate from persistent metadata. Inspect each changed block with its preceding and following definitions, including the assembled include order. Check local joins, section breaks and help placement.
2. Look for leftover automatic labels, unexplained literals and comments that restate an opcode. Resolve what the evidence supports and flag outstanding uncertainties.
3. For recurring layout defects, change the responsible emitter and add a regression test covering both a required separator and a case that must stay together. Keep project-specific rules out of the shared emitter.
4. Check representative definitions with `gazm explain SYMBOL --json`. Read the returned Markdown. Assemble the supported layouts and compare the resulting bytes with their respective baselines.

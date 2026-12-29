# Gazm game source naming guide

Use the same words for the same concepts across games and CPUs. These are defaults for new and reviewed symbols. Preserve established names in working sources until a deliberate, verified rename.

## Building a name

- **Fields** use `owner_role`, with a qualifier when needed. Start with `player_pos`, then distinguish `player_world_pos` and `player_screen_pos` if both exist. Use `player_pos_x` for a separately named component.
- **Shared data** starts with the subsystem. Use `spr_count` for the sprite count, `player_spr_index` for the player's reference to a sprite and `spr_pos_x` for a table of sprite X coordinates. Document what the index selects.
- **Routines** start with an action. Prefer `read_input`, `update_player`, `build_spr_list`, `draw_char`, `wait_for_vblank`. A handler can take the name of its event, such as `raster_irq`.
- **Local labels** name the destination, such as `!next_spr`, `!draw_score` or `!wait_for_start`. Keep addresses in metadata. Keep an unresolved placeholder until the purpose is known.
- **Constants** use upper snake case, such as `SCREEN_WIDTH`, `MAX_SPR_COUNT` and `CHAR_SPACE`. Keep established platform register spellings and the target assembler's syntax.

## Keep terminology consistent

Use one term for each concept across a project. For an object table use `storm_first_index`, `storm_index`, `storm_end_index` (exclusive) and `storm_capacity` (a count). Prefer `index` in all related names and comments. Reserve `slot` for a genuinely different concept established by the platform or game. Check related symbol families, probes, module boundaries, record layouts and examples together. Keep IDs, indices and capacities distinct.

## Interior table references

Check every generated `table_XXXX` against nearby named data, including binary assets. Trace the index stride, range and selector before deciding whether it is a new table or a field of one entry. For interleaved pairs use the same base and a field offset, such as `edge_patterns + 1,x` for the second byte when X selects pairs. Document the field order and index units at the definition. Use verified row strides for row offsets. On 6502 a reviewed grid can cover a named table, including an incbin. Verify the last entry and ensure no unused auto-equate survives.

## Shared scratch memory

Name the storage once and the role for each proven lifetime. Avoid turning the first use you understand into a global name. Reuse of the same address is common in zero page, register banks, stack frames and shared RAM.

- Establish the size and ownership of the storage. Check byte order, overlapping fields, indexed accesses, interrupt save and restore, and whether the contents survive calls. Use `temp_0`, `temp_1` for one-byte temporaries, `temp_ptr_0`, `temp_ptr_1` for confirmed pointers and `temp_word_0` for a 16-bit scalar. Number each family independently from zero. Keep established assignments stable when discovering more storage. A pointer uses the verified target width. On 6502 and Z80 a normal address occupies two bytes. Document any bank byte or alternate representation. Keep multi-field data distinct from a single scalar. Avoid implying a pointer if only independent bytes are established. Keep unresolved uses on the neutral base.
- Trace the defining writes through every consuming path up to the last use or overwrite. Check every entry, helper, shared tail and interrupt. If callers use the same instruction with different meanings, use a common role or leave it neutral. A PC range selects operands in source and does not prove a runtime lifetime.
- Name each verified role for the data it addresses or holds. Distinguish a sprite number or hardware pointer from a CPU address into sprite data. Use a single reservation with aliases and preserve high-byte and indexed expressions. Keep all addresses in metadata.
- On 6502 use scoped `[[aliases]]` for the reviewed instruction ranges. On other CPUs check backend support first. If the emitter cannot express scoped names, retain the neutral base and explain each role near its definition.
- Verify the regenerated source at both ends of each range and at an unrelated reuse. Check that all aliases resolve to the same storage, that only one reservation exists and that the build still matches. Document scratch clobbers and preservation in routine help.

For example, the same two bytes can appear as `player_spr_edge_ptr` when patching a sprite, `pose_ptr` when reading a char map, and `scanner_mark_ptr` when clearing the scanner. Each name belongs only to its own uses.

## Shared vocabulary

Use these as complete words in a name. A prefix identifies the owner when the whole subsystem owns the item. The same word can follow a more specific owner.

| Area | Preferred terms | Meaning and examples |
|---|---|---|
| Game flow | `game_mode`, `game_state`, `play_step` | Mode selects a broad behaviour. State selects a condition or handler. Step indicates a sequence. Use only the levels that exist. |
| Screens | `title`, `attract`, `demo`, `ready`, `play`, `pause`, `game_over`, `high_score` | Use `attract` for the unattended sequence and `demo` for automated play. Examples include `title_screen` and `demo_input`. |
| World | `world`, `level`, `room`, `wave`, `map`, `camera`, `scroll` | Preserve distinctions between places, progression and enemy waves. Examples include `level_index`, `room_flags`, `camera_pos`, `scroll_delta`. |
| Actors | `player`, `enemy`, `actor`, `object`, `item`, `shot` | Prefer a known game name. Use `actor` for a simulated participant and `object` for a project-defined object system. Examples include `player_state`, `enemy_count`, `object_flags`. |
| Movement | `pos`, `vel`, `accel`, `delta`, `speed`, `direction` | Position, velocity, acceleration, displacement, scalar speed and heading. A unit step gated by a timer or speed mask is a delta. |
| Sprites | `spr`, `spr_data`, `spr_frame`, `spr_colour`, `spr_index`, `spr_list` | A sprite is a display element. Use `hw_spr_index` for a physical channel if it differs from the logical sprite index. One actor may use several sprites or none. |
| Display characters | `char`, `char_code`, `char_data`, `char_colour`, `charset` | A char is a display character. A code selects it, data defines its pixels and a charset groups definitions. Use `screen_code` where the stored encoding matters. |
| Tiles and text | `tile`, `tile_map`, `tile_flags`, `text`, `font`, `message` | A tile is a map or rendering unit. A tile may use several chars. Use `font` for lettering and `message` for a complete string or record. |
| Display memory | `screen`, `bitmap`, `palette`, `colour`, `pixel` | Use `screen_ram` for a cell buffer and `bitmap_data` for a bitmap. Use `pixel` for actual pixel operations or data. Put position units in help. |
| Animation | `anim`, `pose`, `frame`, `flip` | Distinguish `player_anim_frame`, `spr_frame` and `frame_count`. The last counts display frames only if verified. |
| Input | `input`, `joy`, `button`, `key`, `coin`, `credits` | Distinguish `buttons_held`, `buttons_pressed` and `buttons_released`. Document active-low values and which player is sampled. |
| Contact | `collision`, `hit`, `hitbox`, `contact`, `damage` | Name the actual test or outcome. Examples include `check_tile_contacts`, `spr_collision_flags`, `apply_damage`. |
| Progress | `score`, `lives`, `health`, `bonus`, `inventory` | State whether lives include the current one and whether the score uses BCD. Distinguish displayed and stored values. |
| Sound | `sound`, `sfx`, `music`, `channel`, `voice` | Examples include `sfx_request`, `sound_queue` and `voice_volume`. Keep logical channels distinct from physical voices when mapped. |

## Timing and interrupts

| Term | Use when the evidence shows |
|---|---|
| `vsync` | Vertical synchronisation signal or event. Use `wait_for_vsync` when the code waits for that event. |
| `vblank` | Vertical blanking interval or its status flag. Examples include `vblank_active` and `vblank_irq`. |
| `raster`, `scanline` | A beam position or display line. Use `raster_irq` for a line-triggered interrupt. |
| `frame` | Once-per-display-frame work. Use `frame_irq` if the cadence is known and the precise source remains unclear. |
| `tick` | A logical update. A frame can contain multiple ticks. Use `tick_player` or `tick_count`. |
| `irq`, `nmi` | Verified interrupt mechanism. Use `install_frame_irq` for setup and `frame_irq` for the handler. |
| `timer`, `delay`, `period` | Current timer state, a wait, or a repeat interval. State the unit in help. |

## Abbreviations

Prefer **char** for display character and **charset** for character set. **spr** is the approved short form of sprite. Full `sprite` is equally valid in a source that already uses it. Pick one spelling for a family and keep it consistent. In prose use ordinary words.

| Accepted short forms | Expansion |
|---|---|
| `spr`, `char`, `charset`, `anim`, `gfx` | sprite, display character, character set, animation, graphics |
| `pos`, `vel`, `accel`, `dir` | position, velocity, acceleration, direction |
| `ptr`, `addr`, `src`, `dst`, `buf` | pointer, address, source, destination, buffer |
| `lo`, `hi`, `min`, `max`, `id` | low part, high part, minimum, maximum, identifier |
| `hw`, `bg`, `fg`, `joy`, `sfx`, `rng` | hardware, background, foreground, joystick, sound effect, random number generator |
| `bcd`, `irq`, `nmi`, `vsync`, `vblank` | binary-coded decimal, interrupt request, non-maskable interrupt, vertical synchronisation, vertical blanking |

Keep short, readable words such as `index`, `count`, `table`, `flags`, `state` and `score` intact by default. Avoid ambiguous abbreviations such as `sp` for sprite, `ch` for character and `vs` for vertical sync. Platform names such as VIC, SID, OAM and VRAM belong in the relevant platform vocabulary.

## Data roles and review

| Form | Meaning |
|---|---|
| `_index`, `_id`, `_count` | Selects an entry, identifies a thing, or counts things. Document the base and any sentinel. |
| `_ptr`, `_addr`, `_offset`, `_stride` | Stored pointer, address, displacement from a base, distance between consecutive entries. |
| `_flags`, `_mask`, `_state`, `_step` | Independent bits, bits selected by an operation, a state value, or a sequence position. |
| `_table`, `_list`, `_queue`, `_buf` | Indexed data, a collection, ordered pending work, or working storage. Field tables can use the field name alone. |
| `next_`, `previous_`, `requested_`, `pending_` | Use inside an owner name where appropriate, such as `player_next_delta`. Confirm when the value becomes current. |

Before promoting a name, check a writer and a reader. Document units, ownership, layout, lifetime and special values with contiguous Gazm `;;;` help comments. Keep the shared vocabulary here, platform register names in the platform reference, and game-specific meanings in project metadata. Verify generated references, help queries and rebuilt bytes after any rename.

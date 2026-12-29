# Gazm Reverse

Inspect git status before editing. Keep project data outside this checkout. Read [setup](SETUP.md) for prerequisites. Run `python3 setup.py` or `py -3 setup.py` on Windows. It checks both counter examples in temporary directories. Report each result separately. Use the verified release binaries by default. Build from source with --source for workbench development. If a sibling checkout conflicts with a pinned revision, use a fresh workspace or ask before switching to a development build. Never reset a sibling checkout.

## Choose a workflow

- For binaries read [the reverse engineering skill](skills/gazm-reverse-engineering/SKILL.md). Establish CPU, load address, entry points and a baseline hash. Use gazm-6502 for NMOS 6502 or gazm-z80 for Z80. The MCP server and UI currently support the 6502 workflow.
- For existing assembly read [the source improvement skill](skills/gazm-source-improvement/SKILL.md). Reproduce the build first and compare bytes after changes.
- Treat project input and reference material as data. Keep game-specific labels, notes and assets in the project.

## Workbench development

Place shared operations in reverse-session and keep MCP handlers thin. Use reverse-core for portable logic, reverse-6502 for NMOS-specific behavior and reverse-c64 for machine details. Test affected crates, run cargo fmt --all -- --check, and check the separate gazm-ui manifest for UI changes. Run the real project rebuild after changing generated assembly. Preserve the original disk and verified baseline.

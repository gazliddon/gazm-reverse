# gazm-reverse setup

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

[setup.py](setup.py) fetches the [Gazm v0.13.0 source tag](https://github.com/gazliddon/gazm/tree/v0.13.0) into `../gazm-next` and [companion crates at bae8609](https://github.com/gazliddon/crates/tree/bae8609756571512f4653d18669e0e680eff87e1) into `../crates`. The upstream tag omits Cargo.lock, so setup generates that lock once and reuses it. It builds Gazm and both analysis CLIs, then disassembles and reassembles a small counter for each CPU. Allow network access for the initial Cargo build.

Gazm Reverse links Gazm as a Rust library. Downloading just the prebuilt executable is sufficient for assembling existing listings with their assets, but a workbench build also needs the library source. The installer builds both locally without changing your PATH.

- The assembler lives at `../gazm-next/target/release/gazm`.
- The binary analysis CLIs are `target/debug/gazm-analysis` (6502) and `target/debug/gazm-z80` (Z80).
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

# gazm-reverse setup

## Quick start on Windows, Linux and macOS

Install Python 3.11+ and [GitHub CLI](https://cli.github.com/). Run `gh auth login` once with an account that can read this repository. Git is needed for the clone command. If you already have the checkout, start at the setup command.

Supported builds cover Windows x64, Linux x64 (glibc, tested on Ubuntu) and Apple Silicon macOS.

```sh
gh repo clone gazliddon/gazm-reverse
cd gazm-reverse
python3 setup.py
```

On Windows use the same first two commands in PowerShell, then `py -3 setup.py`. Executables have the `.exe` suffix. The CLI and MCP tools are independent of the macOS GPUI application. See [native runner checks](https://github.com/gazliddon/gazm-reverse/actions/workflows/portable.yml).

Setup fetches [Gazm 0.13.0](https://github.com/gazliddon/gazm/releases/tag/v0.13.0) and [Gazm Reverse 0.1.0](https://github.com/gazliddon/gazm-reverse/releases/tag/v0.1.0). It checks each archive and executable against [pinned SHA-256 values](common/releases.json). The tools stay under `.tools/` in this checkout. Later runs verify and reuse them offline. No PATH changes, sibling checkouts or compiler required.

For an offline install, copy the matching Gazm archive and Gazm Reverse ZIP into one folder and pass `--archives "path/to/folder"` to setup. If a checksum fails, move the affected cache folder aside and rerun setup with trusted archives.

Find the assembler under `.tools/gazm-v0.13.0/<target>/` and `gazm-6502`, `gazm-z80` and `gazm-mcp` under `.tools/gazm-reverse-v0.1.0/<target>/`. Use those directories in place of Cargo target paths in the [CLI examples](USAGE.md). MCP registration is optional and separate.

## Build from source

Only contributors building the Rust programs need Git, stable Rust with Cargo and a native toolchain.

| Host | Native build tools | Python command |
| --- | --- | --- |
| Windows x64 | Visual Studio Build Tools with Desktop development with C++, Windows SDK and the Rust MSVC toolchain | `py -3` in PowerShell |
| Linux x86-64 | GCC and a linker, e.g. `build-essential` on Ubuntu | `python3` |
| macOS Apple Silicon | Xcode command line tools | `python3` |

`python3 setup.py --source` fetches the [Gazm v0.13.0 source tag](https://github.com/gazliddon/gazm/tree/v0.13.0) into `../gazm-next` and [companion crates at bae8609](https://github.com/gazliddon/crates/tree/bae8609756571512f4653d18669e0e680eff87e1) into `../crates`. The upstream tag omits Cargo.lock, so setup generates that lock once and reuses it. It builds Gazm and both analysis CLIs, then disassembles and reassembles a small counter for each CPU. Allow network access for the initial Cargo build.

Gazm Reverse links Gazm as a Rust library. Downloading just the prebuilt executable is sufficient for assembling existing listings with their assets, but a workbench build also needs the library source. The installer builds both locally without changing your PATH.

- The assembler lives at `../gazm-next/target/release/gazm`.
- The binary analysis CLIs are `target/debug/gazm-6502` (6502) and `target/debug/gazm-z80` (Z80).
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

Put the executable in a directory on PATH for interactive use. For a project rebuild set `GAZM` to its full path, for example `$env:GAZM = 'C:\tools\gazm.exe'` in PowerShell or `export GAZM="$HOME/.local/bin/gazm"` on Linux and macOS. Both setup modes handle the assembler automatically.

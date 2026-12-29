"""Generate two counters, disassemble each, then verify the assembled bytes."""
from pathlib import Path
import os
import shutil
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
BIN = HERE.parents[1]/"target/debug"
EXE = ".exe" if os.name == "nt" else ""


def check(cpu, tool, origin, data):
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        if cpu == "Cpu6502":
            shutil.copy(HERE/"project.toml", work)
            options = ["1000"]
        else:
            (work/"project.toml").write_text('entries=[0]\n[names]\ncount_down=0\n')
            options = []
        (work/"game.bin").write_bytes(data)
        listing = subprocess.check_output([tool, "project.toml", "game.bin", *options],
                                          cwd=work, encoding="utf-8")
        if "count_down:" not in listing or "db " in listing:
            raise SystemExit(f"Expected decoded {cpu} counter instructions")
        print(listing)
        (work/"main.gazm").write_text(
            listing + f'\n    writebin "rebuilt.bin",${origin:04x},{len(data)}\n',
            encoding="utf-8", newline="\n")
        (work/"gazm.toml").write_text(
            f'[[targets]]\nname="counter"\nproject-file="main.gazm"\ncpu="{cpu}"\nmem-size=65536\n')
        subprocess.run([os.getenv("GAZM","gazm"), "build"], cwd=work, check=True)
        if (work/"rebuilt.bin").read_bytes() != data:
            raise SystemExit(f"{cpu} round trip failed")


if __name__ == "__main__":
    check("Cpu6502", os.getenv("ANALYSIS", BIN/("gazm-analysis"+EXE)), 0x1000,
          bytes.fromhex("a2 03 ca d0 fd 60"))  # LDX #3 / DEX / BNE -3 / RTS
    check("CpuZ80", os.getenv("GAZM_Z80", BIN/("gazm-z80"+EXE)), 0,
          bytes.fromhex("06 03 10 fe c9"))  # LD B,3 / DJNZ -2 / RET

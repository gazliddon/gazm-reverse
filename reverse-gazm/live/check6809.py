"""Integration check for the optional source index exporter."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
from access6809 import address, find

with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    (root/"gazm.toml").write_text("""[[targets]]
name="main"
cpu="Cpu6809"
project-file="main.gazm"
mem-size=65536
[[targets]]
name="other"
cpu="Cpu6800"
project-file="not_selected.gazm"
""")
    (root/"main.gazm").write_text("""counter equ $9859
    setdp $98
    org $1000
    lda <counter
    sta >counter
    inc <counter
    ldy >counter
    ldx #counter
    jsr counter
    ldd <$98ff
    lda 1,x
    rts
""")
    subprocess.run([sys.executable, Path(__file__).with_name("export.py"),
                    root/"gazm.toml", "--target", "main", *sys.argv[1:]], check=True)
    target, = json.loads((root/"source-index.json").read_text())["targets"]
    addr = address(target, "counter")
    assert addr == 0x9859
    rows = list(find(target, addr))
    assert [(r["access"], r["required_dp"]) for r in rows] == [
        ("read", 0x98), ("write", None), ("read_modify_write", 0x98), ("read", None)]
    assert len(list(find(target, addr, 0x97))) == 2
    assert len(list(find(target, addr, 0x98))) == 4
    assert [r["mnemonic"] for r in find(target, addr+1)] == ["ldy"]
    cross, = find(target, 0x9900)
    assert cross["byte_offset"] == 1 and cross["required_dp"] == 0x98
    print("6809 target selection, DP, word overlaps and instruction filtering passed")

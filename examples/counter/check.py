"""Generate a six-byte example, disassemble, reassemble and compare."""
from pathlib import Path
import os, subprocess, tempfile, shutil
here=Path(__file__).resolve().parent
with tempfile.TemporaryDirectory() as tmp:
    work=Path(tmp)
    shutil.copy(here/'project.toml',work)
    # LDX #3 / DEX / BNE -3 / RTS
    data=bytes.fromhex('a2 03 ca d0 fd 60')
    (work/'game.bin').write_bytes(data)
    tool=Path(os.getenv('ANALYSIS',here.parents[1]/'target/debug'/('gazm-analysis.exe' if os.name=='nt' else 'gazm-analysis'))).resolve()
    listing=subprocess.check_output([tool,'project.toml','game.bin','1000'],cwd=work,encoding="utf-8")
    print(listing)
    (work/'main.gazm').write_text(listing+'\n    writebin "rebuilt.bin",$1000,6\n')
    (work/'gazm.toml').write_text('[[targets]]\nname="counter"\nproject-file="main.gazm"\ncpu="Cpu6502"\nmem-size=65536\n')
    subprocess.run([os.getenv('GAZM','gazm'),'build'],cwd=work,check=True)
    if (work/'rebuilt.bin').read_bytes()!=data:
        raise SystemExit('Round trip failed')

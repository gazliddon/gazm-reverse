"""Smoke test published tools with a synthetic D64. Run after setup.py."""
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch
from common import release


class InstalledTools(unittest.TestCase):
    def test_d64_to_ram(self):
        with patch.object(release, "fetch", side_effect=AssertionError):
            tools = release.install()
        analysis = next(p for p in tools.values() if p.stem == "gazm-analysis")
        legacy = next(p for p in tools.values() if p.stem == "gazm-analysis")
        # Include CR, LF and Ctrl-Z in the payload to catch Windows text conversion.
        prg = bytes.fromhex("00 10 a9 07 85 2a 0d 0a 1a")
        disk = bytearray(174848)
        entry = (17*21+1)*256
        disk[entry+2:entry+5] = bytes([0x82, 1, 0])
        disk[entry+5:entry+21] = b"SAMPLE".ljust(16, b"\xa0")
        disk[1] = len(prg)+1
        disk[2:2+len(prg)] = prg
        with tempfile.TemporaryDirectory(prefix="disk test ") as tmp:
            root = Path(tmp)
            (root/"disk.d64").write_bytes(disk)
            data = subprocess.check_output([analysis, "--d64", "disk.d64", "SAMPLE"], cwd=root)
            self.assertEqual(data, prg)
            self.assertEqual(subprocess.check_output([legacy, "--d64", "disk.d64", "SAMPLE"], cwd=root), data)
            (root/"test.prg").write_bytes(data)
            (root/"load.toml").write_text("[[stage]]\nstart=0x1000\nstop=0x1004\nlimit=2\n")
            ram = subprocess.check_output([analysis, "--unpack-prg", "test.prg", "load.toml"], cwd=root)
            self.assertEqual(len(ram), 65536)
            self.assertEqual(ram[42], 7)
            self.assertEqual(ram[0x1000:0x1007], prg[2:])


if __name__ == "__main__":
    unittest.main()

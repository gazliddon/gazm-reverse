"""Resolve one installed MAME set to a candidate upstream driver. No downloads."""
import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import subprocess
import xml.etree.ElementTree as ET


def identify(set_name, mame, source=None):
    if not re.fullmatch(r"[A-Za-z0-9_]+", set_name):
        raise ValueError("Provide an exact MAME short name")
    xml = ET.fromstring(subprocess.check_output([mame, "-listxml", set_name]))
    machine = xml.find(f"./machine[@name='{set_name}']")
    if machine is None:
        raise ValueError(f"No exact match for {set_name}")
    path = PurePosixPath(machine.attrib["sourcefile"].replace("\\", "/"))
    if path.is_absolute() or ".." in path.parts:
        raise ValueError("Unexpected driver path")
    build = xml.attrib["build"]
    result = dict(build=build, set=set_name, description=machine.findtext("description"),
                  parent=machine.get("cloneof"), sourcefile=str(path),
                  cpus=[cpu.attrib for cpu in machine.findall("./chip[@type='cpu']")])
    version = re.match(r"^(\d+)\.(\d+)(?:\s|$)", build)
    if version:
        tag = "mame" + "".join(version.groups())
        result["candidate_driver"] = f"https://github.com/mamedev/mame/blob/{tag}/src/mame/{path}"
    if source:
        if source.name != path.name:
            raise ValueError(f"Expected {path.name}")
        content = source.read_bytes()
        result["review_copy_sha256"] = hashlib.sha256(content).hexdigest()
        pattern = rf"^\s*(?:GAME\w*|CONS|COMP|SYST)\s*\([^,]+,\s*{set_name}\s*,"
        result["registration_lines"] = [i for i, line in enumerate(content.decode().splitlines(), 1)
                                        if re.match(pattern, line)]
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("set_name")
    parser.add_argument("--mame", default=os.getenv("MAME", "mame"))
    parser.add_argument("--driver", type=Path, help="Optional local driver file to fingerprint")
    args = parser.parse_args()
    print(json.dumps(identify(args.set_name, args.mame, args.driver), indent=2))

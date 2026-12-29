"""Maintainer utility. Run on trusted, reviewed release archives before tagging."""
from pathlib import Path
import hashlib
import json
import sys
import tarfile
import zipfile

def sha(data):
    return hashlib.sha256(data).hexdigest()


def describe(directory, host, repo, tag, names):
    suffix = ".exe" if "windows" in host else ""
    ext = ".zip" if suffix or repo == "gazm-reverse" else ".tar.gz"
    path = directory / (repo + "-" + host + ext)
    files = {}
    if ext == ".zip":
        with zipfile.ZipFile(path) as z:
            for name in names:
                files[name+suffix] = sha(z.read(name+suffix))
    else:
        with tarfile.open(path) as tar:
            for name in names:
                files[name] = sha(tar.extractfile(name).read())
    return dict(repo="gazliddon/"+repo, tag=tag, archive=path.name,
                folder=f"{repo}-{tag}/{host}", sha256=sha(path.read_bytes()), files=files)


if __name__ == "__main__":
    directory = Path(sys.argv[1])
    hosts = sys.argv[3:] or ["aarch64-apple-darwin", "x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc"]
    manifest = {host: [
        describe(directory, host, "gazm", "v0.13.0", ["gazm"]),
        describe(directory, host, "gazm-reverse", sys.argv[2], ["gazm-6502", "gazm-analysis", "gazm-mcp", "gazm-z80"])
    ] for host in hosts}
    Path(__file__).with_name("releases.json").write_text(json.dumps(manifest, indent=2)+"\n", encoding="utf-8")

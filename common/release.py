"""Install pinned GitHub binaries without a compiler, package manager or PATH edits."""
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tarfile
import tempfile
import zipfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent


def target():
    machine = platform.machine().lower()
    if sys.platform == "darwin" and machine in ("arm64", "aarch64"):
        return "aarch64-apple-darwin"
    if machine in ("amd64", "x86_64"):
        if sys.platform == "win32":
            return "x86_64-pc-windows-msvc"
        if sys.platform == "linux":
            return "x86_64-unknown-linux-gnu"
    raise SystemExit(f"No prebuilt tools for {sys.platform} {machine}. See --local in SETUP.md.")


def verify(path, digest):
    with path.open("rb") as f:
        if hashlib.file_digest(f, "sha256").hexdigest() != digest:
            raise SystemExit(f"SHA-256 mismatch for {path}. Refusing to use it.")


def fetch(repo, tag, archive):
    if not shutil.which("gh"):
        raise SystemExit("Install GitHub CLI and sign in with gh auth login to fetch the tools.")
    print(f"Downloading {archive.name} from {repo} {tag}", flush=True)
    cmd = ["gh", "release", "download", tag, "--repo", repo, "--pattern", archive.name,
           "--dir", archive.parent]
    if subprocess.run(cmd).returncode:
        raise SystemExit(f"Cannot download {archive.name}. Check gh auth status and access to {repo}.")


def install_package(package, cache, archives=None):
    name = package["archive"]
    folder = cache / package["folder"]
    tools = package["files"]
    if not folder.exists():
        folder.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=cache) as scratch:
            stage = Path(scratch) / "bin"
            stage.mkdir()
            archive = (archives or Path(scratch)) / name
            if archives is None:
                fetch(package["repo"], package["tag"], archive)
            elif not archive.is_file():
                raise SystemExit(f"Missing archive {archive}")
            verify(archive, package["sha256"])
            # Copy only literal executable names in the tracked manifest.
            if name.endswith(".zip"):
                with zipfile.ZipFile(archive) as z:
                    for tool in tools:
                        (stage/tool).write_bytes(z.read(tool))
            else:
                with tarfile.open(archive, "r:gz") as tar:
                    for tool in tools:
                        member = tar.getmember(tool)
                        if not member.isfile():
                            raise SystemExit(f"Expected regular file {tool}")
                        (stage/tool).write_bytes(tar.extractfile(member).read())
            for tool, digest in tools.items():
                verify(stage/tool, digest)
                (stage/tool).chmod(0o755)
            stage.rename(folder)
    for tool, digest in tools.items():
        path = folder/tool
        if not path.is_file() or path.is_symlink() or not os.access(path, os.X_OK):
            raise SystemExit(f"Invalid tool {path}. Move {folder} aside and rerun setup.")
        verify(path, digest)
    return folder


def packages():
    return json.loads((HERE/"releases.json").read_text(encoding="utf-8"))[target()]


def install(archives=None):
    paths = {}
    for package in packages():
        folder = install_package(package, ROOT/".tools", archives)
        paths.update({name: folder/name for name in package["files"]})
        print(f"Verified {package['repo']} {package['tag']} in {folder}", flush=True)
    return paths


def installed(name):
    # Generated projects retain their own manifest and a relative cache location.
    locator = HERE/".tool-cache"
    cache = ROOT/".tools"
    if locator.is_file():
        cache = HERE/locator.read_text(encoding="utf-8")
    if not cache.is_dir():
        return None
    for package in packages():
        if name in package["files"]:
            path = cache/package["folder"]/name
            if path.is_file():
                verify(path, package["files"][name])
                return path.resolve()
    return None

"""Prepare sibling source checkouts and build the assembler and analysis CLI."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parent
TAG = "v0.13.0"
TESTED_CRATES = "bae8609756571512f4653d18669e0e680eff87e1"


def run(*cmd, cwd=ROOT, capture=False, **kwargs):
    result = subprocess.run(cmd, cwd=cwd, check=True, text=True,
                            stdout=subprocess.PIPE if capture else None, **kwargs)
    if capture:
        return result.stdout.strip()


def release():
    try:
        info = json.loads(run("gh", "api", "repos/gazliddon/gazm/releases/tags/" + TAG,
                              capture=True))
    except subprocess.CalledProcessError:
        sys.exit(f"Cannot read Gazm {TAG}. Check gh auth status and release availability at "
                 "https://github.com/gazliddon/gazm/releases and rerun setup.")
    if info.get("draft") or info["tag_name"] != TAG:
        sys.exit(f"Gazm {TAG} has not been published yet.")
    match = re.search(r"crates@\x60?([0-9a-f]{40})\b", info.get("body") or "")
    return match[1] if match else TESTED_CRATES


def checkout(repo, dest, revision, local):
    if dest.exists() or dest.is_symlink():
        if not (dest/".git").exists() and not local:
            sys.exit(f"Leaving non-Git directory {dest} untouched. Use a fresh workspace.")
        if not local:
            current = run("git", "rev-parse", "HEAD", cwd=dest, capture=True)
            wanted = run("git", "rev-parse", "--verify", revision+"^{commit}",
                         cwd=dest, capture=True)
            if current != wanted or run("git", "status", "--porcelain", cwd=dest, capture=True):
                sys.exit(f"Leaving {dest} untouched. Use a fresh parent directory or --local "
                         "to build with your own sources.")
        return
    if local:
        sys.exit(f"Missing local checkout {dest}")
    print(f"Fetching {repo} at {revision}", flush=True)
    with tempfile.TemporaryDirectory(dir=dest.parent) as tmp:
        tree = Path(tmp)/"repo"
        run("gh", "repo", "clone", "gazliddon/"+repo, tree, "--", "--no-checkout")
        run("git", "checkout", "--detach", revision, cwd=tree)
        tree.rename(dest)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--local", action="store_true", help="Use existing sibling sources without fetching or enforcing release revisions")
    parser.add_argument("--mcp", action="store_true", help="Also build the optional release MCP server")
    args = parser.parse_args()
    missing = [name for name in ["git", "cargo", "rustc"] + ([] if args.local else ["gh"])
               if not shutil.which(name)]
    if missing:
        sys.exit("Install these tools first: " + ", ".join(missing))
    crates = TESTED_CRATES if args.local else release()
    gazm = ROOT.parent/"gazm-next"
    checkout("gazm", gazm, TAG, args.local)
    checkout("crates", ROOT.parent/"crates", crates, args.local)
    env = os.environ.copy()
    # Each executable has a predictable project-local path even with a global Cargo cache.
    env["CARGO_TARGET_DIR"] = str(gazm/"target")
    run("cargo", "build", "--locked", "--release", "-p", "gazm", "--bin", "gazm", cwd=gazm, env=env)
    env["GAZM"] = str(gazm/"target/release/gazm")
    version = run(env["GAZM"], "--version", capture=True)
    if not args.local and version.split()[-1] != TAG[1:]:
        sys.exit(f"Expected {TAG}, got {version}")
    env["CARGO_TARGET_DIR"] = str(ROOT/"target")
    run("cargo", "build", "--locked", "-p", "reverse-cli", env=env)
    if args.mcp:
        run("cargo", "build", "--locked", "--release", "-p", "gazm-mcp", env=env)
    env["ANALYSIS"] = str(ROOT/"target/debug/gazm-analysis")
    run(sys.executable, "examples/counter/check.py", env=env)
    print(f"{version} verified with {env['ANALYSIS']}\nAssembler: {env['GAZM']}")


if __name__ == "__main__":
    try:
        main()
    except subprocess.CalledProcessError as error:
        sys.exit(f"Setup stopped at {error.cmd[0]} (exit {error.returncode}). See output above.")

"""Install pinned binaries and verify two round trips, or build from source."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parent
EXE = ".exe" if os.name == "nt" else ""
TAG = "v0.13.0"
TESTED_CRATES = "bae8609756571512f4653d18669e0e680eff87e1"


def run(*cmd, cwd=ROOT, capture=False, **kwargs):
    result = subprocess.run(cmd, cwd=cwd, check=True, text=True, encoding="utf-8",
                            stdout=subprocess.PIPE if capture else None, **kwargs)
    if capture:
        return result.stdout.strip()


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
    parser.add_argument("--mcp", action="store_true", help="Build the MCP server in source mode (included with binaries)")
    parser.add_argument("--source", action="store_true", help="Build from the pinned source checkouts")
    parser.add_argument("--archives", type=Path, help="Read prebuilt archives from a local folder")
    args = parser.parse_args()
    if sys.version_info < (3, 11):
        sys.exit("Python 3.11 or later is required.")
    if args.archives and (args.local or args.source):
        parser.error("Use --archives without --local or --source")
    if not (args.source or args.local):
        from common.release import install
        tools = install(args.archives)
        env = os.environ.copy()
        env.update(GAZM=str(tools["gazm"+EXE]), ANALYSIS=str(tools["gazm-6502"+EXE]),
                   GAZM_Z80=str(tools["gazm-z80"+EXE]), PYTHONUTF8="1")
        run(sys.executable, "examples/counter/check.py", env=env)
        print("Verified 6502 and Z80 round trips.")
        return
    missing = [name for name in ["git", "cargo", "rustc"] + ([] if args.local else ["gh"])
               if not shutil.which(name)]
    if missing:
        sys.exit("Install these tools first: " + ", ".join(missing))
    gazm = ROOT.parent/"gazm-next"
    checkout("gazm", gazm, TAG, args.local)
    checkout("crates", ROOT.parent/"crates", TESTED_CRATES, args.local)
    env = os.environ.copy()
    env["PYTHONUTF8"] = "1"
    # Each executable has a predictable project-local path even with a global Cargo cache.
    env["CARGO_TARGET_DIR"] = str(gazm/"target")
    # The v0.13.0 tag ignores Cargo.lock. Preserve an existing lock on repeat runs.
    if not (gazm/"Cargo.lock").exists():
        run("cargo", "generate-lockfile", cwd=gazm, env=env)
    run("cargo", "build", "--locked", "--release", "-p", "gazm", "--bin", "gazm", cwd=gazm, env=env)
    env["GAZM"] = str(gazm/"target/release"/("gazm"+EXE))
    version = run(env["GAZM"], "--version", capture=True)
    if not args.local and version.split()[-1] != TAG[1:]:
        sys.exit(f"Expected {TAG}, got {version}")
    env["CARGO_TARGET_DIR"] = str(ROOT/"target")
    run("cargo", "build", "--locked", "-p", "reverse-cli", "-p", "reverse-z80", env=env)
    if args.mcp:
        run("cargo", "build", "--locked", "--release", "-p", "gazm-mcp", env=env)
    env["ANALYSIS"] = str(ROOT/"target/debug"/("gazm-6502"+EXE))
    env["GAZM_Z80"] = str(ROOT/"target/debug"/("gazm-z80"+EXE))
    run(sys.executable, "examples/counter/check.py", env=env)
    print(f"{version} verified with {env['ANALYSIS']}\nAssembler: {env['GAZM']}")


if __name__ == "__main__":
    try:
        main()
    except subprocess.CalledProcessError as error:
        sys.exit(f"Setup stopped at {error.cmd[0]} (exit {error.returncode}). See output above.")

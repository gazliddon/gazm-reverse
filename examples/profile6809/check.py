"""Compare 6809 addressing costs in scratch files. Requires Gazm routine profiles."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
GAZM = os.environ.get("GAZM", "gazm")
REVIEW = ROOT/"skills/gazm-reverse-engineering/scripts/readability.py"


def measure(folder, label, mode, setup="", baseline=None, regression=False):
    source = f"""counter equ $9859
    org $1000
    setdp $98
update_count:
{setup}    lda {mode}counter
    inca
    sta {mode}counter
    rts
"""
    (folder/"main.gazm").write_text(source)
    cmd = [GAZM, "test", "--profile", "--json"]
    if baseline:
        cmd.extend(["--baseline", baseline+".json"])
    run = subprocess.run(cmd, cwd=folder, capture_output=True, text=True)
    if not run.stdout.strip():
        raise SystemExit(run.stderr or "Expected a Gazm profile")
    report = json.loads(run.stdout)
    if report.get("cpu") != "6809" or report.get("target") != "main":
        raise SystemExit("Set GAZM to a build with routine profiles and --baseline support.")
    (folder/(label+".json")).write_text(run.stdout)
    case, = report["tests"]
    if regression:
        if run.returncode == 0 or "Cycle regression" not in str(case["error"]):
            raise SystemExit("Expected the slower version to fail the cycle baseline")
    elif run.returncode or not report["ok"]:
        raise SystemExit(str(report))
    print(label, case["cycles"], "cycles", flush=True)
    return case["cycles"]


def main():
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        (folder/"gazm.toml").write_text('[[targets]]\nname="main"\ncpu="Cpu6809"\nproject-file="main.gazm"\nmem-size=65536\n')
        (folder/"tests").mkdir()
        (folder/"tests/count.test.gazm").write_text("""test "count once" {
    set @s, $7000
    set @dp, $98
    set counter, 41
    call update_count
    assert counter == 42
    assert preserved x,y,u,s,dp
    assert writes_only counter
}
""")
        extended = measure(folder, "extended", ">")
        direct = measure(folder, "direct", "<", baseline="extended")
        subprocess.run([sys.executable, REVIEW, "gazm.toml", "--target", "main",
                        "--profile-json", "direct.json", "--test", "count once",
                        "--html", "report.html", "--json", "review.json"], cwd=folder, check=True)
        profile = json.loads((folder/"review.json").read_text())["profile"]
        if profile["mapped"] != direct or profile["unmapped"]:
            raise SystemExit("Incomplete source mapping")
        setup = measure(folder, "with_setup", "<", "    lda #$98\n    tfr a,dp\n")
        if (extended, direct, setup) != (17, 15, 23):
            raise SystemExit("Unexpected cycle counts")
        measure(folder, "expected_regression", ">", baseline="direct", regression=True)


if __name__ == "__main__":
    main()

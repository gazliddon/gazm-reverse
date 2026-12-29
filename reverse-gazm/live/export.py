"""Export one local source-facts snapshot after building the prerequisite targets."""
import argparse, json, os, shutil, subprocess, tempfile
from pathlib import Path

parser=argparse.ArgumentParser()
parser.add_argument('manifest',type=Path)
parser.add_argument('--gazm-repo',type=Path,default=os.getenv('GAZM_REPO'),required='GAZM_REPO' not in os.environ)
parser.add_argument('--out',type=Path)
parser.add_argument('--target',help='Export only this named target')
args=parser.parse_args()
manifest=args.manifest.resolve(strict=True)
lib=(args.gazm_repo/'gazm').resolve(strict=True)
output=args.out or manifest.with_name('source-index.json')
if output.suffix!='.json':
    parser.error('output must be a JSON file')
# Resolve the IR dependency in a disposable crate, outside the normal Cargo workspace.
with tempfile.TemporaryDirectory() as tmp:
    root=Path(tmp)
    (root/'src').mkdir()
    shutil.copy(Path(__file__).with_name('main.rs'),root/'src/main.rs')
    (root/'Cargo.toml').write_text(f"""[package]
name="gazm-source-index"
version="0.1.0"
edition="2021"
[dependencies]
gazm={{path={json.dumps(str(lib))}}}
emu6809={{path={json.dumps(str(lib.parent.parent/"crates/emu6809"))}}}
serde_json="1"
toml="0.8"
""")
    env=dict(os.environ)
    env.setdefault('CARGO_TARGET_DIR',str(Path(__file__).resolve().parents[2]/'target/live'))
    with tempfile.NamedTemporaryFile(dir=output.parent,delete=False) as out:
        try:
            subprocess.run(['cargo','run','--quiet','--offline','--',manifest,*([args.target] if args.target else [])],cwd=root,env=env,stdout=out,check=True)
            out.close()
            os.replace(out.name,output)
        finally:
            Path(out.name).unlink(missing_ok=True)

"""Freeze binaries first; install distinct Wasm implementations and compose signed applications."""
from pathlib import Path
import argparse
import hashlib
import json
import os
from qualification_binaries import binary
import shutil
import subprocess
import sys
import tempfile
import time

root = Path(__file__).resolve().parents[1]
parser=argparse.ArgumentParser()
parser.add_argument("--output",type=Path,default=root/"target/pr-06a")
parser.add_argument("--from-registry",type=Path)
args=parser.parse_args()
out=args.output.resolve()
(out/"evidence").mkdir(parents=True,exist_ok=True)
registry = out / "registry"
registry.mkdir(parents=True, exist_ok=True)
dev = Path(os.environ.get("P3_DEV_ROOT", "/private/tmp/fastgentic-p3-qualification"))
wasm = dev / "wasm-tools-1.264.0-aarch64-macos/wasm-tools"
abi = "fastgentic:runtime/application@0.1.0"
cargo = [sys.executable, root / "scripts/cargo-v4.py"]
def sha(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()
def write(p, obj):
    p.write_text(json.dumps(obj, indent=2) + "\n")
def artifact(p):
    return dict(path=p.name,sha256=sha(p),world=abi)
def run(cmd, **kwargs):
    return subprocess.run(cmd,check=True,cwd=root,timeout=600,**kwargs)

frozen={}
for name in ("fastgentic-host","fastgentic-compiler"):
    if not os.environ.get("FASTGENTIC_FROZEN_BINARIES"):
        run([*cargo,"build","-p",name,"--locked","--offline"])
    target=out/name
    shutil.copy2(binary(root, name),target)
    frozen[name]=sha(target)
run([*cargo,"build","-p","fastgentic-router","--target","wasm32-wasip3","--locked","--offline"])
guest=root/"target/wasm32-wasip3/debug"
router=registry/"router.wasm"
run([wasm,"strip",guest/"capability-router.wasm","-o",router])
write(registry/"router.json",artifact(router))
caps={}
rows=[]
with tempfile.TemporaryDirectory(dir=out) as tmp:
    key=Path(tmp)/"key.der"
    run(["openssl","genpkey","-algorithm","ED25519","-outform","DER","-out",key])
    public=run(["openssl","pkey","-in",key,"-inform","DER","-pubout","-outform","DER"],capture_output=True).stdout
    seed=Path(tmp)/"seed"
    seed.write_bytes(key.read_bytes()[-32:])
    for n in range(1,33):
        cap=f"case{n:02d}"
        kind=f"synthetic.{cap}@1"
        runtime=registry/(cap+".wasm")
        if args.from_registry:
            prior=args.from_registry/runtime.name
            manifest=json.loads((args.from_registry/(cap+".extension.json")).read_bytes())
            assert sha(prior)==manifest["runtime"]["sha256"]
            shutil.copyfile(prior,runtime)
        else:
            run([*cargo,"build","-p","fastgentic-scale-fixture","--target","wasm32-wasip3","--locked","--offline"],
                env=dict(os.environ, FASTGENTIC_FIXTURE_ID=cap))
            run([wasm,"strip",guest/"fastgentic-scale-fixture.wasm","-o",runtime])
        write(registry/(cap+".extension.json"),dict(id=kind,runtime=artifact(runtime),
              definition_schema={"type":"object"},input_schema={},output_schema={},lowering=None,requires=[],
              bindings={},effects="pure",execution="deterministic",permissions=[],conformance=[cap]))
        caps[cap]=dict(kind=kind,config={})
        if n not in (1,2,4,8,16,32):
            continue
        folder=out/str(n)
        folder.mkdir(exist_ok=True)
        source=folder/"source.json"
        write(source,dict(schema_version="1.0",application_id="scalability",version="1",capabilities=caps))
        start=time.monotonic()
        run([out/"fastgentic-compiler","build",source,registry,folder,"test",seed,"synthetic","scale@1",
             "4102444800000",cap])
        elapsed=time.monotonic()-start
        deploy=folder/"deployment.json"
        write(deploy,dict(routes={cap:dict(component="application.wasm",release="application.release.json")},
            identities={"tester":dict(tenant="synthetic",actor="test",scopes=["invoke:"+cap])},
            trust_roots={"test":dict(public_key=public[-32:].hex(),valid_until_unix_ms=4102444800000,revoked=False)}))
        (folder/"input.json").write_text("{}")
        result=run([out/"fastgentic-host","run",deploy,"tester",cap,"scale@1",folder/"input.json"],capture_output=True)
        assert json.loads(result.stdout)=={"implementation":cap}
        assert all(sha(out/name)==d for name,d in frozen.items())
        rows.append(dict(kinds=n,compile_seconds=elapsed,bytes=(folder/"application.wasm").stat().st_size,
                         sha256=sha(folder/"application.wasm"),entry=cap,requirements=json.loads((folder/"application.resources.json").read_bytes())["requirements"]))
        write(out/"evidence"/"scaling.json",dict(frozen=frozen,rows=rows))
        print("qualified",n,elapsed,flush=True)

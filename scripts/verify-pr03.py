#!/usr/bin/env python3
from pathlib import Path
import subprocess,sys,json,hashlib,time
root=Path(__file__).resolve().parents[1];out=root/'target/pr-03/evidence';out.mkdir(parents=True,exist_ok=True)
commands=[]
def run(name,argv):
 start=time.monotonic();r=subprocess.run(argv,cwd=root,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=240)
 (out/(name+'.log')).write_bytes(r.stdout)
 commands.append(dict(name=name,command=argv,exit=r.returncode,seconds=round(time.monotonic()-start,3)))
 print(name,r.returncode,flush=True)
 if r.returncode:raise RuntimeError(r.stdout.decode())
cargo=[sys.executable,'scripts/cargo-v4.py']
run('fixtures',[sys.executable,'scripts/build-compiler-fixtures.py'])
run('format',cargo+['fmt','--all','--','--check'])
run('lint',cargo+['clippy','-p','fastgentic-compiler','--all-targets','--locked','--offline','--','-D','warnings'])
run('guest-lint',cargo+['clippy','-p','fastgentic-toy-runtime','-p','fastgentic-lowering-fixture','--target','wasm32-wasip3','--locked','--offline','--','-D','warnings'])
run('compiler-tests',cargo+['test','-p','fastgentic-compiler','--locked','--offline','--','--nocapture'])
run('kernel-regression',cargo+['test','-p','fastgentic-kernel','--test','signed_runtime','--locked','--offline','--','--nocapture'])
run('boundary',[sys.executable,'scripts/check-native-boundary.py'])
run('audit',['cargo','audit','--db','/private/tmp/fastgentic-p3-qualification/advisory-db','--no-fetch','--file','Cargo.lock','--json'])
wasm=root/'target/pr-03/roundtrip/first/application.wasm'
run('exports',['/private/tmp/fastgentic-p3-qualification/wasm-tools-1.264.0-aarch64-macos/wasm-tools','component','wit',str(wasm)])
frozen=json.loads((root/'target/pr-03/extension/frozen-digests.json').read_text())
assert frozen['host_before']==frozen['host_after'] and frozen['compiler_before']==frozen['compiler_after']
(out/'summary.json').write_text(json.dumps(dict(commands=commands,frozen=frozen,application_sha256=hashlib.sha256(wasm.read_bytes()).hexdigest(),application_bytes=wasm.stat().st_size),indent=2)+'\n')

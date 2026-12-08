#!/usr/bin/env python3
"""Executable signed-component milestone gate; no mock integration results."""
from pathlib import Path
import hashlib,json,subprocess,sys,time
root=Path(__file__).resolve().parents[1]
out=root/'target/pr-02/evidence';out.mkdir(parents=True,exist_ok=True)
commands=[]
def run(name,argv,expected=0):
 start=time.monotonic();result=subprocess.run(argv,cwd=root,capture_output=True,timeout=180)
 (out/(name+'.log')).write_bytes(result.stdout+result.stderr)
 commands.append(dict(name=name,command=argv,exit=result.returncode,seconds=round(time.monotonic()-start,3)))
 print(name,result.returncode,flush=True)
 if result.returncode!=expected:raise RuntimeError((name,(result.stdout+result.stderr).decode()))
 return result.stdout
cargo=[sys.executable,'scripts/cargo-v4.py']
run('fixture-build',cargo+['build','-p','fastgentic-kernel-fixture','--target','wasm32-wasip3','--locked','--offline'])
run('component-validate',['/private/tmp/fastgentic-p3-qualification/wasm-tools-1.264.0-aarch64-macos/wasm-tools','validate','--features','all','target/wasm32-wasip3/debug/kernel-fixture.wasm'])
run('component-wit',['/private/tmp/fastgentic-p3-qualification/wasm-tools-1.264.0-aarch64-macos/wasm-tools','component','wit','target/wasm32-wasip3/debug/kernel-fixture.wasm'])
run('format',cargo+['fmt','--all','--','--check'])
run('lint',cargo+['clippy','--all-targets','--locked','--offline','--','-D','warnings'])
run('guest-lint',cargo+['clippy','-p','fastgentic-kernel-fixture','--target','wasm32-wasip3','--locked','--offline','--','-D','warnings'])
run('tests',cargo+['test','-p','fastgentic-kernel','--test','signed_runtime','--locked','--offline','--','--nocapture'])
run('host-build',cargo+['build','-p','fastgentic-host','--locked','--offline'])
value=run('host-run',['target/debug/fastgentic-host','run','target/pr-02/deployment.json','local-test','echo','example.echo@1','target/pr-02/input.json'])
assert json.loads(value)=={'actor':'alice','tenant':'acme'}
run('unknown-identity',['target/debug/fastgentic-host','run','target/pr-02/deployment.json','forged','echo','example.echo@1','target/pr-02/input.json'],1)
run('dependency-boundary',[sys.executable,'scripts/check-native-boundary.py'])
run('audit',['cargo','audit','--db','/private/tmp/fastgentic-p3-qualification/advisory-db','--no-fetch','--file','Cargo.lock','--json'])
summary={'commands':commands,'host_sha256':hashlib.sha256((root/'target/debug/fastgentic-host').read_bytes()).hexdigest(),'component_sha256':hashlib.sha256((root/'target/wasm32-wasip3/debug/kernel-fixture.wasm').read_bytes()).hexdigest()}
(out/'summary.json').write_text(json.dumps(summary,indent=2)+'\n')

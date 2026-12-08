"""Run the local-profile gate with bounded processes and retained evidence."""
from pathlib import Path
import json
import os
import subprocess
import sys
import time

root=Path(__file__).resolve().parents[1]
out=root/'target/pr-05/evidence'
out.mkdir(parents=True,exist_ok=True)
runs=[]
def run(name,cmd,timeout=360):
    start=time.monotonic()
    with (out/f'{name}.log').open('w') as log:
        result=subprocess.run(cmd,cwd=root,stdout=log,stderr=subprocess.STDOUT,timeout=timeout)
    runs.append(dict(name=name,command=cmd,seconds=round(time.monotonic()-start,3),exit=result.returncode))
    (out/'commands.json').write_text(json.dumps(runs,indent=2)+'\n')
    print(name,result.returncode,flush=True)
    result.check_returncode()
cargo=[sys.executable,'scripts/cargo-v4.py']
locked=['--locked','--offline']
test_profile = ["--release"] if os.environ.get("P3_PROBE_PROFILE") == "release" else []
run('format',cargo+['fmt','--all','--','--check'])
run('host',cargo+['build','-p','fastgentic-host',*locked])
run('profiles',[sys.executable,'scripts/build-infrastructure.py'])
run('native-clippy',cargo+['clippy','-p','fastgentic-host','-p','fastgentic-kernel','-p','fastgentic-compiler','--all-targets',*locked,'--','-D','warnings'])
run('guest-clippy',cargo+['clippy','-p','fastgentic-local-infrastructure','-p','fastgentic-sqlite-provider','--target','wasm32-wasip3',*locked,'--','-D','warnings'])
run('profile-integration',cargo+['test',*test_profile,'-p','fastgentic-kernel','--test','local_profile',*locked,'--','--nocapture'],480)
run('frozen-host',[sys.executable,'scripts/probe-profile-swap.py'])
run('dependency-boundary',[sys.executable,'scripts/check-native-boundary.py'])
dev=Path(os.environ.get('P3_DEV_ROOT','/private/tmp/fastgentic-p3-qualification'))
run('audit',['cargo','audit','--db',str(dev/'advisory-db'),'--no-fetch','--file','Cargo.lock','--json'])

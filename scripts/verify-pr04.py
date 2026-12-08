"""Build and exercise the local durable execution profile with the qualified SDK."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

root = Path(__file__).resolve().parents[1]
out = root / 'target/pr-04/qualification'
out.mkdir(parents=True, exist_ok=True)
cargo = [sys.executable, 'scripts/cargo-v4.py']
runs = []
def run(name, args, timeout=240):
    start = time.monotonic()
    with (out/f'{name}.log').open('w') as log:
        result = subprocess.run(args, cwd=root, stdout=log, stderr=subprocess.STDOUT, timeout=timeout)
    runs.append(dict(name=name, command=args, exit=result.returncode, seconds=round(time.monotonic()-start,3)))
    (out/'commands.json').write_text(json.dumps(runs, indent=2)+'\n')
    print(name,result.returncode,flush=True)
    result.check_returncode()

guests = ['-p','fastgentic-sqlite-provider','-p','fastgentic-kernel-fixture','-p','fastgentic-lowering-fixture','--target','wasm32-wasip3']
locked = ['--locked','--offline']
test_profile = ["--release"] if os.environ.get("P3_PROBE_PROFILE") == "release" else []
run('format',cargo+['fmt','--all','--','--check'])
run('delegation-fixture',cargo+['build','-p','fastgentic-kernel-fixture','--features','delegation','--target','wasm32-wasip3',*locked])
child_fixture=root/'target/pr-09/child-fixture.wasm'
child_fixture.parent.mkdir(parents=True,exist_ok=True)
shutil.copyfile(root/'target/wasm32-wasip3/debug/kernel-fixture.wasm',child_fixture)
run('guest-build',cargo+['build',*guests,*locked])
run('guest-clippy',cargo+['clippy',*guests,*locked,'--','-D','warnings'])
run('host-clippy',cargo+['clippy','-p','fastgentic-host','-p','fastgentic-kernel','--all-targets',*locked,'--','-D','warnings'])
run('owner-build',cargo+['build',*test_profile,'-p','fastgentic-kernel','--example','file-owner',*locked])
run('execution-tests',cargo+['test',*test_profile,'-p','fastgentic-kernel','--test','execution_store','--test','scoped_files',*locked],480)
run('boundary',[sys.executable,'scripts/check-native-boundary.py'])
dev = Path(os.environ.get('P3_DEV_ROOT','/private/tmp/fastgentic-p3-qualification'))
run('audit',['cargo','audit','--db',str(dev/'advisory-db'),'--no-fetch','--file','Cargo.lock','--json'])
run('instrumented-build',cargo+['build',*test_profile,'-p','fastgentic-host','--features','fastgentic-kernel/crash-probe',*locked])
shutil.copy2(root/'target'/('release' if test_profile else 'debug')/'fastgentic-host',out.parent/'crash-host')
artifacts = [out.parent/'crash-host',*(root/'target/wasm32-wasip3/debug'/f'{name}.wasm' for name in ('kernel-fixture','sqlite-provider','lowering-fixture'))]
(out/'digests.json').write_text(json.dumps({p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in artifacts},indent=2)+'\n')
run('crash-tests',[sys.executable,'scripts/probe-durable-crash.py'],1800)
run('normal-build',cargo+['build','-p','fastgentic-host',*locked])

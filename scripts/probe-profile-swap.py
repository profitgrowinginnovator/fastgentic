"""Exercise two signed implementations against one frozen production host."""
import hashlib
import json
import sys
from pathlib import Path
from qualification_binaries import binary
import shutil
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
base = root/'target/pr-05'
def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

with tempfile.TemporaryDirectory(dir=base) as temp:
    directory = Path(temp)
    host = directory/'host'
    shutil.copy2(binary(root, 'fastgentic-host'),host)
    before = digest(host)
    key = directory/'test.pem'
    subprocess.run(['openssl','genpkey','-algorithm','ED25519','-out',key],check=True)
    data = directory/'data'
    data.mkdir()
    for profile in ('local','sharded'):
        wasm = base/f'{profile}.wasm'
        cfg=directory/'bindings.json'
        cfg.write_text(json.dumps(dict(routes={'artifacts':dict(capability='artifacts',contract='local.artifacts@1',
            max_grants=['fs:artifacts'],files=[dict(scope='fs:artifacts',path=str(data),guest_path='/data',read_only=False)])},
            identities={'tester':dict(tenant='local',actor='tester',scopes=['invoke:artifacts','fs:artifacts'])})))
        package=directory/profile
        subprocess.run([sys.executable,root/'scripts/package-infrastructure.py','--component',wasm,'--lock',base/f'{profile}.lock.json',
            '--bindings',cfg,'--signing-key',key,'--output',package,'--key-id','fixture','--tenant','local','--expiry-ms','4102444800000'],check=True)
        cfg=package/'deployment.json'
        arg = directory/'input.json'
        command = [host,'run',cfg,'tester','artifacts','local.artifacts@1',arg]
        content = hashlib.sha256(bytes.fromhex('cafe')).hexdigest()
        if profile=='sharded':
            arg.write_text(json.dumps({'op':'get','digest':content}))
            old=subprocess.run(command,capture_output=True,text=True,timeout=180)
            assert old.returncode==0,old.stderr
            assert json.loads(old.stdout)=={'data_hex':'cafe'}
        arg.write_text('{"op":"put","data_hex":"cafe"}')
        proc=subprocess.run(command,capture_output=True,text=True,timeout=180)
        assert proc.returncode==0,proc.stderr
        assert json.loads(proc.stdout)=={'digest':content,'bytes':2}
        expected_path = data/content if profile=='local' else data/content[:2]/content
        assert expected_path.read_bytes()==bytes.fromhex('cafe')
        assert digest(host)==before
        print(json.dumps(dict(profile=profile,component_sha256=digest(wasm),host_sha256=before,artifact_digest=content)),flush=True)

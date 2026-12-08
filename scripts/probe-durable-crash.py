"""SIGKILL a test host at a chosen journal boundary, then recover via the CLI."""
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time

root = Path(__file__).resolve().parents[1]
host = root / 'target/pr-04/crash-host'
out = root / 'target/pr-04'
expiry = 4102444800000


def check(stage, expected_before, expected_after, expected_status):
    with tempfile.TemporaryDirectory(dir=out) as temp:
        directory = Path(temp)
        key = directory/'test-key.pem'
        subprocess.run(['openssl','genpkey','-algorithm','ED25519','-out',key], check=True)
        pub = subprocess.check_output(['openssl','pkey','-in',key,'-pubout','-outform','DER'])[-32:]
        binary=directory/'crash-host'
        shutil.copy2(root/"target/pr-09/child-crash-host" if stage=="after-child-create" else host,binary)
        routes = {}
        for name, component, contract, grants, mount in [
            ('state', 'sqlite-provider', 'execution.store@1', ['execution-store.manage','fs:state'], '/data'),
            ('app', 'kernel-fixture', 'example.app@1', ['invoke:counter','fs:counter'], None),
            ('counter', 'kernel-fixture', 'example.counter@1', ['fs:counter'], '/counter'),
        ]:
            path = root / f'target/wasm32-wasip3/debug/{component}.wasm'
            if stage=="after-child-create" and name=="app":
                path=root/'target/pr-09/child-fixture.wasm'
                contract='test.flow@1'
                grants=['invoke:app','delegate:app','read:case']
            snapshot=directory/path.name
            if not snapshot.exists():
                shutil.copyfile(path,snapshot)
            path=snapshot
            manifest = json.dumps(dict(schema=1,abi='fastgentic:runtime/application@0.1.0',
                sha256=hashlib.sha256(path.read_bytes()).hexdigest(),tenant='acme',capability=name,
                contract=contract,max_grants=grants,valid_until_unix_ms=expiry))
            release = directory / f'{name}.json'
            message=directory/'message'
            message.write_bytes(manifest.encode())
            sig=subprocess.check_output(['openssl','pkeyutl','-sign','-rawin','-inkey',key,'-in',message])
            release.write_text(json.dumps(dict(key_id='test',manifest=manifest,signature=sig.hex())))
            routes[name] = dict(component=str(path), release=str(release))
            if mount:
                (directory/name).mkdir()
                routes[name]['files'] = [dict(scope=f'fs:{name}',path=name,guest_path=mount,read_only=False)]
        deploy = directory/'deployment.json'
        deploy.write_text(json.dumps(dict(routes=routes,trust_roots={'test':dict(
            public_key=pub.hex(),revoked=False,valid_until_unix_ms=expiry)},
            identities={'alice':dict(actor='alice',tenant='acme',scopes=['invoke:app','invoke:counter','fs:counter']),
                'service':dict(actor='runtime',tenant='acme',scopes=['invoke:state','fs:state','execution-store.manage'])},
            execution_store=dict(identity='service',route='state',contract='execution.store@1',policy_ref='local'))))
        if stage=="after-child-create":
            config=json.loads(deploy.read_text())
            config["identities"]["alice"]["scopes"]+=["delegate:app","read:case"]
            deploy.write_text(json.dumps(config))
        inp = directory/'input.json'
        inp.write_text('{"test":"external"}')
        app_contract="example.app@1"
        if stage=="after-child-create":
            inp.write_text('{"test":"spawn","grants":["read:case"]}')
            app_contract="test.flow@1"
        log = directory/'worker.log'
        with log.open('w') as stream, subprocess.Popen([binary,'run',deploy,'alice','app',app_contract,inp],
            env={**os.environ,'FASTGENTIC_TEST_CRASH_STAGE':stage},stdout=stream,stderr=stream) as worker:
            try:
                end = time.monotonic()+180
                while f'CRASH_PROBE {stage}' not in log.read_text():
                    if worker.poll() is not None or time.monotonic() > end:
                        raise RuntimeError(log.read_text())
                    time.sleep(.05)
            finally:
                if worker.poll() is None:
                    worker.kill()
                worker.wait(5)
            assert worker.returncode == -9
        effect = directory/'counter/effects'
        def count():
            return effect.read_bytes() if effect.exists() else b''
        assert count() == b'x'*expected_before
        with sqlite3.connect(directory/'state/executions.sqlite') as db:
            row = json.loads(db.execute('select record from executions').fetchone()[0])
        if row['lease_until']:
            time.sleep(max(0,min(16,row['lease_until']/1000-time.time()+.1)))
        resume = [binary,'resume',deploy,'alice',row['id']]
        result = subprocess.run(resume, capture_output=True, text=True, timeout=180)
        assert result.returncode == 0, result.stderr
        state = json.loads(result.stdout)
        assert state['status'] == expected_status, state
        assert count() == b'x'*expected_after
        if stage=="after-child-create":
            with sqlite3.connect(directory/'state/executions.sqlite') as db:
                children=db.execute("SELECT record FROM executions WHERE parent=?",(row["id"],)).fetchall()
                assert len(children)==1
                child=json.loads(children[0][0])
                assert child["delegated_scopes"]==["invoke:app","read:case"]
                assert child["actor"]=="alice" and child["status"]=="runnable"
        print(stage, worker.returncode, expected_before, expected_after, state['status'], flush=True)

cases = [('before-intent',0,1,'runnable'),('after-intent',0,0,'waiting'),
         ('after-effect',1,1,'waiting'),('after-receipt',1,1,'runnable'),('after-checkpoint',1,1,'completed')]
if "after-child-create" in sys.argv:
    cases.append(("after-child-create",0,0,"waiting"))
selected = [case for case in cases if len(sys.argv)==1 or case[0] in sys.argv[1:]]
if not selected:
    raise ValueError("no matching crash case")
with ThreadPoolExecutor(max_workers=2) as pool:
    futures = [pool.submit(check,*case) for case in selected]
    for future in futures:
        future.result()

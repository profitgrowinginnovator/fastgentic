"""Package one composed WASM with signed, least-privilege route bindings."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

def package(component, lock_path, bindings, key, key_id, tenant, expiry, target):
    if target.exists():
        raise ValueError("choose a new output directory")
    with component.open('rb') as source:
        if source.read(8)!=b'\x00asm\x0d\x00\x01\x00' or component.stat().st_size > 32<<20:
            raise ValueError("expected a bounded component binary")
    digest = hashlib.sha256(component.read_bytes()).hexdigest()
    lock = json.loads(lock_path.read_bytes())
    if lock['composed'] != digest:
        raise ValueError("profile digest differs from component lock")
    config=json.loads(bindings.read_bytes())
    public=subprocess.check_output(['openssl','pkey','-in',key,'-pubout','-outform','DER'],timeout=10)
    if len(public)!=44 or public[:-32].hex()!='302a300506032b6570032100':
        raise ValueError("expected an Ed25519 signing key")
    target.parent.mkdir(parents=True,exist_ok=True)
    with tempfile.TemporaryDirectory(dir=target.parent) as work:
        folder=Path(work)/'package'
        folder.mkdir()
        shutil.copyfile(component,folder/'infrastructure.wasm')
        if hashlib.sha256((folder/'infrastructure.wasm').read_bytes()).hexdigest()!=digest:
            raise ValueError('component changed during packaging')
        (folder/'components.lock.json').write_text(json.dumps(lock,sort_keys=True,indent=2)+'\n')
        routes={}
        for name,binding in config['routes'].items():
            if not re.fullmatch('[a-z][a-z0-9_-]{0,63}',name):
                raise ValueError("invalid route")
            manifest=dict(schema=1,abi='fastgentic:runtime/application@0.1.0',sha256=digest,
                tenant=tenant,capability=binding['capability'],contract=binding['contract'],
                max_grants=sorted(set(binding['max_grants'])),valid_until_unix_ms=expiry)
            msg=Path(work)/'message'
            msg.write_text(json.dumps(manifest,separators=(',',':'),sort_keys=True))
            sig=subprocess.check_output(['openssl','pkeyutl','-sign','-rawin','-inkey',key,'-in',msg],timeout=10)
            release=f'{name}.release.json'
            (folder/release).write_text(json.dumps(dict(key_id=key_id,signature=sig.hex(),manifest=msg.read_text()))+'\n')
            routes[name]=dict(infrastructure=True,component='infrastructure.wasm',release=release,files=binding.get('files',[]))
            if 'provider_transport' in binding:
                policy=binding['provider_transport']
                if set(policy)!={'endpoint','required_scopes'}:
                    raise ValueError("invalid provider transport binding")
                routes[name]['provider_transport']=dict(**policy,route=name,tenant=tenant,
                    capability=manifest['capability'],contract=manifest['contract'],sha256=digest)
        deploy=dict(routes=routes,identities=config['identities'],trust_roots={key_id:dict(
            public_key=public[-32:].hex(),revoked=False,valid_until_unix_ms=expiry)})
        for field in ('resource_policy','execution_limits'):
            if field in config:
                deploy[field]=config[field]
        if 'execution_store' in config:
            deploy['execution_store']=config['execution_store']
        (folder/'deployment.json').write_text(json.dumps(deploy,indent=2)+'\n')
        folder.rename(target)

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    for name in ['component','lock','bindings','signing-key','output']:
        parser.add_argument('--'+name,required=True,type=Path)
    for name in ['key-id','tenant']:
        parser.add_argument('--'+name,required=True)
    parser.add_argument('--expiry-ms',type=int,required=True)
    a=parser.parse_args()
    package(a.component,a.lock,a.bindings,a.signing_key,a.key_id,a.tenant,a.expiry_ms,a.output)

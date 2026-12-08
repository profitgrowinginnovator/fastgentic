"""Build and type-check both pinned local infrastructure compositions."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

root = Path(__file__).resolve().parents[1]
parser=argparse.ArgumentParser()
profiles=parser.add_mutually_exclusive_group()
profiles.add_argument('--ai',action='store_true')
profiles.add_argument('--mcp',action='store_true')
parser.add_argument('--compiler',type=Path)
args=parser.parse_args()
out = root/('target/pr-08/profile' if args.mcp else 'target/pr-07/profile' if args.ai else 'target/pr-05')
compiler=(args.compiler or root/'target/debug/fastgentic-compiler').resolve()
out.mkdir(exist_ok=True, parents=True)
tools = Path(os.environ.get('P3_DEV_ROOT','/private/tmp/fastgentic-p3-qualification'))
cargo = [sys.executable,'scripts/cargo-v4.py']
target = ['--target','wasm32-wasip3','--locked','--offline']
guest = root/'target/wasm32-wasip3/debug'
def run(cmd):
    subprocess.run(cmd,cwd=root,check=True,timeout=300)
run([*cargo,'build','-p','fastgentic-sqlite-provider','-p','fastgentic-kernel-fixture',*target])
if args.compiler is None:
    run([*cargo,'build','-p','fastgentic-compiler','--locked','--offline'])
registry_path=root/'examples/infrastructure/registry.json'
registry=json.loads(registry_path.read_bytes())
if args.ai or args.mcp:
    extension=root/'examples/infrastructure/ai-registry.json'
    registry['providers'].update(json.loads(extension.read_bytes())['providers'])
if args.mcp:
    mcp_registry=root/'examples/infrastructure/mcp-registry.json'
    registry['adapters'].update(json.loads(mcp_registry.read_bytes())['adapters'])
for profile in (('local-mcp',) if args.mcp else ('local-ai',) if args.ai else ('local','sharded')):
    source=root/f'examples/infrastructure/{profile}.json'
    definition=json.loads(source.read_bytes())
    if set(definition)!= ({'schema_version','profile','providers','adapters'} | ({'bindings'} if args.mcp else set())) or definition['schema_version']!='1' or definition['profile']!='local':
        raise ValueError(f'unsupported profile definition: {source}')
    if set(definition['providers'])!=set(registry['providers']) or definition['adapters']!=list(registry['adapters']):
        raise ValueError(f'incomplete or unsupported local bindings: {source}')
    selected=[registry['providers'][name][impl] for name,impl in definition['providers'].items()]
    selected.extend(registry['adapters'][name] for name in definition['adapters'])
    if {entry['package'] for entry in selected} != {'local','sqlite'}:
        raise ValueError('local recipe requires local and sqlite components')
    flags=sorted({feature for entry in selected for feature in entry['features']})
    features=['--features',','.join(flags)] if flags else []
    run([*cargo,'build','-p','fastgentic-local-infrastructure',*features,*target])
    components = dict(sqlite=guest/'sqlite-provider.wasm',local=guest/'local-infrastructure.wasm')
    wat=out/f'{profile}-definition.wat'
    data=out/f'{profile}-definition.wasm'
    if args.mcp:
        app_dir=root/'target/pr-08/application'
        app=json.loads((app_dir/'definition.json').read_bytes())
        binding=definition['bindings']['mcp']
        if app['application_id'] != binding['application']:
            raise ValueError('unexpected application')
        catalogue=[]
        for name in binding['tools']:
            if 'mcp' not in app['exports'][name]['protocols']:
                raise ValueError('application must explicitly export this tool')
            cap=app['capabilities'][name]
            form=app['ui'][name]
            field=form['field']['name']
            schema={'type':'object','required':[field],'additionalProperties':False,'properties':{field:{'type':'boolean'}}}
            if cap["permissions"] or form['catalogue']!='fastgentic.form@1' or form['field']['type']!='checkbox' or form['action']['type']!='submit' or cap['input_schema']!=schema:
                raise ValueError('unsupported form or input schema')
            catalogue.append(dict(name=name,contract=app['application_id']+'.'+name+'@1',form=form,schema=schema,output=cap['output_schema']))
        binding['tools']=catalogue
        binding['application_sha256']=hashlib.sha256((app_dir/'application.wasm').read_bytes()).hexdigest()
        source=out/'definition.json'
        source.write_text(json.dumps(definition,indent=2)+'\n')
    run([compiler,'embed-definition',source,wat])
    run([tools/'wasm-tools-1.264.0-aarch64-macos/wasm-tools','parse',wat,'-o',data])
    components['data']=data
    path = out/f'{profile}.wasm'
    compose = [tools/'wac/bin/wac','compose','examples/infrastructure/local.wac','-o',path]
    for name, source in components.items():
        compose.extend(['--dep',f'fastgentic:{name}={source}'])
    run(compose)
    run([tools/'wasm-tools-1.264.0-aarch64-macos/wasm-tools','validate','--features','all',path])
    lock = {name:hashlib.sha256(source.read_bytes()).hexdigest() for name,source in components.items()}
    lock['registry']=hashlib.sha256(registry_path.read_bytes()).hexdigest()
    if args.mcp:
        lock['mcp_registry']=hashlib.sha256(mcp_registry.read_bytes()).hexdigest()
    if args.ai or args.mcp:
        lock['ai_registry']=hashlib.sha256(extension.read_bytes()).hexdigest()
    lock['composed']=hashlib.sha256(path.read_bytes()).hexdigest()
    (out/f'{profile}.lock.json').write_text(json.dumps(lock,indent=2)+'\n')

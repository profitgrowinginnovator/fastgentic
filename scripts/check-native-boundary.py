#!/usr/bin/env python3
"""Fail if native kernel/host dependencies exceed their reviewed inventory."""
import json
import re
from pathlib import Path
import subprocess
import sys
import tomllib
root=Path(__file__).resolve().parents[1]
allow=json.loads((root/'architecture/kernel-allowlist.json').read_text())
for package, expected in allow.items():
    folder={'fastgentic-kernel':'kernel','fastgentic-host':'host'}[package]
    manifest=tomllib.loads((root/f'crates/{folder}/Cargo.toml').read_text())
    assert sorted(manifest['dependencies'])==sorted(expected),f'{package}: unreviewed direct dependency'
    command=[sys.executable,'scripts/cargo-v4.py','tree','-p',package,'--target','aarch64-apple-darwin','--locked','--offline','--edges','normal','--prefix','none','--format','{p}']
    result=subprocess.run(command,cwd=root,stdout=subprocess.PIPE,stderr=subprocess.PIPE,check=True,text=True)
    actual=sorted(set(re.sub(r' \(/.*\)$', '', line.removesuffix(' (*)')) for line in result.stdout.splitlines() if line.strip()))
    locked=json.loads((root/f'architecture/{folder}-dependency-lock.json').read_text())
    assert actual==locked,f'{package}: unreviewed transitive dependency/version (inspect Cargo.lock and update inventory explicitly)'
    print(f'{package}: direct allowlist and {len(actual)} resolved native packages match')
# Native logic must remain generic. These product/vendor IDs are component concerns.
for p in (root/'crates/kernel/src').glob('*.rs'):
    text=p.read_text()
    assert all(term not in text for term in ['fastgentic.flow','fastgentic.agent','fastgentic.human','fastgentic.sor','fastgentic.knowledge','sqlx::','rusqlite::','async_openai::']),p
print('Native component boundary checks passed')

for name in ['runtime','definition']:
    expected=(root/f'wit/{name}/{name}.wit').read_bytes()
    for p in (root/'components').glob(f'**/wit/deps/{name}/{name}.wit'):
        assert p.read_bytes()==expected,f'WIT dependency drift: {p}'
assert (root/'wit/execution/deps/runtime/runtime.wit').read_bytes()==(root/'wit/runtime/runtime.wit').read_bytes()
for p in (root/'components').glob('**/wit/deps/execution/execution.wit'):
    assert p.read_bytes()==(root/'wit/execution/execution.wit').read_bytes(),f'WIT dependency drift: {p}'
print('Vendored WIT package copies match their canonical contracts')

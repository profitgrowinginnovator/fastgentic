#!/usr/bin/env python3
"""Build, inspect, compose and execute the pinned native P3 feasibility suite."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
DEV = Path(os.environ.get('P3_DEV_ROOT', '/private/tmp/fastgentic-p3-qualification'))
OUT = ROOT / 'spikes/p3/target/evidence'
OUT.mkdir(parents=True, exist_ok=True)
TOOLCHAIN = 'nightly-2026-12-05-aarch64-apple-darwin'
SDK = DEV / 'wasi-sdk-34.0-arm64-macos'
WASM = str(DEV / 'wasm-tools-1.264.0-aarch64-macos/wasm-tools')
wasmtime_archive = next(a['name'] for a in json.loads((ROOT / 'spikes/p3/toolchain/artifacts.json').read_bytes()) if a['name'].startswith('wasmtime-'))
WASMTIME = str(DEV / wasmtime_archive.removesuffix('.tar.xz') / 'wasmtime')
WAC = os.environ.get('P3_WAC', str(DEV / 'wac/bin/wac'))
ENV = dict(os.environ, RUSTUP_HOME=str(DEV / 'rustup'), WASI_SDK_PATH=str(SDK),
           CARGO_TARGET_WASM32_WASIP3_LINKER=str(SDK / 'bin/wasm32-wasip3-clang'))
CARGO = ['cargo', '+' + TOOLCHAIN]
GUESTS = ['-p', 'p3-producer', '-p', 'p3-consumer']
GUEST_TARGET = ['--target-dir', 'spikes/p3/target']
records = []


def run(name, command, *, guest=False, expected=0, contains=None, timeout=300):
    start = time.monotonic()
    env = dict(ENV)
    if guest:
        env['RUSTFLAGS'] = '-Clink-self-contained=n'
    try:
        result = subprocess.run(command, cwd=ROOT, env=env, stdout=subprocess.PIPE,
                                stderr=subprocess.STDOUT, timeout=timeout, check=False)
        output, code = result.stdout, result.returncode
    except subprocess.TimeoutExpired as error:
        output, code = (error.stdout or b'') + b'\nPROBE TIMEOUT\n', 124
    except OSError as error:
        output, code = str(error).encode(), 127
    (OUT / (name + '.log')).write_bytes(output)
    passed = code == expected and (contains is None or contains.encode() in output)
    records.append(dict(name=name, command=command, exit=code, expected=expected,
                        passed=passed, seconds=round(time.monotonic()-start,3)))
    print(f'{name}: exit {code}; assertion {passed}', flush=True)
    if not passed:
        print(output.decode(errors='replace'))
        raise RuntimeError(name)
    return output


status = 1
try:
    run('rust', ['rustc','+'+TOOLCHAIN,'-vV'])
    run('target-spec',['rustc','+'+TOOLCHAIN,'-Z','unstable-options','--print','target-spec-json','--target','wasm32-wasip3'])
    run('clang',[str(SDK/'bin/clang'),'--version'])
    run('lld',[str(SDK/'bin/wasm-ld'),'--version'])
    run('component-linker',[str(SDK/'bin/wasm-component-ld'),'--version'])
    run('sysroot-search',[str(SDK/'bin/wasm32-wasip3-clang'),'-print-search-dirs'])
    run('wac',[WAC,'--version'])
    run('wasm-tools',[WASM,'--version'])
    run('wasmtime',[WASMTIME,'--version'])
    run('format',CARGO+['fmt','--all','--','--check'])
    run('clippy-host',CARGO+['clippy','-p','p3-feasibility-host','--all-targets','--locked','--offline','--','-D','warnings'])
    run('clippy-guests',CARGO+['clippy',*GUESTS,*GUEST_TARGET,'--target','wasm32-wasip3','--locked','--offline','--','-D','warnings'],guest=True)
    run('build',CARGO+['build',*GUESTS,*GUEST_TARGET,'--locked','--offline','--target','wasm32-wasip3'],guest=True)
    artifacts = ROOT/'spikes/p3/target/wasm32-wasip3/debug'
    for name in ['producer','consumer']:
        artifact = artifacts/f'p3_{name}.wasm'
        assert b'wasi_snapshot_preview1' not in artifact.read_bytes(), 'P1 adapter is forbidden'
        assert artifact.read_bytes()[:8] == b'\0asm\x0d\0\x01\0', 'must be a component, not a core dynamic module'
        run('validate-'+name,[WASM,'validate','--features','all',str(artifact)])
        wit = run('wit-'+name,[WASM,'component','wit',str(artifact)]).decode()
        assert '@0.2.' not in wit and 'async func' in wit
    run('invoke-producer',[WASMTIME,'run','-W','component-model-async=y,component-model-threading=y',
        '-S','p3=y,http=y','--invoke','exchange([0, 42, 255])',str(artifacts/'p3_producer.wasm')],contains='[0, 42, 255]')
    composed = OUT/'composed.wasm'
    compose = [WAC,'compose','spikes/p3/compose.wac','--dep',f'fastgentic:producer={artifacts / "p3_producer.wasm"}',
               '--dep',f'fastgentic:consumer={artifacts / "p3_consumer.wasm"}','-o',str(composed)]
    run('compose',compose)
    run('validate-composed',[WASM,'validate','--features','all',str(composed)])
    run('wit-composed',[WASM,'component','wit',str(composed)])
    bad = OUT/'incompatible.wasm'
    run('build-negative',[WASM,'parse','spikes/p3/toolchain/incompatible.wat','-o',str(bad)])
    negative = compose.copy()
    negative[negative.index('--dep')+1] = f'fastgentic:producer={bad}'
    negative[-1] = str(OUT/'rejected.wasm')
    run('reject-incompatible',negative,expected=1,contains='mismatched type for export `exchange`')
    profile=os.environ.get('P3_PROBE_PROFILE','debug')
    if profile not in ('release','debug'):
        raise ValueError('unsupported native probe profile')
    run('build-host',CARGO+['build','-p','p3-feasibility-host','--locked','--offline']+(['--release','--target-dir','target'] if profile=='release' else GUEST_TARGET),timeout=1200)
    run('runtime',[sys.executable,'scripts/run-p3-fixtures.py',str(composed)],contains='PASS timeout_store_teardown_cleanup')
    if os.environ.get('P3_ADVISORY_DB'):
        run('audit',['cargo','audit','--db',os.environ['P3_ADVISORY_DB'],'--no-fetch',
                     '--file','Cargo.lock','--json'])
    status=0
except (RuntimeError, AssertionError) as error:
    print(f'FEASIBILITY FAILED: {error}',flush=True)
finally:
    source_files = [p for p in (ROOT/'spikes/p3').rglob('*') if p.is_file() and 'target' not in p.parts]
    source_files += [ROOT/'Cargo.toml', ROOT/'Cargo.lock']
    source_files += list((ROOT/'scripts').glob('*p3*.py'))
    wasm_files = list((ROOT/'spikes/p3/target/wasm32-wasip3/debug').glob('p3_*.wasm'))
    wasm_files += [OUT/'composed.wasm']
    summary = dict(commands=records, gate='PASS: executable feasibility; owner review required' if status==0 else 'OPEN: failed assertion',
        source_sha256={str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(source_files)},
        artifact_sha256={str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest() for p in wasm_files if p.exists()},
        artifact_bytes={str(p.relative_to(ROOT)):p.stat().st_size for p in wasm_files if p.exists()})
    (OUT/'summary.json').write_text(json.dumps(summary,indent=2)+'\n')
sys.exit(status)

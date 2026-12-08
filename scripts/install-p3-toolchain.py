#!/usr/bin/env python3
"""Install pinned macOS arm64 feasibility tools without changing global defaults."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tarfile
import urllib.request

REPO = Path(__file__).resolve().parents[1]
DEST = Path(os.environ.get('P3_DEV_ROOT', '/private/tmp/fastgentic-p3-qualification'))
DEST.mkdir(parents=True, exist_ok=True)
for item in json.loads((REPO / 'spikes/p3/toolchain/artifacts.json').read_text()):
    archive = DEST / item['name']
    if not archive.exists():
        with urllib.request.urlopen(item['url'], timeout=180) as response:
            archive.write_bytes(response.read())
    digest = hashlib.file_digest(archive.open('rb'), 'sha256').hexdigest()
    if digest != item['sha256']:
        raise SystemExit(f"checksum mismatch: {archive}")
    with tarfile.open(archive) as tar:
        tar.extractall(DEST, filter='data')
    print(f"verified {archive.name}: {digest}", flush=True)
env = dict(os.environ, RUSTUP_HOME=str(DEST / 'rustup'))
subprocess.run(['rustup', 'toolchain', 'install',
    'nightly-2026-12-05-aarch64-apple-darwin', '--profile', 'minimal',
    '--component', 'rust-src,rustfmt,clippy', '--target', 'wasm32-wasip3'],
    env=env, check=True, timeout=600)
# Cargo verifies crate package checksums, and --locked preserves upstream resolution.
subprocess.run(['cargo', '+nightly-2026-12-05-aarch64-apple-darwin', 'install', 'wac-cli', '--version', '0.12.0', '--locked',
    '--root', str(DEST / 'wac')], env=env, check=True, timeout=900)
subprocess.run(['cargo', '+nightly-2026-12-05-aarch64-apple-darwin', 'fetch',
    '--manifest-path', str(REPO / 'Cargo.toml'), '--locked'],
    env=env, check=True, timeout=300)

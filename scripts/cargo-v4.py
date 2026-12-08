#!/usr/bin/env python3
"""Use the qualified Rust/SDK pair without modifying global defaults."""
import os
from pathlib import Path
import sys
root = Path(__file__).resolve().parents[1]
dev = Path(os.environ.get('P3_DEV_ROOT','/private/tmp/fastgentic-p3-qualification'))
env = dict(os.environ, RUSTUP_HOME=str(dev/'rustup'), WASI_SDK_PATH=str(dev/'wasi-sdk-34.0-arm64-macos'),
           CARGO_TARGET_WASM32_WASIP3_LINKER=str(dev/'wasi-sdk-34.0-arm64-macos/bin/wasm32-wasip3-clang'))
env['CC_wasm32_wasip3']=str(dev/'wasi-sdk-34.0-arm64-macos/bin/wasm32-wasip3-clang')
env['AR_wasm32_wasip3']=str(dev/'wasi-sdk-34.0-arm64-macos/bin/llvm-ar')
if ('wasm32-wasip3' in sys.argv or '--target=wasm32-wasip3' in sys.argv
        or env.get('CARGO_BUILD_TARGET') == 'wasm32-wasip3'):
    env['RUSTFLAGS'] = '-Clink-self-contained=n'
os.chdir(root)
os.execvpe('cargo',['cargo','+nightly-2026-12-05-aarch64-apple-darwin',*sys.argv[1:]],env)

#!/usr/bin/env python3
from pathlib import Path
import subprocess,sys
root=Path(__file__).resolve().parents[1]
out=root/'target/pr-03/components';out.mkdir(parents=True,exist_ok=True)
def cargo(*args):subprocess.run([sys.executable,'scripts/cargo-v4.py',*args],cwd=root,check=True)
cargo('build','-p','fastgentic-toy-runtime','--target','wasm32-wasip3','--locked','--offline')
(out/'text.wasm').write_bytes((root/'target/wasm32-wasip3/debug/toy-runtime.wasm').read_bytes())
cargo('build','-p','fastgentic-toy-runtime','--features','uppercase','--target','wasm32-wasip3','--locked','--offline')
(out/'upper.wasm').write_bytes((root/'target/wasm32-wasip3/debug/toy-runtime.wasm').read_bytes())
cargo('build','-p','fastgentic-lowering-fixture','--target','wasm32-wasip3','--locked','--offline')
(out/'lowering.wasm').write_bytes((root/'target/wasm32-wasip3/debug/lowering-fixture.wasm').read_bytes())
subprocess.run(['/private/tmp/fastgentic-p3-qualification/wasm-tools-1.264.0-aarch64-macos/wasm-tools','parse','spikes/p3/toolchain/incompatible.wat','-o',str(out/'incompatible.wasm')],cwd=root,check=True)

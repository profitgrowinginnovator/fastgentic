#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../.."
out=target/pr-16
dev=${P3_DEV_ROOT:-/private/tmp/fastgentic-p3-qualification}
export PATH="$dev/wac/bin:$dev/wasm-tools-1.264.0-aarch64-macos:$PATH"
compiler=$(python3 - <<'PY'
import hashlib,json
from pathlib import Path
expected=json.loads(Path("scripts/binstall/v0.1.0.json").read_bytes())["platforms"]["macos-arm64"]["fastgentic-compiler"]
print(next(p for p in (Path.home()/".cache/fastgentic").glob("*/libexec/fastgentic/fastgentic-compiler") if hashlib.sha256(p.read_bytes()).hexdigest()==expected))
PY
)
python3 examples/travel/centre/definition.py
python3 scripts/cargo-v4.py build --locked --target wasm32-wasip3 -p fastgentic-local-infrastructure --features protocol-adapters,invoice-ai
python3 scripts/cargo-v4.py build --locked --target wasm32-wasip3 -p fastgentic-sqlite-provider --features audited-workforce,execution-history
python3 scripts/cargo-v4.py build --locked --target wasm32-wasip3 -p fastgentic-ai-capabilities --bin travel-supplier
"$compiler" embed-definition "$out/profile.json" "$out/data.wat"
wasm-tools parse "$out/data.wat" -o "$out/data.wasm"
wac compose examples/infrastructure/local.wac --dep "fastgentic:data=$out/data.wasm" --dep fastgentic:local=target/wasm32-wasip3/debug/local-infrastructure.wasm --dep fastgentic:sqlite=target/wasm32-wasip3/debug/sqlite-provider.wasm -o "$out/composed.wasm"
wasm-tools strip "$out/composed.wasm" -o "$out/travel-infrastructure.wasm"
wasm-tools validate --features all "$out/travel-infrastructure.wasm"
mkdir -p "$out/registry"
cp -R target/pr-15/registry/. "$out/registry/"
wasm-tools strip target/wasm32-wasip3/debug/travel-supplier.wasm -o "$out/registry/travel-supplier.wasm"
python3 - <<'PY'
import hashlib,json
from pathlib import Path
p=Path("target/pr-16/registry/travel-supplier.extension.json")
spec=json.loads(p.read_bytes())
spec["runtime"]["sha256"]=hashlib.sha256(p.with_name("travel-supplier.wasm").read_bytes()).hexdigest()
p.write_text(json.dumps(spec))
PY
"$compiler" build "$out/application.json" "$out/registry" "$out/travel"

#!/usr/bin/env bash
# Prepare the task probes using the qualified P3 toolchain and released native tools.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${FASTGENTIC_RELEASE_LIB:?Set to the installed release libexec/fastgentic directory}"
dev=${P3_DEV_ROOT:-/private/tmp/fastgentic-p3-qualification}
tool="$dev/wasm-tools-1.264.0-aarch64-macos/wasm-tools"
compiler="$FASTGENTIC_RELEASE_LIB/fastgentic-compiler"
out=target/pr-15
guest=target/wasm32-wasip3/debug
mkdir -p "$out/registry"
python3 scripts/cargo-v4.py build --locked --target wasm32-wasip3 -p fastgentic-local-infrastructure --features protocol-adapters,invoice-ai
python3 scripts/cargo-v4.py build --locked --target wasm32-wasip3 -p fastgentic-sqlite-provider --features audited-workforce,execution-history
python3 scripts/cargo-v4.py build --locked --target wasm32-wasip3 -p fastgentic-ai-capabilities --bin travel-supplier --bin knowledge-runtime
python3 scripts/cargo-v4.py build --locked --target wasm32-wasip3 -p fastgentic-records
for demo in network travel; do
    profile=examples/network/profile.json
    profile_output="$out/infrastructure.wasm"
    if [[ "$demo" == travel ]]; then
        profile=examples/travel/approval/profile.json
        profile_output="$out/travel-infrastructure.wasm"
    fi
"$compiler" embed-definition "$profile" "$out/data.wat"
"$tool" parse "$out/data.wat" -o "$out/data.wasm"
"$dev/wac/bin/wac" compose examples/infrastructure/local.wac --dep "fastgentic:data=$out/data.wasm" --dep "fastgentic:local=$guest/local-infrastructure.wasm" --dep "fastgentic:sqlite=$guest/sqlite-provider.wasm" -o "$out/composed.wasm"
"$tool" strip "$out/composed.wasm" -o "$profile_output"
"$tool" validate --features all "$profile_output"
done
python3 scripts/cargo-v4.py build --release --locked --target wasm32-wasip3 -p fastgentic-records --bin validate-records
cp -R "$FASTGENTIC_RELEASE_LIB/registry/." "$out/registry/"
python3 - "$out/registry" "$tool" "$guest" <<'PY'
import hashlib, json, pathlib, subprocess, sys
from itertools import chain
reg, tool, guest = map(pathlib.Path, sys.argv[1:])
travel = json.loads(pathlib.Path("examples/travel/approval/application.json").read_bytes())
for path in [reg/"flow.extension.json",reg/"sor.extension.json"]:
    spec = json.loads(path.read_bytes())
    for key in ("runtime", "lowering"):
        name = spec[key]["path"]
        source = guest.parent/"release"/name if name == "validate-records.wasm" else guest/name
        subprocess.run([tool, "strip", source, "-o", reg/name], check=True)
        spec[key]["sha256"] = hashlib.sha256((reg/name).read_bytes()).hexdigest()
    approved = chain.from_iterable(c["permissions"] for c in travel["capabilities"].values() if c["kind"] == spec["id"])
    spec["permissions"] = sorted(set(spec["permissions"]).union(approved))
    path.write_text(json.dumps(spec, indent=2))
for kind, name in [("fastgentic.knowledge@1","knowledge-runtime"),("travel.supplier@1","travel-supplier")]:
    target = reg/(name+".wasm")
    subprocess.run([tool,"strip",guest/target.name,"-o",target],check=True)
    caps=[c for c in travel["capabilities"].values() if c["kind"]==kind]
    spec=dict(id=kind, runtime=dict(path=target.name,sha256=hashlib.sha256(target.read_bytes()).hexdigest(),
              world="fastgentic:runtime/application@0.1.0"), definition_schema={"type":"object",
              "properties":{"kind":{"const":kind},"config":{"const":caps[0]["config"]}},
              "required":["kind","config"]}, input_schema={"type":"object"}, output_schema={"type":"object"},
              permissions=sorted(set(chain.from_iterable(c["permissions"] for c in caps))),
              effects="calls",execution="checkpointed",requires=[],bindings={},lowering=None,conformance=["travel"])
    (reg/(name.removesuffix("-runtime")+".extension.json")).write_text(json.dumps(spec,indent=2))
PY
export PATH="$dev/wac/bin:$(dirname "$tool"):$PATH"
"$compiler" build scripts/pr15/fixtures/invoice-exception.json "$out/registry" "$out/invoice"

"$compiler" build examples/travel/approval/application.json "$out/registry" "$out/travel"

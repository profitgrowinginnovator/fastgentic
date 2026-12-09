#!/usr/bin/env bash
# Local development entry point. The released CLI supplies the native executables.
set -euo pipefail
cd "$(dirname "$0")/../../.."
out=target/pr-15
case "${1:-help}" in
prepare)
    if [[ "$(uname -sm)" != "Darwin arm64" ]]; then
        echo "The source build is qualified on Apple Silicon macOS. Install the public CLI for the packaged fare demo." >&2
        exit 2
    fi
    for cmd in python3 cargo rustup ollama openssl fastgentic; do
        command -v "$cmd" >/dev/null || { echo "Install $cmd before preparing the travel demo." >&2; exit 2; }
    done
    # Initialize a disposable project to unpack the release without querying cloud credentials.
    python3 - <<'PYINIT'
import subprocess, tempfile
with tempfile.TemporaryDirectory() as root:
    subprocess.run(["fastgentic", "init", "trip", "--example", "travel"], cwd=root, check=True)
PYINIT
    export FASTGENTIC_RELEASE_LIB
    FASTGENTIC_RELEASE_LIB=$(python3 - <<'PY'
import hashlib, json, os
from pathlib import Path
pins=json.loads(Path("scripts/binstall/v0.1.0.json").read_bytes())["platforms"]["macos-arm64"]
candidates=[Path(os.environ["FASTGENTIC_RELEASE_LIB"])] if os.environ.get("FASTGENTIC_RELEASE_LIB") else sorted((Path.home()/".cache/fastgentic").glob("*/libexec/fastgentic"))
for root in candidates:
    if all((root/p).is_file() and hashlib.sha256((root/p).read_bytes()).hexdigest()==pins[p] for p in ("fastgentic-host","fastgentic-compiler")):
        print(root)
        break
else:
    raise SystemExit("Run cargo binstall --version 0.2.0 fastgentic and initialize a travel project, or set FASTGENTIC_RELEASE_LIB to the matching release directory.")
PY
)
    dev=${P3_DEV_ROOT:-/private/tmp/fastgentic-p3-qualification}
    if [[ ! -x "$dev/wac/bin/wac" || ! -x "$dev/wasi-sdk-34.0-arm64-macos/bin/wasm32-wasip3-clang" || ! -d "$dev/rustup/toolchains/nightly-2026-12-05-aarch64-apple-darwin" ]]; then
        python3 scripts/install-p3-toolchain.py
    fi
    mkdir -p "$out/runtime"
    cp "$FASTGENTIC_RELEASE_LIB/fastgentic-host" "$out/runtime/fastgentic-host"
    python3 -m venv "$out/venv"
    "$out/venv/bin/pip" install -r scripts/pr08/requirements.txt -r scripts/pr12/clients.lock
    python3 scripts/prepare-invoice-embeddings.py
    scripts/pr15/build_probe.sh
    ;;
run|test)
    if [[ ! -x "$out/venv/bin/python" || ! -f "$out/travel/application.wasm" ]]; then
        echo "Run examples/travel/approval/demo.sh prepare first." >&2
        exit 2
    fi
    if [[ "$1" == run ]]; then
        shift
        exec "$out/venv/bin/python" scripts/pr15/console.py "$@"
    fi
    exec "$out/venv/bin/python" scripts/pr15/journey.py
    ;;
*) echo "Usage: examples/travel/approval/demo.sh prepare|run|test"; exit 2 ;;
esac

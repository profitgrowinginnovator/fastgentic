#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../.."
if [[ ! -x target/pr-15/venv/bin/python || ! -f target/pr-15/travel/application.wasm ]]; then
  examples/travel/approval/demo.sh prepare
fi
if [[ ! -f target/pr-16/travel/application.wasm ]]; then
  examples/travel/centre/build.sh
fi
exec target/pr-15/venv/bin/python examples/travel/centre/server.py "$@"

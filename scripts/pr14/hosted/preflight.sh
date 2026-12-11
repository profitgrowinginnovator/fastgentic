#!/usr/bin/env bash
# Run from any directory; no simulator, backend, or cloud credentials required.
set -euo pipefail
cd "$(dirname "$0")/../../.."
bash -n scripts/pr14/hosted/prepare.sh
bash -n scripts/pr14/hosted/android.sh
bash -n scripts/pr14/hosted/ios.sh
ruby -c scripts/pr14/hosted/ios-test-target.rb
python3 - <<'PY'
import ast
from pathlib import Path
files = [*Path("scripts/pr14/hosted").glob("*.py"), Path("scripts/pr14/recovery-regression.py")]
for path in files:
    ast.parse(path.read_text(), filename=str(path))
PY
if command -v swiftc >/dev/null; then
    swiftc -frontend -parse scripts/pr14/hosted/session.swift
    swiftc -frontend -parse scripts/pr14/hosted/visible.swift
else
    echo 'Swift syntax check skipped: swiftc is unavailable' >&2
fi
printf '%s\n' 'Mobile harness preflight passed.'
